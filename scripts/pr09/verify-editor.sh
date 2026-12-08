#!/bin/sh
set -eu
# The chosen Lima instance contains the pinned Debian image and no host mounts.
: "${LIMA_HOME:?Set LIMA_HOME to a directory dedicated to the PR-09 editor VM}"
lima_bin=${LIMACTL:-limactl}
"$lima_bin" start --tty=false --name=writer scripts/pr09/writer-vm.yaml
trap '"$lima_bin" stop writer' EXIT
"$lima_bin" shell --workdir=/tmp writer -- sudo sh -ec 'cloud-init status --wait || test $? -eq 2; apt-get update -qq; DEBIAN_FRONTEND=noninteractive apt-get install -y --no-install-recommends libreoffice-writer=4:26.8.3.1-0+deb13u1 python3-uno=4:26.8.3.1-0+deb13u1'
"$lima_bin" shell --workdir=/tmp writer -- timeout 100 python3 - /usr/bin/soffice /tmp/pr09-editor <scripts/pr09/editor.py
mkdir -p target/pr-09
folder=$(mktemp -d "$PWD/target/pr-09/writer-run.XXXXXX")
"$lima_bin" copy -r writer:/tmp/pr09-editor "$folder/artifacts"
cat "$folder/artifacts/editor.json"
