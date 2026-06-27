# Build the React frontend, then run the Mech-Comm desktop app (Tauri, release).
#
# Release embeds ui/dist via generate_context!, so no Vite dev server is needed.
# All arguments are passed through to the binary's cargo invocation.
#
# Examples:
#   ./scripts/run.ps1 -- --config config.yaml
#   ./scripts/run.ps1 -- --fake
#
# For UI hot-reload during development use a debug build with a Vite dev server
# instead (two terminals): `npm --prefix crates/presentation_tauri/ui run dev`
# and `cargo run --no-default-features --features sherpa --manifest-path
# crates/bootstrap/Cargo.toml -- --config config.yaml`.

$ErrorActionPreference = "Stop"
$RepoRoot = (Resolve-Path (Join-Path $PSScriptRoot "..")).Path
$Ui = Join-Path $RepoRoot "crates/presentation_tauri/ui"

Push-Location $RepoRoot
try {
    if (-not (Test-Path (Join-Path $Ui "node_modules"))) {
        Write-Host "[setup] Installing frontend dependencies (npm ci)..." -ForegroundColor Yellow
        npm --prefix $Ui ci
        if ($LASTEXITCODE -ne 0) { throw "npm ci failed (is Node 22 installed?)" }
    }

    Write-Host "[1/2] Building frontend (ui/dist)..." -ForegroundColor Yellow
    npm --prefix $Ui run build
    if ($LASTEXITCODE -ne 0) { throw "frontend build failed" }

    Write-Host "[2/2] Running app (release)..." -ForegroundColor Yellow
    cargo run --release --manifest-path crates/bootstrap/Cargo.toml @args
} finally {
    Pop-Location
}
