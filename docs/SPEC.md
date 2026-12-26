# HYPER-PRAY: version 1

An offline prayer app in Rust for Android and Windows. Arabic only, right to left.

## Decided by the owner (2026-12-25)

- Rust and Slint, like Hypercube. Its own app, in this repository.
- Android and Windows.
- Prayer times, next-prayer countdown, Hijri date, settings, and the after-prayer adhkar.
- Adhan and reminders, qibla compass, home-screen widgets, auto-silent during prayer.
- The look of the finished adhkar app.
- The five daily adhkar marks sync between phone and laptop over the home Wi-Fi.
- The parts that do not need the adhkar app come first: times, alarms, silence,
  qibla and widgets. Its look, text and marks follow once it is finished.

## Parts

| Part | Job |
|---|---|
| `hp-core` | Times, Hijri dates, qibla angle, reminders, silent periods, adhkar text and marks. No interface code |
| `hp-sync` | Pairing and syncing marks |
| `hp-app` | The Slint screens, shared by both systems |
| `android/` | A thin Java layer for what only Android can do: alarms, adhan playback, widgets, compass, silent mode. It asks `hp-core` for every time and date |

## Behaviour

**Times.** Calculated on the device from the city and its altitude. Each prayer can be moved by some minutes. The same rules and cities as the adhkar app, so the two never disagree.

**Home.** The current prayer's sky, the next prayer and its counter. For 30 minutes after a prayer it counts up from the adhan and offers that prayer's adhkar; then it counts down. The list below is the day of the prayer counted to, so at night it is the next day's.

**Adhan.** An alarm-clock alarm for each prayer, set again after a restart, a time change, a time-zone change or an update. Per prayer: adhan, short sound, notice only, or off. On Windows it sounds only while the app is running.

The app comes with one recording of the adhan and its dua, freely licensed and credited in the settings and the README. It has no "الصلاة خير من النوم", so Fajr sounds like the others. The person can choose their own file, which is copied into the app. The short sound is a soft tone made for this app. The app's own copy also sounds before the phone is first unlocked.

**Adhkar.** The adhkar app itself, rebuilt: the same text, order and counts, a tap to count, a swipe to pass, taking back, the closing page, the whole panel and the month's record. Someone in the middle is only told that a new prayer has come.

**Looks.** The sky of the prayer, a white page, or the panel's colours; the last two follow the system's light or dark setting.

**Time left.** A lasting, silent notification counts down to the next prayer; opened, it also shows the day's five times. Android counts by itself, so nothing of the app runs for it. It can be switched off.

**Turning the phone over.** Face down, the phone stops the adhan. One that already lay face down has to be picked up first. It can be switched off.

**Hijri calendar.** Months by Umm al-Qura with the person's own shift, the civil date in every day, any day's prayer times, the days left to each occasion, and the days it is good to fast. The two Eids and the three days after Adha are never offered for fasting. A silent notice half an hour after the Maghrib before is there for those who switch it on.

**Updates.** Once a day the app asks GitHub for this repository's latest release, and sends nothing about the person. It fetches a newer file, checks its SHA-256, and installs it when nothing was announced in the last 15 minutes, nothing is due in the next 20, and the phone is not silenced for a prayer. Android fetches over Wi-Fi only and takes nothing without the app's own signature; Android 10 and 11 ask the person to confirm. The Windows program is not signed: there the checksum only finds a damaged file, so the safety of the releases rests on the safety of the GitHub account. It can be switched off.

**First start.** It asks for the city, since the times are only right for the right city.

**Reminders.** Any number, before or after chosen prayers, on chosen weekdays, including iqama.

**Auto-silent.** Off until switched on. Starts at the adhan for 45 minutes (90 on Friday), changeable per prayer. It puts back the sound mode it found, also after a restart, and leaves the phone alone if the person changed the mode meanwhile.

**Qibla.** Direction from true north, with the sensor's accuracy. On Windows, the angle only.

**Hijri.** Umm al-Qura, with a shift of up to 2 days either way.

**Widgets.** Two: next prayer with its counter, and the whole day.

**Sync.** Off until two devices are paired with a code shown on one and typed on the other. Encrypted, on the local network only. Two sets of marks are merged by the newest change to each prayer, so a mark is never lost because one device was away.

## Rules

- No accounts, telemetry or ads. Nothing leaves the home network.
- No code, recordings, pictures, fonts or data taken from other prayer apps. Every sound and font needs a licence that allows sharing, listed in the repository.
- Quran and adhkar text comes from the adhkar app unchanged, and a test holds it to that text's checksum, taken when it was compared letter by letter.

## Done means

1. Times match the adhkar app for every one of its cities on every day of a year.
2. An alarm fires on an Android emulator with the screen locked, and again after a restart.
3. Silent mode ends on time and restores the earlier mode, also after a restart.
4. Marks made on two devices while apart are all there after they meet.
5. Counting to the last dhikr marks the prayer; taps and swipes reach the app on an Android emulator.
6. Every screen reads right to left with nothing cut off at 360 px wide.
