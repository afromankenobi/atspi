//! Replay native widget signals without a desktop or a running bus.
//! See toolkit/README.md for the capture procedure and independent signature check.
#![cfg(feature = "wrappers")]

use atspi::{
	events::{cache::AddAccessibleEvent, CacheEvents, Event, ObjectEvents},
	AtspiError, CacheItem, LegacyCacheItem, Operation, State,
};
use zbus::Message;

fn decode_frame(hex: &str) -> Message {
	assert!(hex.is_ascii() && hex.len() % 2 == 0);
	let bytes = (0..hex.len())
		.step_by(2)
		.map(|i| u8::from_str_radix(&hex[i..i + 2], 16).unwrap())
		.collect();
	Message::from_parts(bytes, &mut Vec::new()).unwrap()
}

fn replay(frames: &str, event_signature: &str, expected_text: &str) -> (usize, usize, usize) {
	let mut text = String::new();
	let mut checked = false;
	let mut events = 0;
	let mut additions = 0;
	let mut unsupported = 0;

	for line in frames.lines() {
		let mut fields = line.split('\t');
		let serial = fields.next().unwrap().parse::<u32>().unwrap();
		let interface = fields.next().unwrap();
		let member = fields.next().unwrap();
		let signature = fields.next().unwrap();
		let message = decode_frame(fields.next().unwrap());
		assert!(fields.next().is_none());

		let header = message.header();
		assert_eq!(message.primary_header().serial_num().get(), serial);
		assert_eq!(header.interface().unwrap().as_str(), interface);
		assert_eq!(header.member().unwrap().as_str(), member);
		assert_eq!(header.signature().to_string_no_parens(), signature);

		let decoded = Event::try_from(&message);
		match (interface, member) {
			("org.a11y.atspi.Cache", "Ready") => {
				// Record this unsupported signal separately from decoded events.
				assert_eq!(signature, "");
				assert!(matches!(decoded, Err(AtspiError::MemberMatch(_))));
				unsupported += 1;
			}
			("org.a11y.atspi.Cache", "AddAccessible") => {
				assert_eq!(signature, "((so)(so)(so)iiassusau)");
				let Event::Cache(CacheEvents::Add(add)) = decoded.unwrap() else {
					panic!("wrong cache event at serial {serial}");
				};
				assert_eq!(
					add.node_added.object.name_as_str(),
					Some(header.sender().unwrap().as_str())
				);
				let CacheEvents::Add(cache) = CacheEvents::try_from(&message).unwrap() else {
					panic!("wrong cache variant at serial {serial}");
				};
				assert_eq!(cache, add);
				assert_eq!(AddAccessibleEvent::try_from(&message).unwrap(), add);
				additions += 1;
			}
			_ => {
				assert_eq!(signature, event_signature);
				match decoded.unwrap_or_else(|error| panic!("{member} #{serial}: {error}")) {
					Event::Object(ObjectEvents::TextChanged(change))
						if change.operation == Operation::Insert =>
					{
						text.push_str(&change.text);
					}
					Event::Object(ObjectEvents::StateChanged(change))
						if change.state == State::Checked =>
					{
						checked |= change.enabled;
					}
					_ => {}
				}
				events += 1;
			}
		}
	}
	assert_eq!(text, expected_text);
	assert!(checked, "expected a checked checkbox");
	(events, additions, unsupported)
}

#[test]
fn qt_5_15_19() {
	assert_eq!(replay(include_str!("toolkit/qt5.tsv"), "siiv(so)", "QtProbe"), (29, 0, 0));
}

#[test]
fn qt_6_12_1() {
	assert_eq!(replay(include_str!("toolkit/qt6.tsv"), "siiva{sv}", "QtProbe"), (30, 0, 0));
}

#[test]
fn gtk_4_24_2() {
	assert_eq!(replay(include_str!("toolkit/gtk4.tsv"), "siiva{sv}", "GtkProbe"), (27, 8, 1));
}

#[test]
fn add_accessible_signatures() {
	let signal = || {
		Message::signal("/org/a11y/atspi/cache", "org.a11y.atspi.Cache", "AddAccessible")
			.sender(":1.1")
	};
	let flat = signal().build(&CacheItem::default()).unwrap();
	let direct = AddAccessibleEvent::try_from(&flat).unwrap();
	assert_eq!(CacheEvents::try_from(&flat).unwrap(), CacheEvents::Add(direct.clone()));
	assert_eq!(Event::try_from(&flat).unwrap(), Event::Cache(CacheEvents::Add(direct)));

	let nested = signal().build(&((CacheItem::default(),),)).unwrap();
	assert!(matches!(AddAccessibleEvent::try_from(&nested), Err(AtspiError::SignatureMatch(_))));
	assert!(matches!(CacheEvents::try_from(&nested), Err(AtspiError::SignatureMatch(_))));
	assert!(matches!(Event::try_from(&nested), Err(AtspiError::SignatureMatch(_))));

	let legacy = signal().build(&LegacyCacheItem::default()).unwrap();
	assert!(matches!(CacheEvents::try_from(&legacy), Ok(CacheEvents::LegacyAdd(_))));
	assert!(matches!(AddAccessibleEvent::try_from(&legacy), Err(AtspiError::SignatureMatch(_))));
}

#[test]
fn direct_conversion_still_checks_headers() {
	let signal = |interface: &'static str, member: &'static str| {
		Message::signal("/org/a11y/atspi/cache", interface, member)
			.sender(":1.1")
			.build(&(CacheItem::default(),))
			.unwrap()
	};
	let wrong_interface = signal("org.a11y.atspi.Event.Object", "AddAccessible");
	let wrong_member = signal("org.a11y.atspi.Cache", "RemoveAccessible");
	assert!(matches!(
		AddAccessibleEvent::try_from(&wrong_interface),
		Err(AtspiError::InterfaceMatch(_))
	));
	assert!(matches!(AddAccessibleEvent::try_from(&wrong_member), Err(AtspiError::MemberMatch(_))));
}
