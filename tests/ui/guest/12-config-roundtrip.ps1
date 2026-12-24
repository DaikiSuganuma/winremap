# Runs inside the guest, in session 1. Saving from the settings window must
# leave everything alone that the user did not change: a save with no edit, and
# a keymap moved down and back up, both have to give back the same bytes
# (R-2 of the acceptance checklists).
#
# The second keymap, not the first: the comments above the first one stay at
# the top of the file whichever keymap is there (ADR 0054), so moving that one
# away and back hands it the next one's comments. Known, and not what this
# looks for (v2.1 plan, X10).
#
# The file is a copy of examples/personal-ja.toml - comments, blank lines and
# Japanese text included, which is what a rewrite would disturb first.
#
# ASCII only on purpose. PowerShell 5.1 reads a BOM-less UTF-8 script as CP932,
# so a Japanese literal here would arrive mangled.
#
# Host side: .\run-vm-ui-test.ps1 -Check 12-config-roundtrip

$ErrorActionPreference = "Continue"
$exe = "C:\Test\winremap.exe"
$outPath = "C:\Test\12-config-roundtrip.txt"
$config = "C:\Test\roundtrip.toml"

. "$PSScriptRoot\report.ps1"
trap { Stop-OnError $_ }

. "$PSScriptRoot\ui-helpers.ps1"

$settings = "WinRemap*settings"
function Has([string]$name) { return [bool](Find-Named (Get-WindowLike $settings) $name) }
function Press([string]$name) {
    $e = Find-Named (Get-WindowLike $settings) $name
    if (-not $e) { Say "  no element named '$name'"; return $false }
    Invoke-Element $e | Out-Null
    Start-Sleep -Milliseconds 700
    return $true
}
function Get-Hash { return (Get-FileHash $config -Algorithm SHA256).Hash }
# The keymaps' names in file order.
function Get-Order {
    $text = [IO.File]::ReadAllText($config)
    return @([regex]::Matches($text, '(?m)^name\s*=\s*"([^"]+)"') | ForEach-Object { $_.Groups[1].Value })
}

Copy-Item "C:\Test\personal-ja.toml" $config -Force
$before = Get-Hash
$order = Get-Order
Say ("keymaps: " + ($order -join ", "))
$mover = $order[1]

Start-App $config | Out-Null
Check "settings-opens" (Open-Settings) "tray menu -> invoke 1003"
Focus-Window (Get-WindowLike $settings) | Out-Null

Press "Edit" | Out-Null
Check "save-offered" (Has "Save") "in edit mode"
Press "Save" | Out-Null
Start-Sleep -Seconds 1
Check "untouched-save-leaves-edit" ((Has "Edit") -and -not (Has "Save")) "the save was accepted"
Check "untouched-save-same-bytes" ((Get-Hash) -eq $before) "nothing was edited, so nothing changes"

Press $mover | Out-Null
Press "Edit" | Out-Null
Press "Move down" | Out-Null
Press "Save" | Out-Null
Start-Sleep -Seconds 1
$moved = Get-Order
# Without this, a button that does nothing would pass the check below.
Check "move-down-saved" ($order.Count -ge 3 -and $moved[2] -eq $mover -and $moved[1] -eq $order[2]) ($moved -join ", ")

Press $mover | Out-Null
Press "Edit" | Out-Null
Press "Move up" | Out-Null
Press "Save" | Out-Null
Start-Sleep -Seconds 1
Check "moved-back" (((Get-Order) -join "|") -eq ($order -join "|")) ((Get-Order) -join ", ")
Check "round-trip-same-bytes" ((Get-Hash) -eq $before) "down and up again gives back the file"

Get-Process winremap -ErrorAction SilentlyContinue | Stop-Process -Force -ErrorAction SilentlyContinue
Complete-Report
