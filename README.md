# HYPER-PRAY

Prayer times, adhan, reminders, qibla, silence during prayers and the adhkar
after prayer, in Arabic, for Android and Windows. Written in Rust, with a thin
Java layer for what only Android can do. What it does and how it is built is in
[docs/SPEC.md](docs/SPEC.md).

**State:** the core and Android's alarms, silence, compass and widgets are
there, behind a plain trial screen, and so is the engine that syncs marks. The
real screens, the adhkar and Windows come next.

- `cargo test` checks the core.
- `scripts/build-android.sh` builds the APK.
- `scripts/android-check.sh APK` checks the adhan and silence on an emulator.

Licence: AGPL-3.0-only.
