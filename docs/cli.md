# Fastgentic command reference

Commands return 0 on success, 1 on operational failure and 2 for invalid CLI syntax. Diagnostics go to stderr. Use JSON output for automation. The local environment is the default. For cloud project, region and service, command-line flags override FASTGENTIC_PROJECT, FASTGENTIC_REGION and FASTGENTIC_SERVICE, then the gcp object in fastgentic.json. Each cloud operation requires an explicit destination. Signing and trust are project settings. See the [local walkthrough](getting-started.md) and [operator configuration](deploy/gcp-cloud-run.md).

The following help is generated from the release executable.

The configuration/secrets development bundle additionally provides native
`config add|update|remove|get|list` and `secret add|update|remove|list` commands.
See [scoped local configuration and secrets](configuration-and-secrets.md) for
the commands, source-build availability, scope/precedence, hidden input and
migration guide. They are not part of the published 0.3.0 help below.

```text
Build, sign and operate Fastgentic applications

Usage: fastgentic [OPTIONS] <COMMAND>

Commands:
  init             Create a project. Example: fastgentic init hello
  validate         Validate with the compiler. Example: fastgentic validate application.json
  build            Compose and sign. Example: fastgentic build application.json -o application.wasm
  package-profile  Sign a composed infrastructure component and its deployment bindings
  inspect          Verify a signed component. Example: fastgentic inspect application.wasm
  export           Read canonical bytes from signed WASM. Example: fastgentic export application.wasm -o exported.json
  run              Start local service. Example: fastgentic run application.wasm --profile local
  invoke           Invoke through local service. Example: fastgentic invoke hello.echo --input input.json
  resume           Resume a durable invocation. Example: fastgentic resume EXECUTION
  test             Run declared tests. Example: fastgentic test application.json
  sdk              Generate an embedded client project
  package          Package signed releases. Example: fastgentic package application.wasm --target oci
  bundle           Sign an existing flat release directory as an offline OCI layout
  cloud-preflight  Check project-wide side effects before enabling Google Cloud APIs
  site             Operate a local release site and its durable state
  install          Verify and install a signed offline OCI release into a local release directory
  deploy           Plan a Cloud Run revision. Example: fastgentic deploy application.wasm --target gcp --dry-run
  status           Read Cloud Run readiness. Example: fastgentic status --target gcp --service my-service
  logs             Read redacted Cloud Run logs. Example: fastgentic logs --target gcp --service my-service
  rollback         Plan revision traffic restoration. Example: fastgentic rollback --revision my-service-00001 --dry-run
  doctor           Check the installed release. Example: fastgentic doctor
  reset            Remove local execution state after stopping the service. Example: fastgentic reset --yes
  completions      Generate shell completions. Example: fastgentic completions bash
  help             Print this message or the help of the given subcommand(s)

Options:
      --json
      --verbose
      --quiet
      --environment <ENVIRONMENT>  [env: FASTGENTIC_ENV=]
  -h, --help                       Print help
  -V, --version                    Print version

Start locally: fastgentic init hello
```

## init

```text
Create a project. Example: fastgentic init hello

Usage: fastgentic init [OPTIONS] <DIRECTORY>

Arguments:
  <DIRECTORY>

Options:
      --example <EXAMPLE>          Initialize a bundled example project
      --json
      --verbose
      --quiet
      --environment <ENVIRONMENT>  [env: FASTGENTIC_ENV=]
  -h, --help                       Print help
```

## validate

```text
Validate with the compiler. Example: fastgentic validate application.json

Usage: fastgentic validate [OPTIONS] <SOURCE>

Arguments:
  <SOURCE>

Options:
      --json
      --verbose
      --quiet
      --environment <ENVIRONMENT>  [env: FASTGENTIC_ENV=]
  -h, --help                       Print help
```

## build

```text
Compose and sign. Example: fastgentic build application.json -o application.wasm

Usage: fastgentic build [OPTIONS] --output <OUTPUT> <SOURCE>

Arguments:
  <SOURCE>

Options:
      --json
  -o, --output <OUTPUT>
      --verbose
      --quiet
      --environment <ENVIRONMENT>  [env: FASTGENTIC_ENV=]
  -h, --help                       Print help
```

## package-profile

```text
Sign a composed infrastructure component and its deployment bindings

Usage: fastgentic package-profile [OPTIONS] --component <COMPONENT> --lock <LOCK> --bindings <BINDINGS> --signing-key <SIGNING_KEY> --key-id <KEY_ID> --tenant <TENANT> --expiry-ms <EXPIRY_MS> --output <OUTPUT>

Options:
      --component <COMPONENT>
      --json
      --lock <LOCK>
      --verbose
      --bindings <BINDINGS>
      --quiet
      --environment <ENVIRONMENT>  [env: FASTGENTIC_ENV=]
      --signing-key <SIGNING_KEY>
      --key-id <KEY_ID>
      --tenant <TENANT>
      --expiry-ms <EXPIRY_MS>
      --output <OUTPUT>
  -h, --help                       Print help
```

## inspect

```text
Verify a signed component. Example: fastgentic inspect application.wasm

Usage: fastgentic inspect [OPTIONS] <ARTIFACT>

Arguments:
  <ARTIFACT>

Options:
      --json
      --release <RELEASE>
      --trust <TRUST>
      --verbose
      --quiet
      --environment <ENVIRONMENT>  [env: FASTGENTIC_ENV=]
  -h, --help                       Print help
```

## export

```text
Read canonical bytes from signed WASM. Example: fastgentic export application.wasm -o exported.json

Usage: fastgentic export [OPTIONS] --output <OUTPUT> <ARTIFACT>

Arguments:
  <ARTIFACT>

Options:
      --json
  -o, --output <OUTPUT>
      --release <RELEASE>
      --verbose
      --quiet
      --trust <TRUST>
      --environment <ENVIRONMENT>  [env: FASTGENTIC_ENV=]
  -h, --help                       Print help
```

## run

```text
Start local service. Example: fastgentic run application.wasm --profile local

Usage: fastgentic run [OPTIONS] <ARTIFACT>

Arguments:
  <ARTIFACT>

Options:
      --json
      --profile <PROFILE>          [default: local]
      --deployment <DEPLOYMENT>
      --verbose
      --identity <IDENTITY>
      --quiet
      --environment <ENVIRONMENT>  [env: FASTGENTIC_ENV=]
  -h, --help                       Print help
```

## invoke

```text
Invoke through local service. Example: fastgentic invoke hello.echo --input input.json

Usage: fastgentic invoke [OPTIONS] --input <INPUT> <CAPABILITY>

Arguments:
  <CAPABILITY>

Options:
      --input <INPUT>
      --json
      --verbose
      --quiet
      --environment <ENVIRONMENT>  [env: FASTGENTIC_ENV=]
  -h, --help                       Print help
```

## resume

```text
Resume a durable invocation. Example: fastgentic resume EXECUTION

Usage: fastgentic resume [OPTIONS] <EXECUTION>

Arguments:
  <EXECUTION>

Options:
      --json
      --verbose
      --quiet
      --environment <ENVIRONMENT>  [env: FASTGENTIC_ENV=]
  -h, --help                       Print help
```

## test

```text
Run declared tests. Example: fastgentic test application.json

Usage: fastgentic test [OPTIONS] <SOURCE>

Arguments:
  <SOURCE>

Options:
      --deployment <DEPLOYMENT>    Test a signed WASM against an explicitly selected fixture deployment
      --json
      --identity <IDENTITY>
      --verbose
      --cases <CASES>
      --quiet
      --environment <ENVIRONMENT>  [env: FASTGENTIC_ENV=]
  -h, --help                       Print help
```

## sdk

```text
Generate an embedded client project

Usage: fastgentic sdk [OPTIONS] <COMMAND>

Commands:
  serve  Serve the offline SDK profile on authenticated loopback HTTP
  init   Copy a React or React Native starter and the local SDK release tarballs
  help   Print this message or the help of the given subcommand(s)

Options:
      --json
      --verbose
      --quiet
      --environment <ENVIRONMENT>  [env: FASTGENTIC_ENV=]
  -h, --help                       Print help
```

## package

```text
Package signed releases. Example: fastgentic package application.wasm --target oci

Usage: fastgentic package [OPTIONS] <ARTIFACT>

Arguments:
  <ARTIFACT>

Options:
      --json
      --target <TARGET>            [default: oci]
  -o, --output <OUTPUT>            [default: release.oci]
      --verbose
      --quiet
      --environment <ENVIRONMENT>  [env: FASTGENTIC_ENV=]
  -h, --help                       Print help
```

## bundle

```text
Sign an existing flat release directory as an offline OCI layout

Usage: fastgentic bundle [OPTIONS] --output <OUTPUT> --signing-key <SIGNING_KEY> <DIRECTORY>

Arguments:
  <DIRECTORY>

Options:
      --json
  -o, --output <OUTPUT>
      --signing-key <SIGNING_KEY>
      --verbose
      --quiet
      --environment <ENVIRONMENT>  [env: FASTGENTIC_ENV=]
  -h, --help                       Print help
```

## cloud-preflight

```text
Check project-wide side effects before enabling Google Cloud APIs

Usage: fastgentic cloud-preflight [OPTIONS] --project <PROJECT>

Options:
      --json
      --project <PROJECT>
      --verbose
      --quiet
      --environment <ENVIRONMENT>  [env: FASTGENTIC_ENV=]
  -h, --help                       Print help
```

## site

```text
Operate a local release site and its durable state

Usage: fastgentic site [OPTIONS] <DIRECTORY> <COMMAND>

Commands:
  status
  activate
  run
  wake
  backup
  restore
  help      Print this message or the help of the given subcommand(s)

Arguments:
  <DIRECTORY>

Options:
      --json
      --verbose
      --quiet
      --environment <ENVIRONMENT>  [env: FASTGENTIC_ENV=]
  -h, --help                       Print help
```

## install

```text
Verify and install a signed offline OCI release into a local release directory

Usage: fastgentic install [OPTIONS] --trust <TRUST> <LAYOUT> <RELEASES>

Arguments:
  <LAYOUT>
  <RELEASES>

Options:
      --json
      --trust <TRUST>
      --verbose
      --quiet
      --environment <ENVIRONMENT>  [env: FASTGENTIC_ENV=]
  -h, --help                       Print help
```

## deploy

```text
Plan a Cloud Run revision. Example: fastgentic deploy application.wasm --target gcp --dry-run

Usage: fastgentic deploy [OPTIONS] <ARTIFACT>

Arguments:
  <ARTIFACT>

Options:
      --json
      --target <TARGET>            [default: gcp]
      --project <PROJECT>          [env: FASTGENTIC_PROJECT=]
      --verbose
      --quiet
      --region <REGION>            [env: FASTGENTIC_REGION=]
      --environment <ENVIRONMENT>  [env: FASTGENTIC_ENV=]
      --service <SERVICE>          [env: FASTGENTIC_SERVICE=]
      --dry-run
      --yes
  -h, --help                       Print help
```

## status

```text
Read Cloud Run readiness. Example: fastgentic status --target gcp --service my-service

Usage: fastgentic status [OPTIONS]

Options:
      --json
      --target <TARGET>            [default: gcp]
      --project <PROJECT>          [env: FASTGENTIC_PROJECT=]
      --verbose
      --quiet
      --region <REGION>            [env: FASTGENTIC_REGION=]
      --environment <ENVIRONMENT>  [env: FASTGENTIC_ENV=]
      --service <SERVICE>          [env: FASTGENTIC_SERVICE=]
  -h, --help                       Print help
```

## logs

```text
Read redacted Cloud Run logs. Example: fastgentic logs --target gcp --service my-service

Usage: fastgentic logs [OPTIONS]

Options:
      --json
      --target <TARGET>            [default: gcp]
      --project <PROJECT>          [env: FASTGENTIC_PROJECT=]
      --verbose
      --quiet
      --region <REGION>            [env: FASTGENTIC_REGION=]
      --environment <ENVIRONMENT>  [env: FASTGENTIC_ENV=]
      --service <SERVICE>          [env: FASTGENTIC_SERVICE=]
  -h, --help                       Print help
```

## rollback

```text
Plan revision traffic restoration. Example: fastgentic rollback --revision my-service-00001 --dry-run

Usage: fastgentic rollback [OPTIONS] --revision <REVISION>

Options:
      --json
      --target <TARGET>            [default: gcp]
      --project <PROJECT>          [env: FASTGENTIC_PROJECT=]
      --verbose
      --quiet
      --region <REGION>            [env: FASTGENTIC_REGION=]
      --environment <ENVIRONMENT>  [env: FASTGENTIC_ENV=]
      --service <SERVICE>          [env: FASTGENTIC_SERVICE=]
      --revision <REVISION>
      --dry-run
      --yes
  -h, --help                       Print help
```

## doctor

```text
Check the installed release. Example: fastgentic doctor

Usage: fastgentic doctor [OPTIONS]

Options:
      --json
      --verbose
      --quiet
      --environment <ENVIRONMENT>  [env: FASTGENTIC_ENV=]
  -h, --help                       Print help
```

## reset

```text
Remove local execution state after stopping the service. Example: fastgentic reset --yes

Usage: fastgentic reset [OPTIONS]

Options:
      --json
      --yes
      --verbose
      --quiet
      --environment <ENVIRONMENT>  [env: FASTGENTIC_ENV=]
  -h, --help                       Print help
```

## completions

```text
Generate shell completions. Example: fastgentic completions bash

Usage: fastgentic completions [OPTIONS] <SHELL>

Arguments:
  <SHELL>  [possible values: bash, elvish, fish, powershell, zsh]

Options:
      --json
      --verbose
      --quiet
      --environment <ENVIRONMENT>  [env: FASTGENTIC_ENV=]
  -h, --help                       Print help
```

## sdk init

```text
Copy a React or React Native starter and the local SDK release tarballs

Usage: fastgentic sdk init [OPTIONS] --target <TARGET> --packages <PACKAGES> <DIRECTORY>

Arguments:
  <DIRECTORY>

Options:
      --json
      --target <TARGET>            [possible values: react, react-native]
      --packages <PACKAGES>
      --verbose
      --quiet
      --environment <ENVIRONMENT>  [env: FASTGENTIC_ENV=]
  -h, --help                       Print help
```

## sdk serve

```text
Serve the offline SDK profile on authenticated loopback HTTP

Usage: fastgentic sdk serve [OPTIONS] --token-file <TOKEN_FILE> <DIRECTORY>

Arguments:
  <DIRECTORY>

Options:
      --json

      --port <PORT>
          [default: 49414]
      --token-file <TOKEN_FILE>

      --verbose

      --quiet

      --web-assets <WEB_ASSETS>

      --environment <ENVIRONMENT>
          [env: FASTGENTIC_ENV=]
      --principal-digests <PRINCIPAL_DIGESTS>
          Operator-owned JSON object mapping additional workspace identities to bearer SHA-256 digests
      --state-dir <STATE_DIR>

  -h, --help
          Print help
```
