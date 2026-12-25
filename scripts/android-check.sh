#!/usr/bin/env bash
# Checks on a running emulator what cannot be checked without Android: that
# the adhan sounds with the phone locked and asleep, that silence begins and
# ends and gives the sound mode back, and that all of it survives a restart,
# before the phone is first unlocked. Moves the emulator's clock to each
# prayer. Never run it on your own phone: it sets a PIN and restarts it.
# Usage: scripts/android-check.sh APK
set -uo pipefail

apk="$1"
out="out/android-check"
pkg="app.hyperpray"
mkdir -p "$out"
fail=0

pass() { echo "pass  $1"; }
miss() { echo "FAIL  $1"; fail=1; }
log() { adb logcat -d -s HyperPray:V; }

# Waits up to $2 seconds for the log to say $1; $3 names the check.
says() {
  for _ in $(seq "$2"); do
    if log | grep -qE "$1"; then pass "$3"; return 0; fi
    sleep 1
  done
  miss "$3"
  log | tail -15
  return 1
}

is() { if [ "$1" = "$2" ]; then pass "$3"; else miss "$3: got $1, want $2"; fi; }

next() { log | grep -oE 'next prayer: [0-9]+' | tail -1 | grep -oE '[0-9]+$'; }
# When the silence that is on now ends: it depends on the prayer and the day.
ends() { log | grep -oE 'change of silence: [0-9]+' | tail -1 | grep -oE '[0-9]+$'; }
ringer() { adb shell settings get global mode_ringer | tr -d '\r'; }

# Moves the clock to $1 (milliseconds since 1970), with an empty log.
clock() {
  adb logcat -c
  adb shell "date @$(($1 / 1000))" > /dev/null
  adb shell am broadcast -a android.intent.action.TIME_SET > /dev/null 2>&1
}

ready() {
  adb wait-for-device
  for _ in $(seq 120); do
    [ "$(adb shell getprop sys.boot_completed | tr -d '\r')" = 1 ] && break
    sleep 2
  done
  adb root > /dev/null; sleep 3; adb wait-for-device
}

adb root > /dev/null; sleep 3; adb wait-for-device
adb shell settings put global auto_time 0
adb shell settings put global hide_error_dialogs 1
adb install -r "$apk" || exit 1
adb shell pm grant "$pkg" android.permission.POST_NOTIFICATIONS
adb shell cmd notification allow_dnd "$pkg"

echo "== opening the app"
adb logcat -c
adb shell am start -W -n "$pkg/.MainActivity" > "$out/start.txt"
says 'next prayer: [0-9]+' 30 "opening the app sets the next prayer's alarm"
sleep 3
adb exec-out screencap -p > "$out/1-screen.png"
for _ in 1 2 3 4; do
  adb shell uiautomator dump /sdcard/ui.xml > /dev/null 2>&1
  adb pull /sdcard/ui.xml "$out/ui.xml" > /dev/null 2>&1
  at="$(python3 - "$out/ui.xml" <<'PY'
import re, sys, xml.etree.ElementTree as ET
for n in ET.parse(sys.argv[1]).getroot().iter("node"):
    if n.get("class") == "android.widget.CheckBox":
        a, b, c, d = map(int, re.findall(r"\d+", n.get("bounds")))
        print((a + c) // 2, (b + d) // 2)
PY
)"
  [ -n "$at" ] && break
  adb shell input swipe 500 1500 500 900 300
  sleep 2
done
# shellcheck disable=SC2086
[ -n "$at" ] && adb shell input tap $at || miss "the switch for silence is on the screen"
sleep 2
adb shell cat "/data/user_de/0/$pkg/files/settings.json" | grep -q '"quiet_on": true' \
  && pass "silence can be switched on" || miss "silence can be switched on"
adb shell input swipe 500 1500 500 300 300; sleep 2
adb exec-out screencap -p > "$out/2-widgets.png"

echo "== a prayer comes, phone locked and asleep"
adb shell locksettings set-pin 1234 > /dev/null
prayer="$(next)"
is "$(ringer)" 2 "the sound is on before"
clock $((prayer - 40000))
adb shell input keyevent KEYCODE_SLEEP
adb shell dumpsys battery unplug
says 'due: prayer adhan, [0-9]{1,4} ms late' 70 "the adhan is less than 10 s late"
says 'playing adhan' 10 "the adhan sounds"
says 'silent: 2 to 0' 10 "silence begins"
sleep 2
is "$(ringer)" 0 "the phone is silent"
adb shell dumpsys notification --noredact | grep -q 'حان وقت صلاة' \
  && pass "the notice is shown" || miss "the notice is shown"
sleep 2
log | grep -c 'due: prayer' | { read -r n; is "$n" 1 "it is announced once"; }

echo "== silence ends, phone in deep sleep"
clock $(("$(ends)" - 30000))
sleep 2
# Not possible before a prayer: Android stays awake for an alarm clock.
idle="$(adb shell dumpsys deviceidle force-idle)"
case "$idle" in *forced*deep*) pass "the phone is in deep sleep" ;; *) miss "deep sleep: $idle" ;; esac
is "$(ringer)" 0 "still silent just before the end"
says 'sound back: 0 to 2' 60 "silence ends by itself"
sleep 2
is "$(ringer)" 2 "the sound is back"
adb shell dumpsys deviceidle unforce > /dev/null

echo "== the person turns the sound on during silence"
prayer="$(next)"
clock $((prayer - 15000))
says 'silent: 2 to 0' 60 "silence begins again"
adb shell cmd audio set-ringer-mode NORMAL
sleep 1
is "$(ringer)" 2 "the person's change is made"
clock $(("$(ends)" - 15000))
says 'sound left as the person set it' 60 "their choice is noticed"
is "$(ringer)" 2 "their choice stays"

echo "== a restart during silence, and the phone not unlocked after it"
prayer="$(next)"
clock $((prayer - 15000))
says 'silent: 2 to 0' 60 "silence begins before the restart"
adb reboot
sleep 10
ready
says 'setting alarms again: android.intent.action.LOCKED_BOOT_COMPLETED' 90 \
  "alarms are set again before the first unlock"
adb shell dumpsys alarm | grep -q "$pkg.EVENT.prayer" \
  && pass "Android holds the prayer's alarm" || miss "Android holds the prayer's alarm"
adb shell settings put global auto_time 0
# The emulator's clock goes back to the real time when it restarts, so the
# silence is over, or a new one runs until its own end.
adb shell dumpsys user | grep -q RUNNING_LOCKED \
  && pass "the phone has not been unlocked" || miss "the phone has not been unlocked"
prayer="$(next)"
clock $((prayer - 40000))
says 'due: prayer adhan, [0-9]{1,4} ms late' 70 "the adhan comes before the first unlock"
says 'playing adhan' 10 "and sounds"
clock $(("$(ends)" - 15000))
says 'sound back: 0 to 2' 60 "silence ends after the restart"
sleep 2
is "$(ringer)" 2 "the sound from before the restart is back"
adb exec-out screencap -p > "$out/3-locked.png"

adb logcat -d > "$out/log.txt"
grep -iE 'audiofocus|focus request' "$out/log.txt" | tail -5
# Small copies in the log, for looking at without a download.
for shot in "$out"/*.png; do
  echo "SHOT $(basename "$shot") $(convert "$shot" -resize 400x -quality 60 jpg:- | base64 -w0)"
done
if grep -q "FATAL EXCEPTION" "$out/log.txt" && grep -A2 "FATAL EXCEPTION" "$out/log.txt" | grep -q "$pkg"; then
  miss "no crash"; grep -A12 "FATAL EXCEPTION" "$out/log.txt" | head -40
else
  pass "no crash"
fi
[ "$fail" = 0 ] && echo "ALL PASSED" || echo "SOMETHING FAILED"
exit "$fail"
