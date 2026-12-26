# Opens the app on Windows, checks that it stays open and keeps its files,
# that a second copy closes by itself, and takes a picture of the screen.
# Usage: scripts/windows-check.ps1 EXE
param([string]$exe)
$ErrorActionPreference = "Stop"
$out = "out/windows-check"
New-Item -ItemType Directory -Force $out | Out-Null
$env:HP_DIR = Join-Path (Get-Location) "$out/files"
$failed = $false
function Check($ok, $what) {
  if ($ok) { "pass  $what" } else { "FAIL  $what"; $script:failed = $true }
}

# Whether all of the window is on the screen and above the taskbar.
Add-Type -AssemblyName System.Windows.Forms, System.Drawing
Add-Type @"
using System;
using System.Runtime.InteropServices;
public struct Edges { public int Left, Top, Right, Bottom; }
public static class Win {
  [DllImport("user32.dll")] public static extern bool GetWindowRect(IntPtr w, out Edges e);
}
"@
function Whole($app) {
  $app.Refresh()
  $e = New-Object Edges
  [Win]::GetWindowRect($app.MainWindowHandle, [ref]$e) | Out-Null
  $room = [System.Windows.Forms.Screen]::PrimaryScreen.WorkingArea
  Write-Host "window $($e.Left),$($e.Top) to $($e.Right),$($e.Bottom) in $room"
  # Windows counts an unseen edge of a few pixels as part of it.
  $e.Top -ge $room.Top -and $e.Bottom -le $room.Bottom + 8 -and $e.Left -ge $room.Left - 8 -and $e.Right -le $room.Right + 8
}

function Shot($name) {
  $area = [System.Windows.Forms.Screen]::PrimaryScreen.Bounds
  $all = New-Object System.Drawing.Bitmap $area.Width, $area.Height
  [System.Drawing.Graphics]::FromImage($all).CopyFromScreen($area.Location, [System.Drawing.Point]::Empty, $area.Size)
  $all.Save((Join-Path (Get-Location) "$out/$name.jpg"), [System.Drawing.Imaging.ImageFormat]::Jpeg)
  # In the log, for looking at without a download.
  "SHOT $name.jpg " + [Convert]::ToBase64String([IO.File]::ReadAllBytes("$out/$name.jpg"))
}

$app = Start-Process $exe -PassThru
Start-Sleep 8
Check (-not $app.HasExited) "the app stays open"
Check ($app.MainWindowHandle -ne 0) "it has a window"
Check (Whole $app) "all of the window can be seen"
Shot "1-first"
$second = Start-Process $exe -PassThru
Start-Sleep 5
Check $second.HasExited "a second copy closes by itself"
$app.CloseMainWindow() | Out-Null
Start-Sleep 3
Check $app.HasExited "it closes"

# With a city chosen, it opens at home.
'{"city":"JO.Amman"}' | Out-File -Encoding utf8NoBOM "$env:HP_DIR/settings.json"
$app = Start-Process $exe -PassThru
Start-Sleep 6
Shot "2-home"
Check (Test-Path "$env:HP_DIR/wird.json") "the place in the adhkar is kept"
$app.CloseMainWindow() | Out-Null
Start-Sleep 3
if (-not $app.HasExited) { $app.Kill() }
if ($failed) { "SOMETHING FAILED"; exit 1 } else { "ALL PASSED" }
