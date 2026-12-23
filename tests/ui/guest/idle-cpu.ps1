# Runs inside the guest, in session 1. Diagnostic 93-idle-cpu: what the process
# costs with its windows open and after they are closed. It judges nothing but
# that the measurement took place; the numbers are for comparing two builds
# (v2.0 acceptance item G-4: v1.0.1 on egui against v2.0 on gpui).
#
# No keys are pressed while it samples, so whatever it reports is the cost of
# the program sitting there.
#
# ASCII only on purpose. PowerShell 5.1 reads a BOM-less UTF-8 script as CP932.

$ErrorActionPreference = "Continue"
$exe = "C:\Test\winremap.exe"
$outPath = "C:\Test\93-idle-cpu.txt"
$lines = New-Object System.Collections.Generic.List[string]
function Say([string]$s) { $lines.Add($s) }
function Flush { $lines | Set-Content $outPath -Encoding UTF8 }
trap { Say "EXCEPTION: $_"; Say $_.ScriptStackTrace; Flush; exit 1 }

. "$PSScriptRoot\ui-helpers.ps1"

Add-Type -AssemblyName System.Drawing
function Save-Shot([string]$path, $w) {
    $r = $w.Current.BoundingRectangle
    $bmp = New-Object System.Drawing.Bitmap([int]$r.Width, [int]$r.Height)
    $g = [System.Drawing.Graphics]::FromImage($bmp)
    $g.CopyFromScreen([int]$r.X, [int]$r.Y, 0, 0, $bmp.Size)
    $bmp.Save($path, [System.Drawing.Imaging.ImageFormat]::Png)
    $g.Dispose(); $bmp.Dispose()
}

function Sample([string]$label, [int]$seconds) {
    $p = Get-Process winremap -ErrorAction Stop | Select-Object -First 1
    $p.Refresh(); $before = $p.TotalProcessorTime
    Start-Sleep -Seconds $seconds
    $p.Refresh(); $used = [int]($p.TotalProcessorTime - $before).TotalMilliseconds
    Say ("SAMPLE {0,-22} {1,6} ms in {2}s  threads={3} private={4}MB working={5}MB" -f `
            $label, $used, $seconds, $p.Threads.Count, [int]($p.PrivateMemorySize64 / 1MB), [int]($p.WorkingSet64 / 1MB))
}

Say ("version " + (& $exe --version))
Start-App "C:\Test\minimal.toml" | Out-Null
Start-Sleep -Seconds 5
Sample "never-opened" 60
$opened = (Open-Settings) -and (Open-Log)
Start-Sleep -Seconds 5
Say ("windows open: " + (Get-AppWindows).Count)
Sample "both-open" 60
$closed = (Close-WindowLike "WinRemap*settings") -and (Close-WindowLike "WinRemap*log")
Start-Sleep -Seconds 5
$left = (Get-AppWindows).Count
Say ("windows open: " + $left)
foreach ($i in 1..3) { Sample "closed-$i" 60 }
# The windows have to come back whole: the build may have let go of the GPU
# while they were closed (ADR 0095). Whether they look right is for a person.
$reopened = (Open-Settings) -and (Open-Log)
Start-Sleep -Seconds 3
$w = Get-WindowLike "WinRemap*log"
if ($w) { Save-Shot "C:\Test\idle-reopened-log.png" $w }
Close-WindowLike "WinRemap*log" | Out-Null
Start-Sleep -Seconds 1
$w = Get-WindowLike "WinRemap*settings"
if ($w) { Save-Shot "C:\Test\idle-reopened-settings.png" $w }
Get-Process winremap -ErrorAction SilentlyContinue | Stop-Process -Force -ErrorAction SilentlyContinue
$ok = $opened -and $closed -and ($left -eq 0) -and $reopened
Say ("RESULT: {0} of 1 checks passed" -f $(if ($ok) { 1 } else { 0 }))
if (-not $ok) { Say "FAILED: windows-opened-and-closed" }
Flush
exit $(if ($ok) { 0 } else { 1 })
