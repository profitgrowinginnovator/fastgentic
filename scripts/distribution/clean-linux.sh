#!/usr/bin/env bash
# Run the final self-extracting ELF and its child processes in a networkless scratch image.
set -euo pipefail
engine=${CONTAINER_ENGINE:-docker}
asset=$(realpath "${1:?usage: clean-linux.sh INSTALLER RELEASE_TREE}")
release=$(realpath "${2:?release tree required to discover qualified ELF dependencies}")
stage=$(mktemp -d)
image="fastgentic-clean:qualification-$$"
service_id=
cleanup() {
  if [[ -n $service_id ]]; then "$engine" rm -f "$service_id" >/dev/null 2>&1 || true; fi
  "$engine" image rm "$image" >/dev/null 2>&1 || true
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
"$engine" build --network none -t "$image" "$stage"
"$engine" save -o "$stage/image.tar" "$image"
python3 "$(dirname "$0")/inspect_payload.py" image "$stage/image.tar"
mkdir "$stage/work"
chmod 1777 "$stage/work"
trace_check() {
  local trace=$1
  if ! grep -Fq 'execve("/bin/fastgentic"' "$trace"; then
    echo 'Missing execution trace for the native installer' >&2
    exit 1
  fi
  if grep -Ei 'execve(at)?\([^"]*"([^"]*/)?(python(w|[0-9.]*)?|pypy[0-9.]*)"' "$trace"; then
    echo 'Attempted Python execution' >&2
    exit 1
  fi
  echo "Traced $2: $(grep -Ec 'execve(at)?\(' "$trace") process execution calls"
}
run() {
  "$engine" run --rm --user "$(id -u):$(id -g)" --network none --cap-add SYS_PTRACE -v "$stage/work:/work" -w "$1" "$image" "${@:2}"
  trace_check "$stage/work/exec.log" "$2"
}
run /work doctor
run /work init /work/example
project=/work/example
run "$project" validate application.json
run "$project" build application.json -o application.wasm
run "$project" test application.json
service_id=$("$engine" run -d --user "$(id -u):$(id -g)" --network none --cap-add SYS_PTRACE \
  -v "$stage/work:/work" -w "$project" --entrypoint /bin/strace "$image" \
  -f -qq -s 512 -e trace=execve,execveat -o /work/service-exec.log /bin/fastgentic run application.wasm --profile local)
for _ in {1..180}; do
  [[ -S "$stage/work/example/.fastgentic/service.sock" ]] && break
  if [[ $("$engine" inspect -f '{{.State.Running}}' "$service_id") != true ]]; then
    "$engine" logs "$service_id" >&2
    exit 1
  fi
  sleep 1
done
test -S "$stage/work/example/.fastgentic/service.sock"
run "$project" invoke hello.echo --input input.json | tee "$stage/invoke.log"
grep -Fq '"status": "completed"' "$stage/invoke.log"
grep -Fq '\"message\":\"hello\"' "$stage/invoke.log"
"$engine" rm -f "$service_id" >/dev/null
service_id=
trace_check "$stage/work/service-exec.log" run
run "$project" inspect application.wasm
run "$project" export application.wasm -o exported.json
run "$project" build exported.json -o rebuilt.wasm
run "$project" package application.wasm --target oci -o release.oci

if [[ -n ${3:-} ]]; then
  cp -R "$3" "$stage/work/cloud"
  run /work/cloud package application.wasm --target cloud-run -o image
  run /work/cloud deploy application.wasm --target gcp --dry-run
  "$engine" build --platform linux/amd64 -t "$image" "$stage/work/cloud/image"
  "$engine" save -o "$stage/production.tar" "$image"
  python3 "$(dirname "$0")/inspect_payload.py" image "$stage/production.tar"
fi
