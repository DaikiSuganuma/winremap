# Runs inside the guest, in session 1. Not a check: it photographs the
# settings window, because whether a window reads well is something no
# assertion covers (the same reason 00-log-view keeps its screenshots).
#
# Four pictures - the general page and a keymap's page, viewing and editing - of whichever build the
# runner sent, so the egui and the gpui windows can be put side by side while
# the windows are ported (v2.0 plan G3) and the manual's screenshots can be
# retaken afterwards (G5).
#
# Run by name; it is not part of "all".
#
# ASCII only on purpose. PowerShell 5.1 reads a BOM-less UTF-8 script as CP932,
# so a Japanese literal here would arrive mangled.

$ErrorActionPreference = "Continue"
$exe = "C:\Test\winremap.exe"
$outPath = "C:\Test\91-settings-shots.txt"

$lines = New-Object System.Collections.Generic.List[string]
function Say([string]$s) { $lines.Add($s) }
function Flush { $lines | Set-Content $outPath -Encoding UTF8 }
trap { Say "EXCEPTION: $_"; Say $_.ScriptStackTrace; Flush; exit 1 }

. "$PSScriptRoot\ui-helpers.ps1"
Add-Type -AssemblyName System.Drawing

function Save-Shot([string]$path, $w) {
    if (-not $w) { Say "  no window to photograph for $path"; return }
    $r = $w.Current.BoundingRectangle
    $bmp = New-Object System.Drawing.Bitmap([int]$r.Width, [int]$r.Height)
    $g = [System.Drawing.Graphics]::FromImage($bmp)
    $g.CopyFromScreen([int]$r.X, [int]$r.Y, 0, 0, $bmp.Size)
    $bmp.Save($path, [System.Drawing.Imaging.ImageFormat]::Png)
    $g.Dispose()
    $bmp.Dispose()
    Say ("  screenshot: $path  " + [int]$r.Width + "x" + [int]$r.Height)
}

Start-App "C:\Test\uitest.toml" | Out-Null
Say ("winremap running: " + [bool](Get-Process winremap -ErrorAction SilentlyContinue))
Say ("settings opened: " + (Open-Settings))
$w = Get-WindowLike "*ettings*"
Say ("settings window: " + $(if ($w) { "'" + $w.Current.Name + "'" } else { "NOT OPEN" }))
Focus-Window $w | Out-Null
Start-Sleep -Seconds 1
Save-Shot "C:\Test\settings-general.png" $w

# Every element, so a picture that looks wrong can be read against what the
# window says it contains.
foreach ($e in $w.FindAll($desc, $any)) {
    Say ("  " + $e.Current.ControlType.ProgrammaticName + " '" + $e.Current.Name + "'")
}

# The first keymap: the fixture names it, and the tree carries that name.
$row = Find-Named $w "notepad"
Say ("keymap row found: " + [bool]$row)
if ($row) { Invoke-Element $row | Out-Null }
Start-Sleep -Seconds 2
Save-Shot "C:\Test\settings-keymap.png" (Get-WindowLike "*ettings*")

Get-Process winremap -ErrorAction SilentlyContinue | Stop-Process -Force -ErrorAction SilentlyContinue
Say "done"

# The same two pages in edit mode. The keymap page first, since it is the one
# already showing.
Start-App "C:\Test\uitest.toml" | Out-Null
Open-Settings | Out-Null
$w = Get-WindowLike "*ettings*"
Focus-Window $w | Out-Null
$row = Find-Named $w "notepad"
if ($row) { Invoke-Element $row | Out-Null }
Start-Sleep -Seconds 1
$edit = Find-Named (Get-WindowLike "*ettings*") "Edit"
Say ("edit button found: " + [bool]$edit)
if ($edit) { Invoke-Element $edit | Out-Null }
Start-Sleep -Seconds 2
$w = Get-WindowLike "*ettings*"
Save-Shot "C:\Test\settings-edit-keymap.png" $w
foreach ($e in $w.FindAll($desc, $any)) {
    Say ("  E " + $e.Current.ControlType.ProgrammaticName + " '" + $e.Current.Name + "'")
}
$entered = [bool](Find-Named $w "Save")
$general = Find-Named $w "General"
if ($general) { Invoke-Element $general | Out-Null }
Start-Sleep -Seconds 2
Save-Shot "C:\Test\settings-edit-general.png" (Get-WindowLike "*ettings*")
Get-Process winremap -ErrorAction SilentlyContinue | Stop-Process -Force -ErrorAction SilentlyContinue

# Two things the pictures depend on, so a run that photographed the wrong
# thing says so instead of handing back four plausible images.
Say ("CHECK window-opened                " + $(if ($w) { "pass" } else { "FAIL" }))
Say ("CHECK edit-mode-entered            " + $(if ($entered) { "pass" } else { "FAIL" }))
if ($w -and $entered) { Say "RESULT: 2 of 2 checks passed" }
else { Say "RESULT: fewer than 2 of 2 checks passed"; Say "FAILED: see the CHECK lines" }
Flush
exit 0
