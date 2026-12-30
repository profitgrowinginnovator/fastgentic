#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/../../.."
case "${1:-help}" in
  prepare)
    npm ci --prefix examples/travel/mcp --ignore-scripts
    node examples/models.mjs embedding
    node examples/build.mjs travel ;;
  test) node --test examples/travel/approval/itinerary.test.mjs
    exec node examples/travel/approval/console.mjs "$@" ;;
  run) exec node examples/travel/approval/console.mjs "$@" ;;
  *) echo "Usage: examples/travel/approval/demo.sh prepare|run [SESSION]|test" >&2; exit 2 ;;
esac
