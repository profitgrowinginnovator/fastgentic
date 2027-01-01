//! Deployment selection never grants publication authority. Only catalogue IDs
//! can leave this command. Ambiguous comparisons stop dispatch before any writes.
use super::{Set, Value};

pub(super) fn affected(diff: &str) -> Result<Set, &'static str> {
    let catalog: Value = serde_json::from_str(include_str!("../../scripts/demos/catalog.json"))
        .map_err(|_| "invalid catalogue")?;
    let entries = catalog["demos"].as_array().ok_or("missing demos")?;
    let mut all = Set::new();
    let mut inputs = vec![];
    for row in entries {
        let id = row["id"].as_str().ok_or("missing demo ID")?;
        if id.is_empty()
            || id.len() > 64
            || !id.as_bytes()[0].is_ascii_lowercase()
            || !id
                .bytes()
                .all(|v| v.is_ascii_lowercase() || v.is_ascii_digit() || v == b'-')
            || !all.insert(id.into())
        {
            return Err("invalid or duplicate demo ID");
        }
        let prefixes = row["delivery_inputs"]
            .as_array()
            .ok_or("missing delivery inputs")?;
        if prefixes.is_empty() {
            return Err("empty delivery inputs");
        }
        for item in prefixes {
            let prefix = item
                .as_str()
                .filter(|v| !v.is_empty())
                .ok_or("invalid input prefix")?;
            inputs.push((id, prefix));
        }
    }
    if !diff.ends_with('\0') || all.is_empty() {
        return Err("empty or truncated diff");
    }
    let mut selected = Set::new();
    for path in diff.split_terminator('\0') {
        if path.is_empty()
            || path.chars().any(char::is_control)
            || path.contains('\\')
            || path.split('/').any(|s| matches!(s, "" | ".." | "."))
        {
            return Err("invalid path");
        }
        if path.ends_with(".md")
            || path == "scripts/demos/check-workspace.mjs"
            || path.starts_with("examples/embedded-react-native/")
            || path.starts_with("examples/house-buying/legacy/")
            || [
                "examples/invoice/",
                "examples/network/",
                "examples/travel/",
                "examples/explorer/",
                "examples/onboarding/",
                "scripts/demos/invoice",
                "scripts/demos/network",
                "scripts/demos/explorer",
            ]
            .iter()
            .any(|prefix| {
                path.starts_with(prefix)
                    && path != "examples/travel/runtime.mjs"
                    && !inputs
                        .iter()
                        .any(|(_, declared)| path.starts_with(declared))
            })
            || path.starts_with("scripts/demos/travel")
            || path.starts_with("scripts/demos/conveyancing")
            || path.starts_with("scripts/demos/showcase-")
        {
            continue;
        }
        // Release versions carry no example payload. Delivery follows actual demo inputs.
        if matches!(path, "examples/travel/runtime.mjs" | "examples/build.mjs") {
            selected = all.clone();
        }
        let mut matched = false;
        for &(name, prefix) in &inputs {
            if path.starts_with(prefix) {
                selected.insert(name.into());
                matched = true;
            }
        }
        if !matched
            && [
                "examples/",
                "scripts/demos/",
                "sdk/embed/",
                "sdk/packages/react/",
                "sdk/packages/client/",
                "docs/prototypes/pc15/",
                "docs/prototypes/pc17/firm-review/",
            ]
            .iter()
            .any(|prefix| path.starts_with(prefix))
            || matches!(
                path,
                "sdk/package.json" | "sdk/package-lock.json" | "sdk/tsconfig.base.json"
            )
        {
            selected = all.clone();
        }
    }
    Ok(selected)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn multiple_independent_and_shared_inputs() {
        let list = |s: &str| affected(s).unwrap().into_iter().collect::<Vec<_>>();
        assert_eq!(
            list("examples/review-desk/demo.json\0examples/house-buying-assisted/adapter.json\0"),
            ["house-buying-assisted", "review-desk"]
        );
        assert_eq!(
            list("docs/prototypes/pc15/onboarding.json\0"),
            ["review-desk"]
        );
        for input in [
            "examples/house-buying/coordinator/record-plan.json\0",
            "sdk/tests/fixtures/house-review/proposal.json\0",
            "sdk/tests/fixtures/house-review/enrolment.json\0",
        ] {
            assert_eq!(list(input), ["house-buying", "house-buying-assisted"]);
        }
        assert_eq!(
            list("examples/house-buying/signing/application.json\0"),
            ["house-buying", "house-buying-assisted"]
        );
        assert!(list("README.md\0sdk/packages/react-native/src/view.tsx\0").is_empty());
        assert!(list("examples/embedded-react-native/App.tsx\0").is_empty());
        assert_eq!(
            list("examples/invoice/extensions/worker.json\0"),
            ["review-desk"]
        );
        assert!(list("examples/network/profile.json\0examples/explorer/demo.json\0examples/travel/approval/statements/save_booking.sql\0").is_empty());
        assert_eq!(list("examples/travel/demo.json\0"), ["travel"]);
        assert_eq!(list("examples/network/decisions.json\0"), ["network"]);
        assert_eq!(
            list("examples/network/workspace.json\0examples/travel/bindings.json\0"),
            ["network", "travel"]
        );
        assert!(list("examples/network/read_node.sql\0examples/travel/centre/app.js\0scripts/demos/travel.mjs\0").is_empty());
        assert!(list("examples/house-buying/legacy/demo.json\0scripts/demos/conveyancing-full-check.mjs\0").is_empty());
        assert!(!list("Cargo.toml\0").contains(&"house-buying-legacy".to_owned()));
        assert_eq!(list("scripts/demos/catalog.json\0").len(), 6);
        assert!(list("scripts/demos/check-workspace.mjs\0").is_empty());
        assert_eq!(
            list("Cargo.toml\0examples/review-desk/demo.json\0"),
            ["review-desk"]
        );
        assert!(
            list(".github/release-retry\0docs/cli.md\0scripts/inventory/example_selection.rs\0")
                .is_empty()
        );
        assert_eq!(
            list(".github/release-retry\0examples/review-desk/demo.json\0"),
            ["review-desk"]
        );
        assert!(list(".github/release-retry\0Cargo.toml\0").is_empty());
        assert_eq!(list("examples/travel/runtime.mjs\0").len(), 6);
        assert_eq!(
            list("sdk/tests/house-session-fixture.cjs\0"),
            ["house-buying", "house-buying-assisted"]
        );
        assert_eq!(list("examples/shared-inbox/demo.json\0"), ["shared-inbox"]);
        assert_eq!(list("examples/onboarding/review.json\0"), ["shared-inbox"]);
        assert_eq!(
            list("docs/prototypes/pc15/review.json\0"),
            ["review-desk", "shared-inbox"]
        );
        assert!(affected("bad").is_err());
        assert!(affected("../not-a-path\0").is_err());
    }
}
