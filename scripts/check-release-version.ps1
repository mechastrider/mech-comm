param(
    [Parameter(Mandatory = $true)]
    [string]$Version
)

$ErrorActionPreference = "Stop"
$RepoRoot = (Resolve-Path (Join-Path $PSScriptRoot "..")).Path
$Expected = $Version -replace '^v', ''

function Read-CargoVersion([string]$Path) {
    $Content = Get-Content $Path -Raw
    if ($Content -notmatch '(?m)^version\s*=\s*"([^"]+)"') {
        throw "version not found in $Path"
    }
    return $Matches[1]
}

$Actual = [ordered]@{
    "bootstrap Cargo.toml" = Read-CargoVersion (Join-Path $RepoRoot "crates/bootstrap/Cargo.toml")
    "presentation_tauri Cargo.toml" = Read-CargoVersion (Join-Path $RepoRoot "crates/presentation_tauri/Cargo.toml")
    "bootstrap tauri.conf.json" = (Get-Content (Join-Path $RepoRoot "crates/bootstrap/tauri.conf.json") -Raw | ConvertFrom-Json).version
    "presentation_tauri tauri.conf.json" = (Get-Content (Join-Path $RepoRoot "crates/presentation_tauri/tauri.conf.json") -Raw | ConvertFrom-Json).version
    "UI package.json" = (Get-Content (Join-Path $RepoRoot "crates/presentation_tauri/ui/package.json") -Raw | ConvertFrom-Json).version
}

$Mismatches = $Actual.GetEnumerator() | Where-Object { $_.Value -ne $Expected }
if ($Mismatches) {
    $Details = ($Mismatches | ForEach-Object { "$($_.Key)=$($_.Value)" }) -join ", "
    throw "release version $Expected does not match: $Details"
}

Write-Host "Release version is synchronized: $Expected"
