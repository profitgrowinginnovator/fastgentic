# Security policy

## Reporting a vulnerability

Please report suspected security vulnerabilities privately. Do not open a public GitHub issue, discussion or pull request containing vulnerability details.

Use GitHub's private vulnerability reporting for this repository: open the [security advisories page](https://github.com/profitgrowinginnovator/fastgentic/security/advisories) and select **Report a vulnerability**. If the button is unavailable, please contact a repository maintainer privately through an established channel and ask for a secure way to provide the details. Do not post sensitive information publicly while waiting for a reporting channel.

A useful report includes:

- The affected Fastgentic version, commit or release, and platform.
- The affected component and relevant configuration, with secrets removed.
- The prerequisites, steps to reproduce and a minimal proof of concept.
- The potential impact, including any trust boundary crossed.
- Any known mitigations and whether the issue is already public.

Please do not include production credentials, personal data or customer data. Use synthetic data and test only systems you own or are explicitly authorised to test.

## What to report

Reports are welcome for vulnerabilities affecting Fastgentic and its distribution, including the host, compiler, CLI, WebAssembly components, SDKs, deployment tooling and official release artifacts. Examples include:

- Escaping the WebAssembly sandbox or bypassing capability permissions, resource limits or tenant isolation.
- Bypassing signature verification, tampering with trusted artifacts or compromising the release supply chain.
- Authentication or authorisation bypass, secret disclosure, unsafe deserialisation or injection.
- Improper access to execution state, business records, knowledge, human tasks or audit data.
- Vulnerabilities in supported integrations or dependencies that expose Fastgentic users.

For third-party vulnerabilities, please also consider reporting directly to the upstream maintainer. Avoid testing third-party systems without authorisation.

## Supported versions

Security fixes are prioritised for the latest available release and the current development branch. Older versions may not receive fixes; update to the latest release when practical. No specific backport or support period is guaranteed.

## Disclosure and response

Maintainers will review reports, assess their impact and work with the reporter on an appropriate fix or mitigation. Response and remediation times depend on severity, complexity and maintainer availability. Please allow time for investigation and coordinated disclosure before publishing details. Maintainers may publish an advisory when a fix or mitigation is available, and will credit reporters who wish to be acknowledged.

There is currently no stated bug bounty or guaranteed reward.
