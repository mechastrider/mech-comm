param(
    [string]$Version,
    [string]$SourceRef
)

$ErrorActionPreference = "Stop"

$RepoRoot = (Resolve-Path (Join-Path $PSScriptRoot "..")).Path
$RsDir = $RepoRoot
$DistDir = Join-Path $RepoRoot "dist"

if (-not $Version) {
    $CargoToml = Get-Content (Join-Path $RsDir "crates/bootstrap/Cargo.toml") -Raw
    if ($CargoToml -match 'version\s*=\s*"([^"]+)"') {
        $Version = $Matches[1]
    } else {
        $Version = "0.1.0"
    }
}
$Version = $Version -replace '^v',''
& (Join-Path $PSScriptRoot "check-release-version.ps1") -Version $Version

$DistName = "mech-comm-$Version-win-x64"
$DistPath = Join-Path $DistDir $DistName
$ZipPath = Join-Path $DistDir "$DistName.zip"

Write-Host "=== Mech-Comm Release Build ===" -ForegroundColor Cyan
Write-Host "Version: $Version"
Write-Host "Target:  x86_64-pc-windows-msvc"

Push-Location $RsDir
try {
    Write-Host "`n[1/5] Building frontend (ui/dist)..." -ForegroundColor Yellow
    $Ui = Join-Path $RsDir "crates/presentation_tauri/ui"
    if (-not (Test-Path (Join-Path $Ui "node_modules"))) {
        npm --prefix $Ui ci
        if ($LASTEXITCODE -ne 0) { throw "npm ci failed (is Node 22 installed?)" }
    }
    npm --prefix $Ui run build
    if ($LASTEXITCODE -ne 0) { throw "frontend build failed" }

    Write-Host "`n[2/5] Building release binary..." -ForegroundColor Yellow
    # bootstrap is excluded from the workspace, so build it by manifest path; its
    # artifacts land under crates/bootstrap/target (not the root target/).
    cargo build --locked --release --manifest-path crates/bootstrap/Cargo.toml --target x86_64-pc-windows-msvc
    if ($LASTEXITCODE -ne 0) { throw "cargo build failed" }

    $ExePath = Join-Path $RsDir "crates\bootstrap\target\x86_64-pc-windows-msvc\release\mech-comm.exe"
    if (-not (Test-Path $ExePath)) {
        throw "Binary not found at $ExePath"
    }

    $ExeSize = (Get-Item $ExePath).Length / 1MB
    Write-Host ("Binary size: {0:N1} MB" -f $ExeSize)

    if ($ExeSize -gt 30) {
        Write-Warning "Binary exceeds 30 MB target"
    }

    Write-Host "`n[3/5] Preparing dist directory..." -ForegroundColor Yellow
    if (Test-Path $DistPath) { Remove-Item $DistPath -Recurse -Force }
    New-Item -ItemType Directory -Path $DistPath -Force | Out-Null

    Copy-Item $ExePath (Join-Path $DistPath "mech-comm.exe")

    $ReleaseDir = Split-Path $ExePath -Parent
    Get-ChildItem $ReleaseDir -Filter "*.dll" -File | ForEach-Object {
        Copy-Item $_.FullName $DistPath
    }

    if ($env:SHERPA_ONNX_LIB_DIR) {
        Get-ChildItem $env:SHERPA_ONNX_LIB_DIR -Filter "*.dll" -File | Copy-Item -Destination $DistPath
    }
    foreach ($Dll in "sherpa-onnx-c-api.dll", "onnxruntime.dll") {
        if (-not (Test-Path (Join-Path $DistPath $Dll))) { throw "Missing runtime dependency: $Dll" }
    }

    Copy-Item (Join-Path $RsDir "config.example.yaml") $DistPath

    $ProfilesDest = Join-Path $DistPath "profiles"
    $TrackedProfiles = Join-Path $RepoRoot "profiles"
    if (Test-Path $TrackedProfiles) {
        Copy-Item $TrackedProfiles $ProfilesDest -Recurse
    } else {
        New-Item -ItemType Directory -Path $ProfilesDest -Force | Out-Null
    }

    Copy-Item (Join-Path $RsDir "dist-readme.txt") (Join-Path $DistPath "README.txt")
    Copy-Item (Join-Path $RepoRoot "LICENSE") $DistPath

    if (-not $SourceRef) {
        $SourceRef = (git -C $RepoRoot rev-parse HEAD)
    }
    $Remote = (git -C $RepoRoot remote get-url origin) -replace '\.git$',''
    if ($Remote -match '^git@github.com:(.+)$') {
        $Remote = "https://github.com/$($Matches[1])"
    }
    @(
        "Mech-Comm corresponding source for this build:",
        "$Remote/tree/$SourceRef",
        "Commit: $(git -C $RepoRoot rev-parse HEAD)"
    ) | Set-Content (Join-Path $DistPath "SOURCE.txt") -Encoding UTF8

    Write-Host "`n[4/5] Creating ZIP archive..." -ForegroundColor Yellow
    if (Test-Path $ZipPath) { Remove-Item $ZipPath -Force }
    Compress-Archive -Path $DistPath -DestinationPath $ZipPath

    $Hash = (Get-FileHash $ZipPath -Algorithm SHA256).Hash.ToLowerInvariant()
    "$Hash  $([IO.Path]::GetFileName($ZipPath))" | Set-Content (Join-Path $DistDir "SHA256SUMS") -Encoding ASCII

    Write-Host "`n[5/5] Done!" -ForegroundColor Green
    Write-Host "Archive: $ZipPath"
    Write-Host ("Size:    {0:N1} MB" -f ((Get-Item $ZipPath).Length / 1MB))
    Write-Host "SHA-256: $Hash"
} finally {
    Pop-Location
}
