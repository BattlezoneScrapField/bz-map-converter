# Launch the packaged application and capture a real screenshot of its
# main window into docs/screenshot.png.
param([string]$Exe, [int]$WaitSeconds = 8)
$ErrorActionPreference = "Stop"
$root = $PSScriptRoot | Split-Path
if (-not $Exe) { $Exe = Join-Path $root "dist\BZN_Map_Compatibility_Converter_v0.0.2\BZN_Map_Compatibility_Converter.exe" }

Start-Process -FilePath $Exe | Out-Null
$window = $null
for ($i = 0; $i -lt ($WaitSeconds * 2); $i++) {
    Start-Sleep -Milliseconds 500
    $window = Get-Process -Name "BZN_Map_Compatibility_Converter" -ErrorAction SilentlyContinue |
        Where-Object { $_.MainWindowTitle -like "*BZN Map Compatibility*" } |
        Select-Object -First 1
    if ($window) { break }
}
if (-not $window) { throw "window not found for screenshot" }
Start-Sleep -Seconds 2  # let it settle and finish first paint

Add-Type -AssemblyName System.Windows.Forms
Add-Type -AssemblyName System.Drawing
Add-Type @"
using System;
using System.Runtime.InteropServices;
public static class Win32Shot {
    [DllImport("user32.dll")] public static extern bool GetWindowRect(IntPtr h, out RECT r);
    [DllImport("user32.dll")] public static extern bool SetForegroundWindow(IntPtr h);
    [DllImport("user32.dll")] public static extern bool SetWindowPos(IntPtr h, IntPtr after, int x, int y, int cx, int cy, uint flags);
    [DllImport("dwmapi.dll")] public static extern int DwmGetWindowAttribute(IntPtr h, int attr, out RECT r, int size);
    public struct RECT { public int Left, Top, Right, Bottom; }
}
"@
$hwnd = $window.MainWindowHandle
# Put the window on top so no other window can slip into the capture.
$TOPMOST = [IntPtr](-1)
$SWP_NOMOVE = 0x0002; $SWP_NOSIZE = 0x0001; $SWP_SHOWWINDOW = 0x0040
[Win32Shot]::SetWindowPos($hwnd, $TOPMOST, 0, 0, 0, 0, $SWP_NOMOVE -bor $SWP_NOSIZE -bor $SWP_SHOWWINDOW) | Out-Null
[Win32Shot]::SetForegroundWindow($hwnd) | Out-Null
Start-Sleep -Milliseconds 600
# Visible frame bounds exclude the invisible DWM resize border around the window.
$rect = New-Object Win32Shot+RECT
$extended = [Win32Shot]::DwmGetWindowAttribute($hwnd, 9, [ref]$rect, [System.Runtime.InteropServices.Marshal]::SizeOf($rect))
if ($extended -ne 0) {
    [Win32Shot]::GetWindowRect($hwnd, [ref]$rect) | Out-Null
}
$width = $rect.Right - $rect.Left
$height = $rect.Bottom - $rect.Top
$bitmap = New-Object System.Drawing.Bitmap($width, $height)
$graphics = [System.Drawing.Graphics]::FromImage($bitmap)
$graphics.CopyFromScreen($rect.Left, $rect.Top, 0, 0, $bitmap.Size)
$docs = Join-Path $root "docs"
New-Item -ItemType Directory -Force -Path $docs | Out-Null
$out = Join-Path $docs "screenshot.png"
$bitmap.Save($out, [System.Drawing.Imaging.ImageFormat]::Png)
$graphics.Dispose(); $bitmap.Dispose()
Stop-Process -Name "BZN_Map_Compatibility_Converter" -Force -ErrorAction SilentlyContinue
Write-Host "screenshot: $out (${width}x${height})"
