use super::*;
use crate::SdkTarget;
use sha2::{Digest, Sha512};
use std::io::Read;
const TEMPLATE: &str = "react-native-community-template-0.88.2.tgz";
fn native_template(packages: &Path, dest: &Path) -> Result<Value> {
    let mut bytes = Vec::new();
    fs::File::open(packages.join(TEMPLATE))?
        .take(64 * 1024 * 1024 + 1)
        .read_to_end(&mut bytes)?;
    if hex::encode(Sha512::digest(&bytes))
        != "c888a200f272a773ab399762d641fd18c8070a7f1f278b9c15b01a8d7c2206cf590cd3ffe0d0b8cda51d25149edaacbbad9c9f584812379e15be2e16ce46a3ae"
    {
        return Err("React Native upstream template digest mismatch".into());
    }
    for entry in tar::Archive::new(flate2::read::GzDecoder::new(bytes.as_slice())).entries()? {
        let mut entry = entry?;
        if !entry.header().entry_type().is_file() {
            continue;
        }
        let name = entry.path()?;
        let target = if name == Path::new("package/LICENSE") {
            dest.join("TEMPLATE-LICENSE")
        } else {
            let Ok(rel) = name.strip_prefix("package/template") else {
                continue;
            };
            if rel
                .file_name()
                .is_some_and(|n| n == "App.tsx" || n == "debug.keystore")
                || rel.iter().any(|p| p == "__tests__")
            {
                continue;
            }
            let mut path = dest.to_owned();
            for part in rel.components() {
                let std::path::Component::Normal(part) = part else {
                    return Err("invalid template path".into());
                };
                let s = part.to_str().ok_or("invalid template name")?;
                if let Some(dot) = s.strip_prefix('_') {
                    if dot.is_empty() || dot.starts_with('.') {
                        return Err("invalid template name".into());
                    }
                    path.push(format!(".{dot}"));
                } else {
                    path.push(s);
                }
            }
            path
        };
        fs::create_dir_all(target.parent().ok_or("invalid template path")?)?;
        let mut file = fs::File::create_new(&target)?;
        std::io::copy(&mut entry, &mut file)?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            fs::set_permissions(
                &target,
                fs::Permissions::from_mode(if target.ends_with("gradlew") {
                    0o755
                } else {
                    0o644
                }),
            )?;
        }
    }
    let android = dest.join("android/app/src/main");
    let manifest = android.join("AndroidManifest.xml");
    let xml = fs::read_to_string(&manifest)?
        .replace(
            r#"<uses-permission android:name="android.permission.INTERNET" />"#,
            r#"<uses-permission android:name="android.permission.INTERNET" />
    <uses-permission android:name="android.permission.CAMERA" />
    <uses-feature android:name="android.hardware.camera" android:required="false" />"#,
        )
        .replace(
            r#"android:usesCleartextTraffic="${usesCleartextTraffic}""#,
            r#"android:networkSecurityConfig="@xml/network_security_config""#,
        );
    fs::write(manifest, xml)?;
    fs::create_dir_all(android.join("res/xml"))?;
    fs::write(
        android.join("res/xml/network_security_config.xml"),
        include_str!("android-network.xml"),
    )?;
    let plist = dest.join("ios/HelloWorld/Info.plist");
    let xml = fs::read_to_string(&plist)?;
    let end = xml
        .rfind("</dict>")
        .ok_or("invalid iOS template property list")?;
    fs::write(
        &plist,
        format!(
            "{}{}{}",
            &xml[..end],
            r#"<key>NSCameraUsageDescription</key>
    <string>Take a photo of a document you choose for this workspace.</string>
    <key>NSPhotoLibraryUsageDescription</key>
    <string>Choose a document photo to preview in this workspace.</string>
"#,
            &xml[end..]
        ),
    )?;
    fs::OpenOptions::new()
        .append(true)
        .open(dest.join("android/build.gradle"))?
        .write_all(
            br#"
allprojects {
    repositories {
        exclusiveContent {
            forRepository { google() }
            filter { includeGroup("androidx.exifinterface") }
        }
    }
}
"#,
        )?;
    let gradle = dest.join("android/app/build.gradle");
    let text = fs::read_to_string(&gradle)?;
    let begin = text
        .find("    signingConfigs {")
        .ok_or("unexpected Gradle template")?;
    let end = text[begin..]
        .find("    buildTypes {")
        .ok_or("unexpected Gradle template")?
        + begin;
    fs::write(
        gradle,
        format!("{}{}", &text[..begin], &text[end..])
            .replace("            signingConfig signingConfigs.debug\n", ""),
    )?;
    read(dest.join("package.json"))
}
pub(crate) fn init(lib: &Path, dir: &Path, target: &SdkTarget, packages: &Path) -> Result<Value> {
    let dest = std::path::absolute(dir)?;
    if dest.symlink_metadata().is_ok() {
        return Err("destination already exists; choose a new starter directory".into());
    }
    let native = matches!(target, SdkTarget::ReactNative);
    let parts = if native {
        &["client", "react", "react-native"][..]
    } else {
        &["client", "react"][..]
    };
    let stage = tempfile::tempdir_in(dest.parent().ok_or("missing destination parent")?)?;
    let root = stage.path();
    fs::create_dir(root.join("vendor"))?;
    let mut manifest = if native {
        let mut m = native_template(packages, root)?;
        fs::copy(lib.join("sdk/NativeApp.jsx"), root.join("NativeApp.jsx"))?;
        fs::copy(lib.join("sdk/StarterApp.jsx"), root.join("App.jsx"))?;
        for (name, version) in [
            ("react-native-nitro-fetch", "1.11.0"),
            ("react-native-nitro-modules", "0.37.2"),
            ("react-native-image-picker", "8.3.0"),
            ("react-native-keychain", "11.0.0"),
        ] {
            m["dependencies"][name] = json!(version);
        }
        fs::copy(
            lib.join("sdk/babel.config.js"),
            root.join("babel.config.js"),
        )?;
        m["devDependencies"]["@babel/plugin-transform-export-namespace-from"] = json!("7.29.17");
        m["devDependencies"]
            .as_object_mut()
            .ok_or("invalid template dependencies")?
            .retain(|k, _| {
                k.starts_with("@babel/")
                    || k.starts_with("@react-native-community/cli")
                    || matches!(
                        k.as_str(),
                        "@react-native/babel-preset" | "@react-native/metro-config"
                    )
            });
        if let Some(s) = m["scripts"].as_object_mut() {
            s.remove("lint");
            s.remove("test");
        }
        for f in [
            "jest.config.js",
            ".eslintrc.js",
            ".prettierrc.js",
            "tsconfig.json",
        ] {
            let p = root.join(f);
            if p.try_exists()? {
                fs::remove_file(p)?;
            }
        }
        m
    } else {
        for name in ["index.html", "app.jsx"] {
            fs::copy(lib.join("sdk").join(name), root.join(name))?;
        }
        json!({"name":"fastgentic-embedded-web","private":true,"scripts":{"build":"esbuild app.jsx --bundle --jsx=automatic --minify --outfile=app.js"},"dependencies":{"react-dom":"19.3.1"},"devDependencies":{"esbuild":"0.28.2"}})
    };
    manifest["dependencies"]["react"] = json!("19.3.1");
    for part in parts {
        let name = format!("fastgentic-{part}-0.1.0.tgz");
        fs::copy(packages.join(&name),root.join("vendor").join(&name)).map_err(|e|format!("{name}: {e}; extract the matching SDK archive and pass --packages fastgentic-sdk/packages"))?;
        manifest["dependencies"][format!("@fastgentic/{part}")] =
            json!(format!("file:vendor/{name}"));
    }
    write(root.join("package.json"), &manifest)?;
    publish_directory(root, &dest)?;
    Ok(json!({"directory":dest,"target":target,"install":"npm install"}))
}
