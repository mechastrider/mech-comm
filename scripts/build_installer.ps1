param(
    [switch]$SkipFrontend
)

$ErrorActionPreference = "Stop"

$RepoRoot = (Resolve-Path (Join-Path $PSScriptRoot "..")).Path
$BootstrapDir = Join-Path $RepoRoot "crates/bootstrap"

Write-Host "=== Mech-Comm NSIS Installer Build ===" -ForegroundColor Cyan

Push-Location $RepoRoot
try {
    if (-not $SkipFrontend) {
        Write-Host "`n[1/3] Building frontend (ui/dist)..." -ForegroundColor Yellow
        $Ui = Join-Path $RepoRoot "crates/presentation_tauri/ui"
        if (-not (Test-Path (Join-Path $Ui "node_modules"))) {
            npm --prefix $Ui ci
            if ($LASTEXITCODE -ne 0) { throw "npm ci failed (is Node 22 installed?)" }
        }
        npm --prefix $Ui run build
        if ($LASTEXITCODE -ne 0) { throw "frontend build failed" }
    }

    Write-Host "`n[2/3] Ensuring tauri-cli..." -ForegroundColor Yellow
    $TauriCli = Get-Command cargo-tauri -ErrorAction SilentlyContinue
    if (-not $TauriCli) {
        cargo install tauri-cli --version "^2" --locked
        if ($LASTEXITCODE -ne 0) { throw "tauri-cli install failed" }
    }

    Write-Host "`n[3/3] Building NSIS installer..." -ForegroundColor Yellow
    # bootstrap is excluded from the workspace; run tauri from its directory so
    # crates/bootstrap/tauri.conf.json (bundle-only config) is picked up.
    Push-Location $BootstrapDir
    try {
        cargo tauri build --target x86_64-pc-windows-msvc
        if ($LASTEXITCODE -ne 0) { throw "tauri build failed" }
    } finally {
        Pop-Location
    }

    $BundleDir = Join-Path $BootstrapDir "target\x86_64-pc-windows-msvc\release\bundle\nsis"
    $Installer = Get-ChildItem $BundleDir -Filter "*.exe" -ErrorAction SilentlyContinue |
        Select-Object -First 1
    if ($Installer) {
        Write-Host "`nDone!" -ForegroundColor Green
        Write-Host "Installer: $($Installer.FullName)"
        Write-Host ("Size:      {0:N1} MB" -f ($Installer.Length / 1MB))
    } else {
        throw "Installer not found under $BundleDir"
    }
} finally {
    Pop-Location
}
