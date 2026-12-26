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
# Its passing notice, "Messages is syncing", would move this app's away from
# where the check looks for it.
adb shell pm disable-user --user 0 com.google.android.apps.messaging > /dev/null 2>&1
# 11 in the morning in Amman: between two prayers on any day of the year, so
# nothing is due and no silence is on while the screens are looked at.
clock $(($(date -u -d "$(date -u +%F) 08:00" +%s) * 1000))
adb install -r "$apk" || exit 1
adb shell pm grant "$pkg" android.permission.POST_NOTIFICATIONS
adb shell cmd notification allow_dnd "$pkg"

files="/data/user_de/0/$pkg/files"
shot() { adb exec-out screencap -p > "$out/$1.png"; }
# The emulator's own apps can hang while it is busy, and the message about it
# would take the taps. This app hanging is a failure, and stays one.
unblock() {
  local stuck
  stuck="$(adb shell dumpsys window windows | grep -oE 'Application Not Responding: [A-Za-z0-9_.]+' | head -1)"
  stuck="${stuck##* }"
  [ -z "$stuck" ] && return
  if [ "$stuck" = "$pkg" ]; then miss "the app answers"; return; fi
  echo "note  $stuck hangs; stopping it"
  adb shell am force-stop "$stuck"
  sleep 2
}
# Taps a place given in parts of the screen, from its top left.
tap() { unblock; adb shell input tap $((wide * $1 / 1000)) $((tall * $2 / 1000)); sleep "${3:-1}"; }
size="$(adb shell wm size | grep -oE '[0-9]+x[0-9]+' | tail -1)"
wide="${size%x*}"; tall="${size#*x}"

echo "== opening the app for the first time"
adb logcat -c
adb shell am start -W -n "$pkg/.MainActivity" > "$out/start.txt"
says 'next prayer: [0-9]+' 30 "opening the app sets the next prayer's alarm"
says 'the screens are open' 30 "the screens open"
sleep 5
unblock
adb shell cat "$files/settings.json" > /dev/null 2>&1 \
  && miss "nothing is chosen for the person" || pass "nothing is chosen for the person"
shot 1-first
tap 500 500 3
adb shell cat "$files/settings.json" | grep -q '"city"' \
  && pass "a city can be chosen" || miss "a city can be chosen"
shot 2-home

echo "== the time left, in the notifications"
is "$(log | grep -oE 'the bar counts to [0-9]+' | tail -1 | grep -oE '[0-9]+$')" "$(next)" \
  "the bar counts to the next prayer"
adb shell dumpsys notification --noredact | grep -A25 'NotificationRecord.*app.hyperpray' \
  | grep -q 'channel=bar.*ONGOING\|flags=.*ONGOING' && pass "it stays there" || miss "it stays there"
adb shell cmd statusbar expand-notifications; sleep 3
shot 2-notifications
tap 915 451 2
shot 2-notifications-open
# The countdown never rests, which uiautomator waits for. So by the picture:
# where the five times are written, the closed one leaves plain ground.
written() {
  convert "$out/$1.png" -resize 400x889! -crop 200x40+185+478 +repage -colorspace Gray \
    -format '%[fx:standard_deviation>0.03]' info:
}
is "$(written 2-notifications) $(written 2-notifications-open)" "0 1" \
  "pulled open, it shows the day's times"
adb shell cmd statusbar collapse; sleep 2

echo "== the adhkar"
# The button's place depends on the phone's bars, so a few are tried.
adb logcat -c
for y in 330 350 370 390 410; do
  tap 500 "$y" 1
  adb shell cat "$files/wird.json" 2> /dev/null | grep -q '"istighfar":' && break
done
for _ in 1 2 3; do tap 500 450 1; done
sleep 1
shot 3-adhkar
adb shell cat "$files/wird.json" | grep -q '"istighfar":3' \
  && pass "taps are counted and kept" || { miss "taps are counted and kept"; adb shell cat "$files/wird.json"; }
where() { adb shell cat "$files/wird.json" | grep -oE '"at":"[^"]*"' | tr '\n' ' '; }
at="$(where)"
adb shell input swipe $((wide / 5)) $((tall / 2)) $((wide * 9 / 10)) $((tall / 2)) 200; sleep 2
shot 4-turned
[ -n "$at" ] && [ "$(where)" != "$at" ] \
  && pass "a swipe turns the page" || { miss "a swipe turns the page"; where; }
adb shell input keyevent BACK; sleep 1
shot 5-back

echo "== its sheets"
i=0
for x in 870 685 500 315 130; do
  i=$((i + 1))
  tap "$x" 935 2
  shot "6-sheet$i"
  adb shell input keyevent BACK; sleep 1
done
adb shell input keyevent BACK; sleep 2
adb shell dumpsys activity activities | grep -E 'ResumedActivity' | grep -q "$pkg" \
  && miss "back leaves the app at last" || pass "back leaves the app at last"

echo "== silence is switched on"
adb shell am force-stop "$pkg"
adb shell "echo '{\"city\":\"JO.Amman\",\"quiet_on\":true}' > $files/settings.json"
adb shell "chown \$(stat -c %u:%g $files) $files/settings.json; restorecon $files/settings.json"
adb logcat -c
adb shell am start -W -n "$pkg/.MainActivity" > /dev/null
says 'next prayer: [0-9]+' 30 "the alarms are set by the settings"
says 'next change of silence: [0-9]+' 10 "silence is planned"
sleep 2

echo "== a prayer comes, phone locked and asleep"
adb shell locksettings set-pin 1234 > /dev/null
prayer="$(next)"
is "$(ringer)" 2 "the sound is on before"
clock $((prayer - 40000))
adb shell input keyevent KEYCODE_SLEEP
adb shell dumpsys battery unplug
says 'due: prayer adhan, [0-9]{1,4} ms late' 70 "the adhan is less than 10 s late"
says 'playing adhan, 183 s' 10 "the whole adhan sounds"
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
adb shell cmd notification set_dnd off
adb shell cmd audio set-ringer-mode NORMAL
sleep 1
is "$(ringer)" 2 "the person's change is made"
clock $(("$(ends)" - 15000))
says 'sound left as the person set it' 60 "their choice is noticed"
is "$(ringer)" 2 "their choice stays"

echo "== the phone is turned face down during the adhan"
lies() { adb emu sensor set acceleration "0:0:$1" > /dev/null; }
lies 9.8
prayer="$(next)"
clock $((prayer - 15000))
says 'playing adhan' 60 "the adhan sounds again"
sleep 2
log | grep -q 'turned face down' && miss "it goes on while the phone lies face up" \
  || pass "it goes on while the phone lies face up"
lies -9.8
says 'turned face down' 10 "turned over, it stops"
sleep 1
adb shell dumpsys activity services "$pkg" | grep -q AdhanService \
  && miss "nothing plays any more" || pass "nothing plays any more"
lies 9.8
clock $(("$(ends)" - 5000))
says 'sound back: 0 to 2' 60 "and silence still ends by itself"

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
adb shell dumpsys user | grep -q RUNNING_LOCKED \
  && pass "the phone has not been unlocked" || miss "the phone has not been unlocked"
# The emulator's clock goes back to the real time when it restarts, and the
# next prayer can then be the one just silenced, which is not silenced twice.
# So on to the day after it.
clock $((prayer + 23 * 3600 * 1000))
says 'next prayer: [0-9]+' 30 "the day after has its own prayers"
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
adb shell dumpsys meminfo "$pkg" | grep -E 'TOTAL PSS|TOTAL:' | head -2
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
