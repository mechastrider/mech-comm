<#
.SYNOPSIS
    Генерация expected.json для parity-тестов на основе Python-прототипа.

.DESCRIPTION
    Запускает generate_parity_expected.py, который использует PhoneticCommandAnalyzer
    из Python-прототипа и сохраняет результаты в mech-comm-rs/tests/parity/expected.json.

    Запуск: pwsh scripts/run_parity.ps1
#>

$ErrorActionPreference = "Stop"

$repoRoot = Resolve-Path (Join-Path $PSScriptRoot "..")
$prototypeDir = Join-Path $repoRoot "prototype"
$genScript = Join-Path $PSScriptRoot "generate_parity_expected.py"

if (-not (Test-Path $prototypeDir)) {
    Write-Error "prototype/ not found at $prototypeDir"
    exit 1
}

$venvPython = Join-Path $prototypeDir ".venv\Scripts\python.exe"
if (Test-Path $venvPython) {
    & $venvPython $genScript
} else {
    & python $genScript
}

if ($LASTEXITCODE -ne 0) {
    Write-Error "Python parity generation failed"
    exit 1
}

$outputPath = Join-Path $repoRoot "mech-comm-rs\tests\parity\expected.json"
Write-Host "Parity snapshot written to $outputPath" -ForegroundColor Green
