#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/../.."
: "${LIMA_HOME:?Set LIMA_HOME to a private PR-17 qualification directory}"
lima=${LIMACTL:-limactl}
"$lima" start --tty=false --name=writer scripts/pr09/writer-vm.yaml
trap '"$lima" stop writer' EXIT
"$lima" shell --workdir=/tmp writer -- sudo sh -ec 'cloud-init status --wait || test $? -eq 2; apt-get update -qq; DEBIAN_FRONTEND=noninteractive apt-get install -y --no-install-recommends libreoffice-writer=4:26.8.3.1-0+deb13u1 python3-uno=4:26.8.3.1-0+deb13u1'
"$lima" shell --workdir=/tmp writer -- timeout 100 python3 - /usr/bin/soffice /tmp/willow-review 'Fictional draft contract FG-CONV-001. 18 Willow Avenue. Inspection period: ten working days.' < scripts/pr09/editor.py
mkdir -p target/pr-17
out=$(mktemp -d "$PWD/target/pr-17/writer.XXXXXX")
"$lima" copy -r writer:/tmp/willow-review "$out/documents"
cat "$out/documents/editor.json"
