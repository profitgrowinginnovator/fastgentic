//! Exercise image inventory, operator selection and resident host startup together.
use super::*;
use fastgentic_policy::Profile;

fn image(profile: Value) -> (tempfile::TempDir, Profile) {
    let root = tempfile::tempdir().unwrap();
    let mut inventory = json!({"files":{},"secret_paths":[],"routes":{}});
    for (name, value) in [
        (
            "deployment.json",
            json!({"authorization_required":true,"routes":{},"identities":{},"trust_roots":{}}),
        ),
        (HEALTH_REQUEST_PATH, json!({"op":"health"})),
        ("authorization.json", profile.clone()),
    ] {
        let data = serde_json::to_vec(&value).unwrap();
        inventory["files"][name] = json!(hex::encode(Sha256::digest(&data)));
        fs::write(root.path().join(name), data).unwrap();
    }
    fs::write(root.path().join("ingress.json"), inventory.to_string()).unwrap();
    (root, serde_json::from_value(profile).unwrap())
}

#[tokio::test]
async fn only_the_operator_selected_image_can_restart() {
    // Two synthetic profiles from a disposable signing key. Revision 2 revokes access.
    let [allow, deny]: [Value; 2] =
        serde_json::from_str(include_str!("../tests/fixtures/policy-rollout.json")).unwrap();
    let (old, first) = image(allow);
    let (new, second) = image(deny);
    let floor = tempfile::tempdir().unwrap();
    let start = |image: &tempfile::TempDir| {
        Service::prepare_with_floor(image.path().into(), Some(floor.path()))
    };
    assert!(start(&old).await.is_err());
    assert_eq!(first.install_floor(floor.path(), 0).unwrap(), 1);
    drop(start(&old).await.unwrap());
    assert!(start(&new).await.is_err());
    assert_eq!(second.install_floor(floor.path(), 1).unwrap(), 2);
    assert!(start(&old).await.is_err());
    drop(start(&new).await.unwrap());
    drop(start(&new).await.unwrap());
}
