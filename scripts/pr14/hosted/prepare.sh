#!/usr/bin/env bash
# Generate the source-tree candidate through the same public CLI as a release consumer.
set -euo pipefail
root=$(cd "$(dirname "$0")/../../.." && pwd)
destination=${1:?supply the destination for the generated starter}
cli=${2:?supply the matching native fastgentic binary}
mkdir -p "$(dirname "$destination")"
stage=$(mktemp -d)
trap 'rm -rf "$stage"' EXIT
assets="$stage/libexec/fastgentic/sdk"
mkdir -p "$assets" "$stage/bin" "$stage/packages"
cp "$cli" "$stage/bin/fastgentic"
cp "$root/examples/embedded-react-native/"{NativeApp,StarterApp}.jsx "$root/sdk/babel.config.js" "$assets/"
for part in client react react-native; do
    (cd "$root/sdk/packages/$part" && npm pack --ignore-scripts --pack-destination "$stage/packages")
done
(cd "$stage/packages" && npm pack @react-native-community/template@0.88.2 --ignore-scripts)
"$stage/bin/fastgentic" sdk init "$destination" --target react-native --packages "$stage/packages"

# The fixture stays in the runner's generated starter and is excluded from releases.
mv "$destination/App.jsx" "$destination/Starter.jsx"
cp "$root/scripts/pr14/hosted/CatalogueApp.jsx" "$destination/App.jsx"
