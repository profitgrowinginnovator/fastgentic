"""Materialize a local SDK starter. No network requests or npm lifecycle scripts."""
import base64
import hashlib
import json
import plistlib
from pathlib import Path
import shutil
import tarfile
import tempfile

TEMPLATE = "react-native-community-template-0.88.2.tgz"
TEMPLATE_SHA512 = "yIiiAPJyp3OrOZdi1kH9GMgHCn8fJ4ucFbAajXwiBs9ZDNP/4NC4zaUdJRSe2qy7rZyfWEgSN54Vvi4Wzkajrg=="


def native_project(packages, dest):
    template = packages / TEMPLATE
    with template.open("rb") as archive:
        if (
            base64.b64encode(hashlib.file_digest(archive, "sha512").digest()).decode()
            != TEMPLATE_SHA512
        ):
            raise ValueError("React Native upstream template digest mismatch")
        archive.seek(0)
        with tarfile.open(fileobj=archive, mode="r:gz") as contents:
            for entry in contents:
                if entry.name == "package/LICENSE":
                    (dest / "TEMPLATE-LICENSE").write_bytes(
                        contents.extractfile(entry).read()
                    )
                    continue
                prefix = "package/template/"
                if not entry.isfile() or not entry.name.startswith(prefix):
                    continue
                relative = Path(entry.name[len(prefix) :])
                if (
                    relative.name in ("App.tsx", "debug.keystore")
                    or "__tests__" in relative.parts
                ):
                    continue
                path = dest.joinpath(
                    *(
                        part.replace("_", ".", 1) if part.startswith("_") else part
                        for part in relative.parts
                    )
                )
                path.parent.mkdir(parents=True, exist_ok=True)
                path.write_bytes(contents.extractfile(entry).read())
                path.chmod(0o755 if path.name == "gradlew" else 0o644)
    main = dest / "android/app/src/main"
    manifest = main / "AndroidManifest.xml"
    manifest.write_text(manifest.read_text().replace(
        '<uses-permission android:name="android.permission.INTERNET" />',
        '<uses-permission android:name="android.permission.INTERNET" />\n'
        '    <uses-permission android:name="android.permission.CAMERA" />\n'
        '    <uses-feature android:name="android.hardware.camera" android:required="false" />',
    ).replace(
        'android:usesCleartextTraffic="${usesCleartextTraffic}"',
        'android:networkSecurityConfig="@xml/network_security_config"',
    ))
    policy = main / "res/xml/network_security_config.xml"
    policy.parent.mkdir(parents=True, exist_ok=True)
    policy.write_text("""<network-security-config>
    <base-config cleartextTrafficPermitted="false"/>
    <domain-config cleartextTrafficPermitted="true">
        <domain includeSubdomains="false">127.0.0.1</domain>
        <domain includeSubdomains="false">localhost</domain>
    </domain-config>
</network-security-config>
""")
    plist = dest / "ios/HelloWorld/Info.plist"
    info = plistlib.loads(plist.read_bytes())
    info["NSCameraUsageDescription"] = "Take a photo of a document you choose for this workspace."
    info["NSPhotoLibraryUsageDescription"] = "Choose a document photo to preview in this workspace."
    plist.write_bytes(plistlib.dumps(info, sort_keys=False))
    # AndroidX publishes this picker dependency in Google's Maven repository.
    with (dest / "android/build.gradle").open("a") as build:
        build.write("""
allprojects {
    repositories {
        exclusiveContent {
            forRepository { google() }
            filter { includeGroup("androidx.exifinterface") }
        }
    }
}
""")
    gradle = dest / "android/app/build.gradle"
    text = gradle.read_text()
    begin = text.index("    signingConfigs {")
    text = text[:begin] + text[text.index("    buildTypes {", begin) :]
    gradle.write_text(
        text.replace("            signingConfig signingConfigs.debug\n", "")
    )
    return json.loads((dest / "package.json").read_bytes())


def generate(lib, action):
    dest = Path(action["directory"]).absolute()
    if dest.exists() or dest.is_symlink():
        raise ValueError("destination already exists; choose a new starter directory")
    packages = Path(action["packages"]).resolve()
    parts = ["client", "react"]
    native = action["target"] == "react-native"
    if native:
        parts.append("react-native")
    required = [f"fastgentic-{part}-0.1.0.tgz" for part in parts]
    if native:
        required.append(TEMPLATE)
    for filename in required:
        if not (packages / filename).is_file():
            raise ValueError(f"missing {filename}; extract the matching SDK archive and pass --packages fastgentic-sdk/packages")
    with tempfile.TemporaryDirectory(dir=dest.parent) as temp:
        stage = Path(temp) / "project"
        stage.mkdir()
        vendor = stage / "vendor"
        vendor.mkdir()
        if native:
            manifest = native_project(packages, stage)
            shutil.copyfile(lib / "sdk/NativeApp.jsx", stage / "NativeApp.jsx")
            shutil.copyfile(lib / "sdk/StarterApp.jsx", stage / "App.jsx")
            manifest["dependencies"]["react-native-nitro-fetch"] = "1.11.0"
            manifest["dependencies"]["react-native-nitro-modules"] = "0.37.2"
            manifest["dependencies"]["react-native-image-picker"] = "8.3.0"
            manifest["dependencies"]["react-native-keychain"] = "11.0.0"
            shutil.copyfile(lib / "sdk/babel.config.js", stage / "babel.config.js")
            manifest["devDependencies"][
                "@babel/plugin-transform-export-namespace-from"
            ] = "7.29.17"
            # This JavaScript starter uses Metro and the platform CLIs.
            manifest["devDependencies"] = {
                name: version for name, version in manifest["devDependencies"].items()
                if name.startswith(("@babel/", "@react-native-community/cli"))
                or name in ("@react-native/babel-preset", "@react-native/metro-config")
            }
            for script in ("lint", "test"):
                manifest["scripts"].pop(script, None)
            for name in ("jest.config.js", ".eslintrc.js", ".prettierrc.js", "tsconfig.json"):
                (stage / name).unlink(missing_ok=True)
        else:
            for name in ("index.html", "app.jsx"):
                shutil.copyfile(lib / "sdk" / name, stage / name)
            manifest = {
                "name": "fastgentic-embedded-web",
                "private": True,
                "scripts": {
                    "build": "esbuild app.jsx --bundle --jsx=automatic --minify --outfile=app.js"
                },
                "dependencies": {"react-dom": "19.3.1"},
                "devDependencies": {"esbuild": "0.28.2"},
            }
        manifest["dependencies"]["react"] = "19.3.1"
        for part in parts:
            name = f"fastgentic-{part}-0.1.0.tgz"
            shutil.copyfile(packages / name, vendor / name)
            manifest["dependencies"]["@fastgentic/" + part] = "file:vendor/" + name
        (stage / "package.json").write_text(json.dumps(manifest, indent=2) + "\n")
        # Reserve the destination before moving files; competing initializers cannot replace it.
        dest.mkdir()
        # Both paths share a filesystem. The reserved empty directory is atomically replaced.
        stage.replace(dest)
    return {
        "directory": str(dest),
        "target": action["target"],
        "install": "npm install",
    }
