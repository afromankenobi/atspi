# Replaying native AT-SPI signals for [#391](https://github.com/odilia-app/atspi/pull/391)

This branch adds fixtures and a [Rust integration test](../toolkit_replay.rs) to
[2f3e21e](https://github.com/odilia-app/atspi/commit/2f3e21e5ad8811b8d8967bf787a2289be03dfb40).
It leaves the decoder unchanged. The test needs no display, bus or toolkit.

```sh
git clone --single-branch -b check/391-wire-replay https://github.com/afromankenobi/atspi.git atspi-replay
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
It also checks the inserted text, the checked state and the sender of cache additions.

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

## Separate rebase experiment

The [trial branch](https://github.com/afromankenobi/atspi/tree/8e9641917380a3fd21caf8c84c4687003a0a9b84)
applies the migration after [#381](https://github.com/odilia-app/atspi/pull/381)
at `6188ca7`. It includes adaptations for spawning, timeouts and lazy discovery.
To rerun the tests on Linux with Rust 1.89.0, dbus-run-session, busctl and the
AT-SPI bus launcher installed, start in a fresh directory.

```sh
git clone --single-branch -b check/391-after-381 https://github.com/afromankenobi/atspi.git atspi-trial
cd atspi-trial
(
  set -eu
  unset DISPLAY WAYLAND_DISPLAY AT_SPI_BUS_ADDRESS
  runtime=$(mktemp -d /tmp/atspi-trial-XXXXXXXX)
  export XDG_RUNTIME_DIR="$runtime" ATSPI_DBUS_IMPLEMENTATION=dbus-daemon GSETTINGS_BACKEND=memory
  dbus-run-session -- sh -ec '
    address=$(busctl --user call org.a11y.Bus /org/a11y/bus org.a11y.Bus GetAddress)
    case "$address" in *"unix:path=$XDG_RUNTIME_DIR/"*) ;; *) exit 1 ;; esac
    cargo test --locked -p atspi-connection
    cargo test --locked -p atspi-connection --features tokio
    cargo test --locked --workspace
  '
)
```

I got 21 passes in each connection run (8 unit tests and 13 doctests),
then 1,252 passes and 31 ignored in the workspace run. I also ran
the `atspi-test-p2p` binary in a separate isolated graphical
session with gedit installed. It verified registration, root name and removal.
