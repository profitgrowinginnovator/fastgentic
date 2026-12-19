#!/usr/bin/env bash
set -euo pipefail
project=$1
out=$2
scope=${MOBILE_SCOPE:-full}
case "$scope" in
    full|ios|ios-recovery|ios-onboarding|ios-picker) ;;
    *) echo "Unsupported iOS scope: $scope" >&2; exit 2 ;;
esac
script=$(cd "$(dirname "$0")" && pwd)
mkdir -p "$out"
cd "$project/ios"
xcodebuild -version | tee "$out/xcode.txt"
xcrun simctl list devices available -j >"$out/devices.json"
device=$(python3 - "$out/devices.json" <<'PY'
import json, sys
devices = json.load(open(sys.argv[1]))["devices"]
for runtime in reversed(sorted(devices)):
    phones = [d for d in devices[runtime] if d["name"].startswith("iPhone") and d["isAvailable"]]
    if ".iOS-" in runtime and phones:
        print(phones[0]["udid"])
        break
else:
    sys.exit("Runner has no available iPhone simulator")
PY
)
xcrun simctl boot "$device"
trap 'xcrun simctl shutdown "$device" || true' EXIT
xcrun simctl bootstatus "$device" -b
xcrun simctl addmedia "$device" "$script/document.png"
ruby "$script/ios-test-target.rb" "$script/session.swift" "$RUNNER_TEMP/mobile-token" "$RUNNER_TEMP/signed-catalogue/token"
pod install
build="$RUNNER_TEMP/fg-derived"
if [[ "$scope" = full || "$scope" = ios ]]; then
    xcodebuild -workspace HelloWorld.xcworkspace -scheme HelloWorld -configuration Release -destination "id=$device" -derivedDataPath "$build" CODE_SIGN_IDENTITY=- build >"$out/xcodebuild.log" 2>&1
    app="$build/Build/Products/Release-iphonesimulator/HelloWorld.app"
    bundle=$(/usr/libexec/PlistBuddy -c 'Print CFBundleIdentifier' "$app/Info.plist")
    xcrun simctl install "$device" "$app"
    xcrun simctl launch "$device" "$bundle"
    swiftc "$script/visible.swift" -o "$RUNNER_TEMP/fg-visible"
    wait_for_controls() {
        local phase=$1
        for attempt in {1..25}; do
            xcrun simctl io "$device" screenshot "$out/$phase.png"
            if "$RUNNER_TEMP/fg-visible" "$out/$phase.png" >"$out/$phase.txt"; then return 0; fi
            sleep 2
        done
        return 1
    }
    wait_for_controls ios
    xcrun simctl terminate "$device" "$bundle"
    xcrun simctl launch "$device" "$bundle"
    wait_for_controls relaunched
fi

run_session() {
    local phase=$1 method=$2 status=0
    local result="$RUNNER_TEMP/$phase.xcresult"
    xcodebuild -workspace HelloWorld.xcworkspace -scheme SignedSession -configuration Release \
      -destination "id=$device" -parallel-testing-enabled NO -derivedDataPath "$build" \
      "-only-testing:SignedSession/SignedSession/$method" -resultBundlePath "$result" CODE_SIGN_IDENTITY=- test >"$RUNNER_TEMP/$phase.log" 2>&1 || {
        grep -E 'error:|failed -|Executed [0-9]+ test' "$RUNNER_TEMP/$phase.log" | tail -15
        status=1
    }
    xcrun xcresulttool get test-results summary --path "$result" >"$out/$phase-summary.json"
    xcrun xcresulttool export attachments --path "$result" --output-path "$RUNNER_TEMP/$phase-attachments"
    python3 - "$RUNNER_TEMP/$phase-attachments" "$out" "$phase" <<'PYTHON'
import json, pathlib, shutil, sys
folder, out = map(pathlib.Path, sys.argv[1:3])
phase = sys.argv[3]
items = json.loads((folder / "manifest.json").read_bytes())
photos = [a for test in items for a in test["attachments"] if a["suggestedHumanReadableName"].startswith(phase)]
if not photos:
    sys.exit(0)
if len(photos) != 1:
    sys.exit(f"Expected one {phase} screenshot")
shutil.copy2(folder / photos[0]["exportedFileName"], out / f"{phase}.png")
PYTHON
    test "$status" -eq 0 && test -s "$out/$phase.png"
}
case "$scope" in
    ios-picker) run_session picker-ios testDocumentPicker; exit ;;
    ios-onboarding) run_session onboarding-ios testOnboardingConsent; exit ;;
esac
run_session authenticated-ios testAuthenticatedSession
python3 "$script/recovery.py" checkpoint "$out"
repo=$(cd "$script/../../.." && pwd)
(
    cd "$repo"
    python3 "$script/recovery.py" restart "$out"
)
cp "$RUNNER_TEMP/mobile-token" SignedSession/session.txt
run_session restored-ios testRestoreAfterBackendRestart
python3 "$script/recovery.py" verify "$out"
if [[ "$scope" = ios-recovery ]]; then exit 0; fi
# Both UI features must pass. Preserve independent receipts if either fails.
failed=0
run_session catalogue-ios testSharedCatalogue || failed=1
run_session signed-catalogue-ios testSignedCatalogue || failed=1
run_session onboarding-ios testOnboardingConsent || failed=1
run_session picker-ios testDocumentPicker || failed=1
exit "$failed"
