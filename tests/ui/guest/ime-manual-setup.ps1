# Runs inside the guest, in session 1. Not a check: it leaves the settings
# window open in edit mode, in Japanese, for a person to type into.
#
# Whether the Japanese IME works in the window's input fields is something
# only real typing shows: a script cannot stand in, because composition is
# driven by the IME from physical keystrokes (v2.0 plan G0 10.6, G5 15).
#
# Run it by name. The runner leaves the guest running afterwards (the check
# is marked LeaveRunning) instead of reverting it:
#
#     .\tests\ui\run-vm-ui-test.ps1 -Check 92-ime-manual
#
# The config is a copy, so saving from the window is harmless.
#
# ASCII only on purpose. PowerShell 5.1 reads a BOM-less UTF-8 script as CP932,
# so a Japanese literal here would arrive mangled.

$ErrorActionPreference = "Continue"
$exe = "C:\Test\winremap.exe"
$outPath = "C:\Test\92-ime-manual.txt"
$config = "C:\Test\ime-work.toml"

. "$PSScriptRoot\report.ps1"
trap { Stop-OnError $_ }

. "$PSScriptRoot\ui-helpers.ps1"

Copy-Item "C:\Test\personal-ja.toml" $config -Force

# The window's own words under --lang ja, spelled by code point.
$editLabel = [string][char]0x7DE8 + [char]0x96C6      # "Edit"
$saveLabel = [string][char]0x4FDD + [char]0x5B58      # "Save"

Start-App $config "ja" | Out-Null
Say ("winremap running: " + [bool](Get-Process winremap -ErrorAction SilentlyContinue))
Say ("settings opened: " + (Open-Settings))
$w = Get-WindowLike "WinRemap*"
Say ("settings window: " + $(if ($w) { "open" } else { "NOT OPEN" }))
Focus-Window $w | Out-Null
Start-Sleep -Seconds 1

$edit = Find-Named $w $editLabel
Say ("edit button found: " + [bool]$edit)
if ($edit) { Invoke-Element $edit | Out-Null }
Start-Sleep -Seconds 2
$w = Get-WindowLike "WinRemap*"
$entered = [bool](Find-Named $w $saveLabel)

# What the person will find on arriving, so a run that left the wrong thing
# on screen is seen from the host.
Save-Shot "C:\Test\ime-manual.png" $w

# The keyboard layouts the guest offers, by language tag: no Japanese entry
# means there is no IME to test with.
$langs = @(Get-WinUserLanguageList | ForEach-Object { $_.LanguageTag + " [" + ($_.InputMethodTips -join " ") + "]" })
Say ("input languages: " + ($langs -join ", "))
$hasJa = [bool]($langs | Where-Object { $_ -like "ja*" })

# WinRemap is left running on purpose.
Check "window-opened" $w ""
Check "edit-mode-entered" $entered ""
Check "japanese-input-available" $hasJa ""
Complete-Report
