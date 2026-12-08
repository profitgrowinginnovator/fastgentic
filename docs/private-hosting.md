# GitHub hosting

The proposed initial commit is a complete buildable snapshot of the root workspace, components, WIT, deployment and CLI tooling, npm SDK, examples, architecture pack, milestone records and their supporting evidence. Keep the qualified release archives and the protected runner's binary inputs in a separate private artifact store. Neither the CLI's temporary signing keys nor the workstation SDKs belong in Git.

Run `python3 scripts/audit-source.py` from the checkout with Gitleaks installed. It copies only tracked files and non-ignored candidates into a temporary directory and scans them offline with archive inspection and redaction. Review intentional binary evidence separately. The two PR-09 DOCX files contain synthetic contract text; their ZIP manifests contain no macros or external relationships. The retained PEM is a public test verification key. Logs contain workstation paths and synthetic fixture identifiers. A clean scanner result cannot establish the provenance of arbitrary customer documents.

The macOS CLI notice inventory covers 273 third-party Cargo packages, all with licence metadata, plus the bundled WAC and wasm-tools notices. The SDK npm lockfile contains 328 entries. Its four entries without licence declarations are the workspace root and three internal workspace links. The Fastgentic packages ship the MIT licence. The third-party declarations include MIT, ISC, Apache-2.0, BSD, Unicode and CC-BY obligations across the inventories. Keep the applicable copyright and attribution text when assembling release products. The SDK companion packager currently does not collect a standalone complete third-party notice bundle for its bundled JavaScript and runtime. Review third-party redistribution obligations before publishing binary releases.

The owner selected the public repository https://github.com/profitgrowinginnovator/fastgentic. Use a feature branch based on its existing main commit. GitHub uses SHA-256 objects for this repository. Use a fresh clone when the source checkout uses SHA-1 and transfer audited source files without copying Git metadata.

Use the profitgrowinginnovator account to apply the main ruleset. In Settings → Rules → Rulesets, import `.github/main-ruleset.json`, check that enforcement is Active and save. Alternatively use the following commands once when installing, then verify effective rules. Update the existing ruleset when changing policy.

```sh
gh api user --jq .login
gh api --method POST repos/profitgrowinginnovator/fastgentic/rulesets --input .github/main-ruleset.json
gh api repos/profitgrowinginnovator/fastgentic/rules/branches/main --jq '.[].type'
```

The rules require a reviewed PR, resolved discussions and three successful GitHub Actions checks against an up-to-date base. The bypass list is empty. A second authorized reviewer is needed for owner-authored PRs. Use GitHub-hosted runners for all PR code. Keep the qualified macOS ARM64 runner in a group restricted to the public-cli workflow on the protected main ref. Only enable that runner after verifying the host-side restriction. Its private release assets must stay outside public artifacts.
