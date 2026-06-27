#!/usr/bin/env bash
# Build the React frontend, then run the Mech-Comm desktop app (Tauri, release).
#
# Release embeds ui/dist via generate_context!, so no Vite dev server is needed.
# All arguments are passed through to the binary's cargo invocation, e.g.:
#   ./scripts/run.sh -- --config config.yaml
#   ./scripts/run.sh -- --fake
# For Vite hot reload, run the debug binary with `--no-default-features` while
# the Vite dev server is running; see README.md.
#
# On Linux, building the ONNX runtime (ort) may need libstdc++ on LIBRARY_PATH;
# see AGENTS.md if linking fails. webkit2gtk-4.1 dev libs + Node 22 are required.
set -euo pipefail

cd "$(dirname "$0")/.."
UI="crates/presentation_tauri/ui"

if [ ! -d "$UI/node_modules" ]; then
  echo "[setup] Installing frontend dependencies (npm ci)..."
  npm --prefix "$UI" ci
fi

echo "[1/2] Building frontend (ui/dist)..."
npm --prefix "$UI" run build

echo "[2/2] Running app (release)..."
exec cargo run --release --manifest-path crates/bootstrap/Cargo.toml "$@"
