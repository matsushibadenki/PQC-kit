#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")"

npm ci --no-audit --no-fund
npm run build
cargo build --locked -p pqc-webview-test --features webview

# Closing the window without finishing the JS assertions can also exit with status 0.
log=$(mktemp)
trap 'rm -f "$log"' EXIT
dbus-run-session -- xvfb-run -a timeout 90s \
  cargo run --locked -p pqc-webview-test --features webview | tee "$log"
grep -Fxq 'PQC WebView checks passed' "$log"
