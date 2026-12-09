#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/../../.."
exec node examples/travel/centre/server.mjs "$@"
