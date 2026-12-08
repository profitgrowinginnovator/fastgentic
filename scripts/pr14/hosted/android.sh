#!/usr/bin/env bash
set -euo pipefail
export PATH="$ANDROID_HOME/platform-tools:$ANDROID_HOME/cmdline-tools/latest/bin:$PATH"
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
adb install "$RUNNER_TEMP/starter.apk"
adb shell am start -W -n com.helloworld/.MainActivity
for attempt in {1..45}; do
    adb shell uiautomator dump /sdcard/view.xml >/dev/null && adb pull /sdcard/view.xml "$out/view.xml" >/dev/null
    if grep -qi 'Read topology record' "$out/view.xml" && grep -qi 'Ask about this node' "$out/view.xml"; then
        adb exec-out screencap -p >"$out/android.png"
        adb shell getprop ro.build.version.sdk | tee "$out/api.txt"
        exit 0
    fi
    sleep 2
done
adb exec-out screencap -p >"$out/android.png"
adb logcat -d -s ReactNativeJS AndroidRuntime >"$out/application.log"
exit 1
