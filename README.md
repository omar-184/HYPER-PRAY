# HYPER-PRAY

Prayer times, adhan, reminders, qibla, silence during prayers and the adhkar
after prayer, in Arabic, for Android and Windows. Written in Rust, with a thin
Java layer for what only Android can do. What it does and how it is built is in
[docs/SPEC.md](docs/SPEC.md).

- `cargo test` checks the core, the sync and every screen. With `HP_SHOTS` set
  to a folder, pictures of the screens are left there.
- `cargo run -p hp-app` opens the app on a computer.
- `scripts/build-android.sh` builds the APK.
- `scripts/android-check.sh APK` checks the screens, the adhan and silence on an
  emulator; `scripts/windows-check.ps1 EXE` opens the Windows app.

**Sound.** The app carries no adhan recording: until the person chooses their
own file in the settings, a soft tone made for this app sounds instead.

**Fonts.** Vazirmatn and Scheherazade New, unchanged, under the SIL Open Font
License; the licences are beside them in `crates/hp-app/ui/fonts`.

Licence: AGPL-3.0-only.
