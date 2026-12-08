#!/usr/bin/env bash
# Run the final self-extracting ELF and its child processes in a networkless scratch image.
set -euo pipefail
asset=$(realpath "${1:?usage: clean-linux.sh INSTALLER RELEASE_TREE}")
release=$(realpath "${2:?release tree required to discover qualified ELF dependencies}")
stage=$(mktemp -d)
image="fastgentic-clean:qualification-$$"
cleanup() {
  docker image rm "$image" >/dev/null 2>&1 || true
  rm -rf "$stage"
}
trap cleanup EXIT
root="$stage/root"
mkdir -p "$root/bin" "$root/work" "$root/tmp"
chmod 1777 "$root/work" "$root/tmp"
cp "$asset" "$root/bin/fastgentic"
cp "$(command -v strace)" "$root/bin/strace"
while IFS= read -r -d '' binary; do
  if file -b "$binary" | grep -q ELF; then
    resolved=$(ldd "$binary" 2>&1 || true)
    if grep -q 'not found' <<<"$resolved"; then
      echo "Unresolved library in $binary" >&2
      exit 1
    fi
    while read -r lib; do
      mkdir -p "$root$(dirname "$lib")"
      cp -L "$lib" "$root$lib"
    done < <(awk '{for(i=1;i<=NF;i++) if ($i ~ /^\//) print $i}' <<<"$resolved")
  fi
done < <(find "$release" "$root/bin" -type f -perm /111 -print0)
cat > "$stage/Dockerfile" <<'EOF'
FROM scratch
COPY root /
USER 65532:65532
ENV HOME=/work XDG_CACHE_HOME=/work/cache PATH=/bin
WORKDIR /work
ENTRYPOINT ["/bin/strace","-f","-qq","-s","512","-e","trace=execve,execveat","-o","/work/exec.log","/bin/fastgentic"]
EOF
docker build --network none -t "$image" "$stage"
docker save -o "$stage/image.tar" "$image"
python3 "$(dirname "$0")/inspect_payload.py" image "$stage/image.tar"
mkdir "$stage/work"
chmod 1777 "$stage/work"
run() {
  docker run --rm --user "$(id -u):$(id -g)" --network none --cap-add SYS_PTRACE -v "$stage/work:/work" -w "$1" "$image" "${@:2}"
  if grep -Ei 'execve(at)?\([^"]*"([^"]*/)?(python(w|[0-9.]*)?|pypy[0-9.]*)"' "$stage/work/exec.log"; then
    echo 'Attempted Python execution' >&2
    exit 1
  fi
}
run /work doctor
run /work init /work/example
project=/work/example
run "$project" validate application.json
run "$project" build application.json -o application.wasm
run "$project" test application.json
run "$project" inspect application.wasm
run "$project" export application.wasm -o exported.json
run "$project" build exported.json -o rebuilt.wasm
run "$project" package application.wasm --target oci -o release.oci

if [[ -n ${3:-} ]]; then
  cp -R "$3" "$stage/work/cloud"
  run /work/cloud package application.wasm --target cloud-run -o image
  run /work/cloud deploy application.wasm --target gcp --dry-run
  docker build --platform linux/amd64 -t "$image" "$stage/work/cloud/image"
  docker save -o "$stage/production.tar" "$image"
  python3 "$(dirname "$0")/inspect_payload.py" image "$stage/production.tar"
fi
