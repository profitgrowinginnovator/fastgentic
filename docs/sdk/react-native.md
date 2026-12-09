# React Native integration

The bare starter embeds the workspace in a native screen. The host application supplies the endpoint, authentication and navigation. The native assistant uses Button, View and Text and requires a fetch implementation exposing incremental response-body reads.

| Environment | Qualification |
| --- | --- |
| Bare React Native 0.88.2 | Generated native projects target iOS and Android. See the evidence for bundle and device results. |
| Expo | Compatibility with Expo Go and custom development clients is unverified. |
| Android API 36 emulator | Authenticated invocation, backgrounding, reconnection and secure bookmark recovery after process death passed. The emulator presented the camera permission dialog and system photo picker. [Device run](https://github.com/profitgrowinginnovator/fastgentic/actions/runs/48182381856/job/147894708413) |
| iPhone 17 Pro simulator, iOS 26.5 | Authenticated invocation, access-token renewal, backgrounding and secure bookmark restoration passed. After backend replacement, reauthentication restored the same result with unchanged execution and effect hashes. The system picker supported cancellation and selection of an 80-by-100 synthetic document. [Recovery](../evidence/pr-14/verified-restored-ios-summary.json) · [Picker](../evidence/pr-14/verified-picker-ios-summary.json) |
| Physical hardware | Camera capture and biometrics remain experimental. |

The [starter instructions](getting-started.md) cover loopback access. Use HTTPS and your application's authenticated session for remote endpoints. See the [native screen](../../examples/embedded-react-native/NativeApp.jsx) and [qualification evidence](../evidence/PR-14.md).

For a local simulation with the qualified browser assets, run the following from the repository root. The test reserves loopback port 49414 and closes the server afterwards.

```sh
PLAYWRIGHT_BROWSERS_PATH="$PWD/target/pr-08/browsers" target/pr-08/venv/bin/python scripts/pr14/mobile-simulation.py
```

This mounts the native starter with simulated touch controls in Chromium, submits the form against the signed application and checks that a full reload clears the entered credential. The simulator covers the form and SDK integration only. [Simulation result](../evidence/pr-14/mobile-simulation.log)

ReviewedDocumentPicker accepts a task and the host's DocumentPicker implementation. requestPermission receives an AbortSignal. After permission is granted, pick returns the document bytes or null for cancellation. Account changes and unmount abort the current action. The signed editor service separately checks import authority and the document digest. The supplied simulation exercises denial and cancellation using DOM-backed controls.

### Native qualification machine on December 8

The release's bare template requests Android compile SDK 37, build-tools 37.0.0 and NDK 27.1.12297006. The isolated command-line tools are installed under target/pr-14/android-sdk on the qualification Mac. Review the applicable licences interactively before installing the platform, emulator and ARM64 system image:

```sh
JAVA_HOME=/opt/homebrew/opt/openjdk/libexec/openjdk.jdk/Contents/Home target/pr-14/android-sdk/cmdline-tools/latest/bin/sdkmanager --sdk_root="$PWD/target/pr-14/android-sdk" --licenses
```

Local iOS builds require full Xcode and a compatible simulator runtime. The hosted qualification runs the generated app and XCTest on a macOS runner, so you can use the hosted path with only Command Line Tools installed locally.

## Testing iOS without a local Xcode installation

A standard GitHub-hosted macOS runner can build the bare React Native starter and run the iOS simulator. Xcode, CocoaPods build products and simulator devices stay on the runner. Record the runner image, `xcodebuild -version` and `xcrun simctl list runtimes` with each run. [GitHub macOS image inventory](https://github.com/actions/runner-images/blob/main/images/macos/macos-15-arm64-Readme.md)

For PR-14 qualification, give the job the verified CLI release, packed npm SDKs and the same signed application used on Android. Start the Fastgentic test service on that runner so the simulator can reach it, install and launch the generated starter, and retain device test logs and screenshots with credentials redacted. A simulator exercises native rendering, permission dialogs and lifecycle transitions. Hardware-dependent capabilities need separate physical-device evidence.

Android can run in parallel on a standard GitHub-hosted Ubuntu x86-64 runner. Use an API 36 x86-64 Android Virtual Device, check `emulator -accel-check`, then install the starter with ADB. Start the test service on the runner and use `adb reverse` for its loopback port as in the local Android walkthrough. Record the system image, application WASM digest, screenshots and redacted test results. Use the same digest and acceptance cases as the iOS job. [GitHub runner specifications](https://docs.github.com/en/actions/reference/runners/github-hosted-runners)

The hosted mobile workflow caches npm downloads, Gradle dependencies and reusable build outputs, the API 36 system image, and CocoaPods downloads. Android image entries use the SDK package revision. CocoaPods entries include the Xcode build, CocoaPods version and dependency inputs. Each run boots a clean device and installs the current starter; emulator user data, app credentials and screenshots stay outside the cache. Pull-request caches can be reused on reruns of the same PR. A successful run on the default branch can warm caches for later PRs. GitHub may evict old entries. [GitHub cache scope and eviction](https://docs.github.com/en/actions/reference/workflows-and-actions/dependency-caching)

In the bare network starter, a completed or restored workspace exposes **Choose document photo** and **Photograph a document**. Each button rechecks access to the execution. Choosing a photo opens the system's selection UI. Taking a photo asks for camera access when the device supports it. Cancelling returns to the workspace. The starter displays the selected image locally and discards the preview when the workspace closes. A customer integrating document submission should use the separately authorized reviewed-document import.

The native image picker is an MIT-licensed dependency of this starter. The headless and React Native SDK packages do not require it. The hosted suites use a synthetic image for photo selection. Simulator results cannot qualify physical camera capture.


## Iterating on native qualification

Keep the PR in draft while changing the starter or its device tests. The mobile preflight runs on Linux. The normal SDK, Rust and security checks continue to run. Marking the PR ready for review triggers the full native suite and, for changes covered by release packaging, the six-platform packaging checks. Publication still runs on main.

From the repository root, run the mobile harness syntax checks locally:

```sh
bash scripts/pr14/hosted/preflight.sh
```

With the signed fixtures installed, reproduce the durable checkpoint comparison locally on Apple Silicon:

```sh
FASTGENTIC_MOBILE_PLATFORM=macos-arm64 python3 scripts/pr14/recovery-regression.py
```

For a device-specific issue, push a feature branch and dispatch just the affected test. Substitute the name of your branch:

```sh
gh workflow run hosted-mobile.yml --ref YOUR_BRANCH -f scope=ios-picker
```

Available scopes are `preflight`, `android`, `ios-onboarding`, `ios-picker`, `ios-recovery`, `ios` and `full`. The two standalone UI tests sign in against the real backend. Recovery runs both sides of the credential rotation and verifies durable state. A focused receipt covers only its selected scope. Full qualification runs both platforms from fresh installations.
