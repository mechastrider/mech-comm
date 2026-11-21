# Provision the native SDK outside Cargo's pruned target cache.
$ErrorActionPreference = "Stop"
$Version = "1.13.3"
$ExpectedHash = "5283871ad1552ed5888e639f1b3e6bd76a36806bea827a176ae28394f5d0bfdb"
$Name = "sherpa-onnx-v$Version-win-x64-shared-MT-Release-lib"
$Lock = Get-Content (Join-Path $PSScriptRoot "../crates/bootstrap/Cargo.lock") -Raw
if ($Lock -notmatch ('(?m)^name = "sherpa-onnx-sys"\r?\nversion = "' + [regex]::Escape($Version) + '"')) {
    throw "Update Windows SDK version and checksum to match bootstrap Cargo.lock"
}
# ort-sys copies DLLs into these locations before Cargo necessarily creates examples/.
$Target = if ($env:CARGO_TARGET_DIR) { $env:CARGO_TARGET_DIR } else { Join-Path $PSScriptRoot "../crates/bootstrap/target" }
foreach ($Profile in "debug", "release") {
    foreach ($Subdir in "examples", "deps") {
        New-Item -ItemType Directory -Force (Join-Path $Target "x86_64-pc-windows-msvc/$Profile/$Subdir") | Out-Null
    }
}
$Archive = Join-Path $env:RUNNER_TEMP "$Name.tar.bz2"
Invoke-WebRequest "https://github.com/k2-fsa/sherpa-onnx/releases/download/v$Version/$Name.tar.bz2" -OutFile $Archive
if ((Get-FileHash $Archive -Algorithm SHA256).Hash -ne $ExpectedHash) {
    throw "Sherpa SDK checksum mismatch"
}
tar -xjf $Archive -C $env:RUNNER_TEMP
if ($LASTEXITCODE -ne 0) { throw "Failed to extract Sherpa SDK" }
$Lib = Join-Path $env:RUNNER_TEMP "$Name/lib"
foreach ($File in "sherpa-onnx-c-api.lib", "sherpa-onnx-c-api.dll", "onnxruntime.lib", "onnxruntime.dll") {
    if (-not (Test-Path (Join-Path $Lib $File) -PathType Leaf)) { throw "Missing Sherpa SDK file: $File" }
}
"SHERPA_ONNX_LIB_DIR=$Lib" >> $env:GITHUB_ENV
