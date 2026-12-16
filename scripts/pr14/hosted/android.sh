#!/usr/bin/env bash
set -euo pipefail
export PATH="$ANDROID_HOME/platform-tools:$ANDROID_HOME/cmdline-tools/latest/bin:$PATH"
script=$(cd "$(dirname "$0")" && pwd)
project=$1
out=$2
mkdir -p "$out"
cd "$project/android"
./gradlew --no-daemon --build-cache :app:assembleRelease -PreactNativeArchitectures=x86_64 --max-workers=2
unsigned=app/build/outputs/apk/release/app-release-unsigned.apk
tools=$(find "$ANDROID_HOME/build-tools" -name apksigner | sort -V | tail -1)
keytool -genkeypair -alias smoke -keystore "$RUNNER_TEMP/smoke.p12" -storepass ephemeral -keypass ephemeral -dname CN=Simulator -keyalg RSA -validity 1
"$tools" sign --ks "$RUNNER_TEMP/smoke.p12" --ks-pass pass:ephemeral --out "$RUNNER_TEMP/starter.apk" "$unsigned"
image='system-images;android-36;google_apis;x86_64'
export ANDROID_USER_HOME="$HOME/.android"
export ANDROID_AVD_HOME="$ANDROID_USER_HOME/avd"
mkdir -p "$ANDROID_AVD_HOME"
echo no | "$ANDROID_HOME/cmdline-tools/latest/bin/avdmanager" create avd --name fastgentic --package "$image" --device pixel_6 --path "$ANDROID_AVD_HOME/fastgentic.avd"
sudo chown "$(id -u):$(id -g)" /dev/kvm
emulator="$ANDROID_HOME/emulator/emulator"
"$emulator" -list-avds | tee "$out/devices.txt"
grep -Fxq fastgentic "$out/devices.txt"
"$emulator" -accel-check | tee "$out/acceleration.txt"
"$emulator" -avd fastgentic -accel on -no-window -no-audio -no-snapshot -gpu swiftshader_indirect >"$out/emulator.log" 2>&1 &
trap 'adb emu kill >/dev/null 2>&1 || true' EXIT
emulator_pid=$!
for attempt in {1..120}; do
    if ! kill -0 "$emulator_pid" 2>/dev/null; then cat "$out/emulator.log"; exit 1; fi
    if adb get-state 2>/dev/null | grep -qx device; then break; fi
    sleep 2
done
adb get-state | grep -qx device
timeout 300 bash -c 'until [[ "$(adb shell getprop sys.boot_completed | tr -d "\r")" = 1 ]]; do sleep 2; done'
adb shell wm dismiss-keyguard
adb install --no-incremental "$RUNNER_TEMP/starter.apk"
photo=/sdcard/Pictures/fastgentic-document.png
expected=$(sha256sum "$script/document.png" | cut -d' ' -f1)
# The external storage transport can disconnect briefly just after boot.
for attempt in 1 2 3; do
    if timeout 30 adb wait-for-device && timeout 30 adb shell mkdir -p /sdcard/Pictures &&
        timeout 30 adb push "$script/document.png" "$photo" &&
        [[ "$(timeout 30 adb shell sha256sum "$photo" | cut -d' ' -f1)" == "$expected" ]]; then
        break
    fi
    if [[ "$attempt" = 3 ]]; then echo "Could not stage the verified picker fixture" >&2; exit 1; fi
done
adb shell am broadcast -a android.intent.action.MEDIA_SCANNER_SCAN_FILE -d file:///sdcard/Pictures/fastgentic-document.png
adb shell am start -W -n com.helloworld/.MainActivity
wait_for_controls() {
    local phase=$1
    for attempt in {1..45}; do
        if adb shell uiautomator dump /sdcard/view.xml >/dev/null &&
            adb pull /sdcard/view.xml "$out/$phase.xml" >/dev/null &&
            grep -qi 'Read topology record' "$out/$phase.xml" &&
            grep -qi 'Ask about this node' "$out/$phase.xml"; then
            adb exec-out screencap -p >"$out/$phase.png"
            return 0
        fi
        sleep 2
    done
    adb logcat -d -s ReactNativeJS AndroidRuntime >"$out/application.log"
    return 1
}
wait_for_controls android
# Wait for the launcher to finish taking foreground before resuming the starter.
adb shell am start -W -a android.intent.action.MAIN -c android.intent.category.HOME
adb shell am start -W -n com.helloworld/.MainActivity
wait_for_controls foreground
adb shell am force-stop com.helloworld
if adb shell pidof com.helloworld >/dev/null; then exit 1; fi
adb shell am start -W -n com.helloworld/.MainActivity
wait_for_controls relaunched
adb shell getprop ro.build.version.sdk | tee "$out/api.txt"

python3 "$script/android-session.py" --token-file "$RUNNER_TEMP/mobile-token" --catalogue-token-file "$RUNNER_TEMP/signed-catalogue/token" --evidence "$out"
