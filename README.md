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

**Sound.** The adhan, followed by its dua, is
[Azan.ogg](https://commons.wikimedia.org/wiki/File:Azan.ogg) by Andrewler, under
[CC BY-SA 4.0](https://creativecommons.org/licenses/by-sa/4.0/); its loudness was
evened out and it was made mono, and `adhan.ogg` stays under that licence. The
person can choose their own file instead. The soft tone was made for this app.

**Fonts.** Vazirmatn and Scheherazade New, unchanged, under the SIL Open Font
License; the licences are beside them in `crates/hp-app/ui/fonts`.

Licence: AGPL-3.0-only.

**Releases.** Raise `version` in `Cargo.toml`, write `docs/releases/vX.Y.Z.md`,
and push the tag `vX.Y.Z`, or publish a pre-release with that tag on GitHub. Once every check has passed, CI publishes the files
and installed apps update themselves. The signing key is in the repository's
secrets `ANDROID_KEYSTORE_BASE64` and `ANDROID_KEYSTORE_PASSWORD`; without it
nothing is published. If the key is lost, installed apps can never be updated.
