#!/usr/bin/env bash
# Select a catalogue binding on reviewed main. No credential is available here.
set -euo pipefail
[[ "$GITHUB_REF" == refs/heads/main && "$GITHUB_EVENT_NAME" == workflow_dispatch ]] || exit 0
entry=$(jq -ce --arg id "${RIG_TARGET:-}" '[.demos[] | select(.rig and ($id == "" or .id == $id))] |
  if length > 1 then error("ambiguous Rig selection") else .[0] // {} end' scripts/demos/catalog.json)
[[ "$entry" != '{}' ]] || exit 0
# Hosted inference is mandatory for a selected model deployment on Actions.
# A missing operator configuration must never fall back to a local model.
url_pattern='^https://[a-zA-Z0-9.-]+(:[0-9]+)?(/[a-zA-Z0-9._/-]*)?$'
[[ "$RIG_URL" =~ $url_pattern && "$RIG_MODEL" =~ ^[a-zA-Z0-9._:/-]+$ && ${#RIG_MODEL} -le 256 ]] || {
  echo "::error::Configure a credential-free HTTPS FASTGENTIC_RIG_URL and FASTGENTIC_RIG_MODEL together"
  exit 1
}
jq -er 'select([.id,.rig.server]|all(test("^[a-z][a-z0-9-]{0,63}$"))) |
  "FASTGENTIC_RIG_DEMO=\(.id)\nFASTGENTIC_RIG_SERVER=\(.rig.server)"' <<<"$entry" >> "$GITHUB_ENV"
printf 'FASTGENTIC_RIG_URL=%s\nFASTGENTIC_RIG_MODEL=%s\n' "$RIG_URL" "$RIG_MODEL" >> "$GITHUB_ENV"
# Scope comes from reviewed provider bindings, never from a dispatched argument.
access=$(jq -er .rig.access <<<"$entry")
jq -er '[.bindings[].scope] | unique | select(length==1) | .[0] |
  select([.project,.environment,.application,.tenant]|all(test("^[a-zA-Z0-9_-]{1,64}$"))) |
  "RIG_PROJECT=\(.project)\nRIG_ENVIRONMENT=\(.environment)\nRIG_APPLICATION=\(.application)\nRIG_TENANT=\(.tenant)"' "$access" >> "$GITHUB_ENV"
