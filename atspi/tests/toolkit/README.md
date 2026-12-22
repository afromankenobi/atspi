# Replaying native AT-SPI signals for [#391](https://github.com/odilia-app/atspi/pull/391)

This branch adds fixtures and a [Rust integration test](../toolkit_replay.rs) to
[baee30c](https://github.com/odilia-app/atspi/commit/baee30c0a9b35b85339eacb744562e3d6b80084e).
It leaves the decoder unchanged. The test needs no display, bus or toolkit.

```sh
git clone --single-branch -b check/391-gtk-conversions https://github.com/afromankenobi/atspi.git atspi-replay
cd atspi-replay
cargo test --locked -p atspi --test toolkit_replay
# Optional independent header check on Linux with Python 3 and libdbus-1.so.3
python3 atspi/tests/toolkit/verify.py
```

Each TSV row contains the serial, interface, member, signature and complete D-Bus
message in hex. The last field comes from the received message bytes, without
reserializing the event. The Python check demarshals that field with libdbus and
compares the four header fields. The Rust test reconstructs the message with
`zbus::Message::from_parts`, checks the headers and calls `Event::try_from`.
For each GTK cache addition the test compares the complete event from
`Event::try_from`, `CacheEvents::try_from` and `AddAccessibleEvent::try_from`.
The direct conversion failed on all eight additions at [c16269b](https://github.com/odilia-app/atspi/commit/c16269b3661b0b565cae388f7b9e16456647b7de).
The synthetic tests cover flat fields, extra nesting, legacy dispatch and header validation.
The replay also checks the inserted text, the checked state and the sender of cache additions.

| Application | Signal group | Body signature | Decoded |
| --- | --- | --- | --- |
| Qt Widgets 5.15.19 | Events | `siiv(so)` | 29/29 |
| Qt Widgets 6.12.1 | Events | `siiva{sv}` | 30/30 |
| GTK 4.24.2 | Events | `siiva{sv}` | 27/27 |
| GTK 4.24.2 | Cache.AddAccessible | `((so)(so)(so)iiassusau)` | 8/8 |
| GTK 4.24.2 | Cache.Ready | empty | 0/1 (unknown member) |

## Capture scope

I used [07ffe99](https://github.com/odilia-app/atspi/commit/07ffe99f8105e5ae5ef7d7a4b2ec6e2f75bae348)
for the live runs. Each small native app ran separately under headless Sway with
a private session bus, accessibility bus and runtime directory. A Rust listener
registered for object, window, focus and cache signals before launch. I kept
only signals whose sender matched the app's PID via `GetConnectionUnixProcessID`.

I walked the accessible tree, queried `Cache.GetItems`, added a temporary button,
entered `QtProbe` (QTest key clicks) or `GtkProbe` (Gtk.Entry), checked a box,
renamed the window, removed the button and requested window close.
The counts describe these captures only. Neither Qt run produced a cache addition
or removal. No app emitted `RemoveAccessible` or a flat cache addition in these
runs. The GTK `Ready` row checks the current error explicitly.
