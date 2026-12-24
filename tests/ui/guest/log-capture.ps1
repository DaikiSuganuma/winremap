# Runs inside the guest, in session 1. Not a check of its own: it presses a
# fixed sequence with --debug on and leaves the log, so that the lines of two
# releases can be compared (R-1 of the acceptance checklists).
#
# The sequence and the config are the checklist's: one pass over every rule of
# manual-minimum.toml, a recording and its replay. Run by name, with -ExePath
# for the older build. Needs the test-inject build.
#
# ASCII only on purpose. PowerShell 5.1 reads a BOM-less UTF-8 script as CP932,
# so a Japanese literal here would arrive mangled.

$ErrorActionPreference = "Continue"
$exe = "C:\Test\winremap.exe"
$outPath = "C:\Test\95-log-capture.txt"
$log = "C:\Test\log-capture.log"

. "$PSScriptRoot\report.ps1"
trap { Stop-OnError $_ }

. "$PSScriptRoot\ui-helpers.ps1"

$CTRL = 0xA2; $SHIFT = 0xA0; $F10 = 0x79

# Notepad first: what is in front when the log starts is then the same in
# every run.
Start-Process notepad.exe
Start-Sleep -Seconds 5
$pad = $null
foreach ($w in $root.FindAll($kids, $any)) { if ($w.Current.ClassName -eq "Notepad") { $pad = $w; break } }
Check "notepad-in-front" ([bool]$pad -and (Focus-Window $pad)) ""
if (-not $pad) { Complete-Report }

Start-Process $exe -ArgumentList '--config', 'C:\Test\manual-minimum.toml', '--lang', 'en', '--debug', '--accept-injected' `
    -NoNewWindow -RedirectStandardOutput $log
Start-Sleep -Seconds 6
Check "winremap-running" ([bool](Get-Process winremap -ErrorAction SilentlyContinue)) ""
Focus-Window $pad | Out-Null
Start-Sleep -Seconds 1

foreach ($vk in 0x41, 0x42, 0x43) { [Nat]::Key([byte]$vk) }   # abc
[Nat]::Chord($CTRL, 0x48)                                    # C-h: Back
[Nat]::Chord($CTRL, 0x41)                                    # C-a: Home
[Nat]::Chord($SHIFT, $F10)                                   # record
[Nat]::Chord($CTRL, 0x41)
[Nat]::Chord($CTRL, 0x41)
[Nat]::Chord($SHIFT, $F10)                                   # stop
[Nat]::Key(0x23)                                             # End
[Nat]::Key($F10)                                             # replay
Start-Sleep -Seconds 1
# C-Space twice, held for longer than the 50 ms after which the indicator's
# thread writes its own lines: let go at about the same moment, the two swap
# places from run to run.
foreach ($i in 1..2) {
    [Nat]::keybd_event($CTRL, 0, 0, [IntPtr]::Zero)
    Start-Sleep -Milliseconds 60
    [Nat]::keybd_event(0x20, 0, 0, [IntPtr]::Zero)
    Start-Sleep -Milliseconds 300
    [Nat]::keybd_event(0x20, 0, 2, [IntPtr]::Zero)
    Start-Sleep -Milliseconds 60
    [Nat]::keybd_event($CTRL, 0, 2, [IntPtr]::Zero)
    Start-Sleep -Seconds 1
}

# WinRemap first: closing Notepad while it runs adds a line about whatever
# comes to the front.
Get-Process winremap -ErrorAction SilentlyContinue | Stop-Process -Force -ErrorAction SilentlyContinue
Get-Process notepad -ErrorAction SilentlyContinue | Stop-Process -Force -ErrorAction SilentlyContinue
Start-Sleep -Seconds 1
$lines = @(Get-Content $log -Encoding UTF8)
Check "log-written" ($lines.Count -gt 20) "$($lines.Count) lines"
Complete-Report
