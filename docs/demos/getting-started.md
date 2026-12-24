# Open a Fastgentic webchat

Use Apple Silicon macOS or x86-64 Linux and a Chromium browser for signing. Try the [illustrated walkthrough](webchat.md) as you go. Use only the supplied practice data.

## Install Fastgentic

Install the latest stable release with [Cargo Binstall](https://github.com/cargo-bins/cargo-binstall#installation).

```sh
cargo binstall fastgentic
fastgentic --version
```

Fastgentic supports macOS, Windows and GNU/Linux on x86-64 and ARM64.

## Try a demo

The [version 2 candidate](../operations/self-describing-demos.md) needs an installed runtime with `demo describe` and a signed publication for each example. Each example publishes independently. Preparation checks its signed snapshot and uses your installed Fastgentic runtime.

Pick a demo and run its two commands in a private terminal. `prepare` downloads and verifies the package. `run` starts a private case and opens a signed-in browser tab for each participant. Keep the terminal open. Each tab has its own permissions, even in the same browser.

### Invoice and onboarding

Start here for a quick tour without a model download. Open Northbank Print and choose **Release to payment queue**. Then record Noor Hamid’s consent and follow the next identity check.

```sh
fastgentic demo prepare github:profitgrowinginnovator/fastgentic@published:examples/review-desk/demo.json
fastgentic demo run review-desk
```

### Shared inbox

The [five-person inbox](../../examples/shared-inbox/README.md) has a separate package for the same two review subjects. After publication use the following commands.

```sh
fastgentic demo prepare github:profitgrowinginnovator/fastgentic@published:examples/shared-inbox/demo.json
fastgentic demo run shared-inbox
```

### House buying

Negotiate the offer on **18 Willow Avenue** in the buyer and seller tabs. Open **My matters** as either conveyancer or the estate agent. Follow **Your actions** under the summary to review evidence, countersign and hand over the keys. [Walk through the sale](webchat.md#one-property-five-people).

```sh
fastgentic demo prepare github:profitgrowinginnovator/fastgentic@published:examples/house-buying/demo.json
fastgentic demo run house-buying
```

### House buying with AI-assisted review

Try the same five roles with two local analysts. Install [Ollama](https://github.com/ollama/ollama/releases/tag/v0.40.21) first. Open the mortgage summary as the buyer’s conveyancer or the fixtures list as the seller’s conveyancer. Check the finding against the document before recording your decision.

```sh
fastgentic demo prepare github:profitgrowinginnovator/fastgentic@published:examples/house-buying-assisted/demo.json
fastgentic demo run house-buying-assisted
```

### Signing in

If a browser tab fails to open, use the printed local address and enter that participant’s **Invite code**. Add `--no-open` to launch manually. Keep codes private. Redirected output, `--json` and `--quiet` suppress codes and automatic sign-in.

### Come back to your work

Press Ctrl-C to stop the services. To reopen the same case, use the session ID shown by the first command.

```sh
fastgentic demo sessions house-buying
fastgentic demo run house-buying --resume SESSION_ID
```

Replace `house-buying` with any demo name. A fresh run creates a separate case. A resumed case keeps its original runtime and application. Practice credentials expire after 58 minutes and 20 seconds for a sale and four hours for the desk. Start a fresh session after expiry.

If preparation reports an unavailable snapshot, check that the release and its signed demo packages are published. If the CLI lacks `demo describe`, check the version available through Cargo Binstall before retrying.
