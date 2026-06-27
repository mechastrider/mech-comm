param(
    [string]$RepoRoot = (Resolve-Path (Join-Path $PSScriptRoot "..")).Path,
    [string]$OutputPath,
    [switch]$SkipBuild,
    [int]$TimeoutSec = 45
)

$ErrorActionPreference = "Stop"
Set-StrictMode -Version Latest

if (-not $OutputPath) {
    $OutputPath = Join-Path $RepoRoot "docs/ui-mockups/screenshots/app-real-window-fake-dpi-fixed.png"
}

$rustRoot = $RepoRoot
# Use the release binary: it embeds ui/dist (generate_context!) and needs no
# Vite dev server, unlike a debug build. bootstrap is excluded from the
# workspace, so it builds by manifest path under crates/bootstrap/target.
$exePath = Join-Path $rustRoot "crates/bootstrap/target/release/mech-comm.exe"
$ui = Join-Path $rustRoot "crates/presentation_tauri/ui"
$outDir = Split-Path -Parent $OutputPath
New-Item -ItemType Directory -Force $outDir | Out-Null

if (-not $SkipBuild) {
    Push-Location $rustRoot
    try {
        Write-Host "Building frontend (ui/dist)..."
        if (-not (Test-Path (Join-Path $ui "node_modules"))) { npm --prefix $ui ci }
        npm --prefix $ui run build
        Write-Host "Building mech-comm (release)..."
        cargo build --release --manifest-path crates/bootstrap/Cargo.toml
    }
    finally {
        Pop-Location
    }
}

if (-not (Test-Path $exePath)) {
    throw "Binary not found: $exePath"
}

Add-Type -AssemblyName System.Drawing
Add-Type @"
using System;
using System.Runtime.InteropServices;
public static class CaptureWin32 {
  [StructLayout(LayoutKind.Sequential)]
  public struct RECT { public int Left; public int Top; public int Right; public int Bottom; }
  [DllImport("user32.dll")] public static extern bool SetProcessDPIAware();
  [DllImport("user32.dll")] public static extern bool GetWindowRect(IntPtr hWnd, out RECT rect);
  [DllImport("dwmapi.dll")] public static extern int DwmGetWindowAttribute(
      IntPtr hwnd, int dwAttribute, out RECT pvAttribute, int cbAttribute);
}
"@

[void][CaptureWin32]::SetProcessDPIAware()

$appProc = Start-Process -FilePath $exePath -ArgumentList @("--fake") -WorkingDirectory $rustRoot -PassThru

try {
    $deadline = (Get-Date).AddSeconds($TimeoutSec)
    $windowHandle = [IntPtr]::Zero

    do {
        Start-Sleep -Milliseconds 300
        $proc = Get-Process -Id $appProc.Id -ErrorAction SilentlyContinue
        if ($null -eq $proc) {
            throw "Application exited before window appeared."
        }
        $proc.Refresh()
        $windowHandle = $proc.MainWindowHandle
    } while (($windowHandle -eq [IntPtr]::Zero) -and ((Get-Date) -lt $deadline))

    if ($windowHandle -eq [IntPtr]::Zero) {
        throw "Main window handle not found within timeout (${TimeoutSec}s)."
    }

    Start-Sleep -Milliseconds 800

    $rect = New-Object CaptureWin32+RECT
    $DWMWA_EXTENDED_FRAME_BOUNDS = 9
    $hr = [CaptureWin32]::DwmGetWindowAttribute(
        $windowHandle,
        $DWMWA_EXTENDED_FRAME_BOUNDS,
        [ref]$rect,
        [System.Runtime.InteropServices.Marshal]::SizeOf([type]"CaptureWin32+RECT")
    )

    if ($hr -ne 0) {
        [void][CaptureWin32]::GetWindowRect($windowHandle, [ref]$rect)
    }

    $width = [Math]::Max(1, $rect.Right - $rect.Left)
    $height = [Math]::Max(1, $rect.Bottom - $rect.Top)

    $bitmap = New-Object System.Drawing.Bitmap $width, $height
    $graphics = [System.Drawing.Graphics]::FromImage($bitmap)
    $graphics.CopyFromScreen(
        $rect.Left,
        $rect.Top,
        0,
        0,
        (New-Object System.Drawing.Size($width, $height))
    )
    $bitmap.Save($OutputPath, [System.Drawing.Imaging.ImageFormat]::Png)

    $graphics.Dispose()
    $bitmap.Dispose()

    Write-Host "Saved screenshot: $OutputPath ($width x $height)"
}
finally {
    $proc = Get-Process -Id $appProc.Id -ErrorAction SilentlyContinue
    if ($null -ne $proc) {
        Stop-Process -Id $appProc.Id -Force -ErrorAction SilentlyContinue
    }
}
