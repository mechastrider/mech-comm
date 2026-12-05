# Build the React frontend, then run the Mech-Comm desktop app (Tauri, release).
#
# Release embeds ui/dist via generate_context!, so no Vite dev server is needed.
# With -SkipBuild as the first argument, run the existing release executable.
# In that mode, pass only application arguments after the optional --.
# Otherwise, all arguments are forwarded to cargo run.
#
# Examples:
#   ./scripts/run.ps1 -- --config config.yaml
#   ./scripts/run.ps1 -- --fake
#   ./scripts/run.ps1 -SkipBuild -- --config config.yaml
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
    if ($args.Count -gt 0 -and $args[0] -eq "-SkipBuild") {
        $Exe = Join-Path $RepoRoot "crates/bootstrap/target/release/mech-comm.exe"
        if (-not (Test-Path -LiteralPath $Exe -PathType Leaf)) {
            throw "Release executable not found: $Exe. Run scripts/run.ps1 without -SkipBuild first."
        }

        $FirstAppArg = 1
        if ($args.Count -gt 1 -and $args[1] -eq "--") {
            $FirstAppArg = 2
        }
        $AppArgs = @($args | Select-Object -Skip $FirstAppArg)
        & $Exe @AppArgs
        exit $LASTEXITCODE
    }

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
