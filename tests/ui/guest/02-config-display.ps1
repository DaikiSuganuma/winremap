# Runs inside the guest, in session 1. Check 02-config-display with the
# agent taken out of the loop: the settings window has to show the config that
# was actually loaded, and selecting a keymap has to show that keymap's rules.
#
# What the agent version asserted, and this one keeps:
#   - the folder above the file list reads "C:\Test"
#   - the combo box beside it is showing "minimal.toml"
#   - the navigation tree carries "General", "Keymaps" and "notepad"
#   - selecting "notepad" brings up "notepad.exe", "C-h" and "Back"
#
# The last one is the point of the whole check: those three strings are what
# minimal.toml says, so seeing them is what proves the window is reading the
# file rather than showing a shape.
#
# ASCII only on purpose. PowerShell 5.1 reads a BOM-less UTF-8 script as CP932,
# so a Japanese literal here would arrive mangled.

$ErrorActionPreference = "Continue"
$exe = "C:\Test\winremap.exe"
$outPath = "C:\Test\02-config-display.txt"

. "$PSScriptRoot\report.ps1"
trap { Stop-OnError $_ }

. "$PSScriptRoot\ui-helpers.ps1"
. "$PSScriptRoot\winapp-helpers.ps1"

Say ("winapp " + (W @("--version")).Text)
Say ("started " + (Get-Date -Format "yyyy-MM-dd HH:mm:ss"))

Say ""
Say "=== opening the settings window ==="
Start-App "C:\Test\minimal.toml" | Out-Null
Check "app-running" ([bool](Get-Process winremap -ErrorAction SilentlyContinue)) "winremap.exe is resident"
Check "settings-opens" (Open-Settings) "tray menu -> invoke 1003"
$settings = WinappWindow "winremap" "*ettings*"
Check "settings-window-listed" ([bool]$settings) $(if ($settings) { "'" + $settings.title + "'" } else { "not listed" })
if (-not $settings) { Flush; exit 1 }
$target = @("-w", "$($settings.hwnd)")

# =========================================================================
# which file is loaded
# =========================================================================
Say ""
Say "=== the loaded config ==="
$els = WinappElements $target
Say ("elements: " + $els.Count)

# The folder is a plain text element; the file name is the combo box's value,
# and a value is not a name - `inspect` does not carry it, so the combo is
# asked for its properties separately.
$folder = WinappFind $els "C:\Test"
Check "config-folder" ($folder.Count -ge 1) "$($folder.Count) element(s) named 'C:\Test'"

$combos = @($els | Where-Object { (WinappType $_) -match "(?i)combo" })
Say ("combo boxes: " + $combos.Count)
$comboValue = ""
foreach ($c in $combos) {
    # Dumped as well as read: which field carries the displayed text is
    # winapp's business, and a check that silently asserts against an always-
    # empty field passes for the wrong reason the day the field moves.
    $props = WinappProperties $c.selector $target
    if ($props) { foreach ($p in $props.PSObject.Properties) { Say ("  " + $c.selector + " ." + $p.Name + " = " + $p.Value) } }
    else { Say ("  " + $c.selector + " : get-property returned nothing") }
    $comboValue = WinappProperty $c.selector "Value" $target
    if ($comboValue) { break }
}
Check "config-file-name" ($comboValue -eq "minimal.toml") "the combo box is showing '$comboValue'"

# =========================================================================
# the navigation tree
# =========================================================================
Say ""
Say "=== navigation ==="
foreach ($name in @("General", "Keymaps", "notepad")) {
    $hit = WinappFind $els $name
    Check ("nav-" + $name.ToLower()) ($hit.Count -ge 1) "$($hit.Count) element(s) named '$name'"
}

# =========================================================================
# selecting a keymap shows its rules
# =========================================================================
Say ""
Say "=== selecting the 'notepad' keymap ==="
$how = WinappActivate "notepad" $target
Say ("activated by: " + $(if ($how) { $how } else { "NOTHING WORKED" }))
Check "keymap-selectable" ([bool]$how) "the tree item responded to invoke or to a click on its slug"

# The rule table appears in place of the placeholder, so waiting on one of its
# own strings is what says the transition finished - no fixed sleep.
$arrived = WinappWaitFor "notepad.exe" $target 8000
Check "rules-appear" $arrived "wait-for saw 'notepad.exe' after selecting the keymap"

$after = WinappElements $target
Say ("elements after selecting: " + $after.Count)
foreach ($e in $after) { Say ("  " + (WinappType $e) + " '" + (WinappName $e) + "' selector=" + $e.selector) }

# What minimal.toml says, read back off the screen.
foreach ($name in @("notepad.exe", "C-h", "Back")) {
    $hit = WinappFind $after $name
    Check ("rule-" + ($name -replace '[^A-Za-z]', '').ToLower()) ($hit.Count -ge 1) "$($hit.Count) element(s) named '$name'"
}

# The assertion has to be able to fail.
$absent = WinappFind $after "C-q"
Check "absent-rule" ($absent.Count -eq 0) "a rule the config does not contain matches $($absent.Count) elements"

# =========================================================================
# symbol keys: one spelling everywhere (v2.1 plan X5)
# =========================================================================
# 0xBD prints "-" on both the US and the JP keyboard; 0xBA does not, so its
# character is read off the input column and expected again in the output.
Say ""
Say "=== symbol keys ==="
Start-App "C:\Test\overlays.toml" "en" | Out-Null
Open-Settings | Out-Null
$w = Get-WindowLike "*ettings*"
$texts = @(Get-Texts $w)
foreach ($t in $texts) { Say ("  | " + $t) }
Check "symbols-play-key" ($texts -ccontains "C--") "the play key is written with the character on it"
$row = Find-Named $w "symbols"
if ($row) { Invoke-Element $row | Out-Null }
Start-Sleep -Seconds 2
$texts = @(Get-Texts (Get-WindowLike "*ettings*"))
foreach ($t in $texts) { Say ("  | " + $t) }
$face = $texts | Where-Object { $_ -match '^C-([^A-Za-z0-9.])$' } | ForEach-Object { $_.Substring(2) } | Select-Object -First 1
Check "symbols-input" $face "the input column shows 'C-$face'"
Check "symbols-output" ($texts -ccontains "S-$face") "the output says S-$face"
Check "symbols-macro" ($texts -ccontains ("C-$face " + [char]0x2192 + " S--")) "and so does the macro"
Check "symbols-no-alias" (-not ($texts -match "Oem")) "no layout-independent alias on the page"

Get-Process winremap -ErrorAction SilentlyContinue | Stop-Process -Force -ErrorAction SilentlyContinue
Complete-Report
