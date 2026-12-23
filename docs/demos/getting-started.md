# Open a Fastgentic webchat

Use Apple Silicon macOS and a Chromium browser for signing. Try the [illustrated walkthrough](webchat.md) as you go. Use only the supplied practice data.

## Install Fastgentic

With [Cargo Binstall](https://github.com/cargo-bins/cargo-binstall#installation) installed, use the tagged manifest for the **0.5.2 preview**. Binstall checks the signature before installing the native binary.

```sh
preview=$(mktemp -d)
curl -fsSL https://raw.githubusercontent.com/profitgrowinginnovator/fastgentic/v0.5.2/scripts/binstall/preview.toml -o "$preview/Cargo.toml" &&
  cargo binstall --only-signed --strategies crate-meta-data --bin fastgentic --manifest-path "$preview/Cargo.toml" fastgentic &&
  fastgentic --version
```

Check that the output says `fastgentic 0.5.2`. For the stable crates.io channel use `cargo binstall fastgentic`. That version can lag behind the preview.

The CLI supports macOS, Windows and GNU/Linux on x86-64 and ARM64. The prepared webchat demos target Apple Silicon macOS.

## Try a demo

These commands require Fastgentic 0.5.2 and the matching signed demo packages. Check the [release page](https://github.com/profitgrowinginnovator/fastgentic/releases/tag/v0.5.2) for availability.

Pick a demo and run its two commands in a private terminal. `prepare` downloads and verifies the package. `run` starts a private case and opens a signed-in browser tab for each participant. Keep the terminal open. Each tab has its own permissions, even in the same browser.

### Invoice and onboarding

Start here for a quick tour without a model download. Open Northbank Print and choose **Release to payment queue**. Then record Noor Hamid’s consent and follow the next identity check.

```sh
fastgentic demo prepare github:profitgrowinginnovator/fastgentic@v0.5.2:examples/review-desk/demo.json
fastgentic demo run review-desk
```

### House buying

Negotiate the offer on **18 Willow Avenue** in the buyer and seller tabs. Open **My matters** as either conveyancer or the estate agent. Follow **Your actions** under the summary to review evidence, countersign and hand over the keys. [Walk through the sale](webchat.md#one-property-five-people).

```sh
fastgentic demo prepare github:profitgrowinginnovator/fastgentic@v0.5.2:examples/house-buying/demo.json
fastgentic demo run house-buying
```

### House buying with AI-assisted review

Try the same five roles with two local analysts. Install [Ollama](https://github.com/ollama/ollama/releases/tag/v0.40.21) first. Open the mortgage summary as the buyer’s conveyancer or the fixtures list as the seller’s conveyancer. Check the finding against the document before recording your decision.

```sh
fastgentic demo prepare github:profitgrowinginnovator/fastgentic@v0.5.2:examples/house-buying-assisted/demo.json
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

If preparation reports an unavailable snapshot, check that the release and its signed demo packages are published. If the CLI is older than 0.5.2, check the version available through Cargo Binstall before retrying.
