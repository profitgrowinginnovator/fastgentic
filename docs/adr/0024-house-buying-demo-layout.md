# ADR 0024: one House Buying demo and source tree

Status: accepted for the user-requested demo rename; fresh package/public qualification remains required.

The full showcase and the older conveyancing examples share funding, legal review, coordinator, portal and firm components. Consolidate their source files into `examples/house-buying` and expose one prepared demo identity, `house-buying`. Remove the duplicate legacy entry README; retain its component contracts alongside the full website and keep executable regression runners.

Update imports, build inputs, manifests, catalog, qualification drivers and current documentation. Retain signed application/capability identifiers, participant grants, private session marker formats and kernel/component source pins. The generic CLI acquires no demo-specific branch. The directory and public demo identity change does not migrate or delete installed versions, private cases, credentials or durable records. Original private installations retain their old immutable pins; newly prepared House Buying cases have their own identity.

Historical qualification records retain the names and paths actually tested. They do not establish fresh qualification of the renamed package. The current hosted build, browser/model journey and signed GitHub prepare/run gates must pass before archiving the addendum and publishing the native preview.
