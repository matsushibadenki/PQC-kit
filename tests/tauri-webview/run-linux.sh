#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")"

npm ci --no-audit --no-fund
npm run build
dbus-run-session -- xvfb-run -a node run-host.mjs
