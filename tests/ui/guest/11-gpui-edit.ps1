# Runs inside the guest, in session 1. Check 11-gpui-edit: the gpui settings
# window's edit mode (v2.0 plan G3, ADR 0049).
#
# What it follows is the draft's whole life, with the file as the witness:
#
#   - Edit swaps the header to Save / Revert and shows the rule's reading
#   - a change made with a button and thrown away with Revert leaves the file
#     as it was
#   - the title bar's close button, with an unsaved change, asks first; Cancel
#     keeps the window and the draft, Close drops both and the app stays up
#   - a character typed into a box and a change made with a button both
#     arrive in the file on Save, and the window goes back to viewing
#
# The config is a copy made here, so the fixture it starts from is never the
# file that gets written.
#
# Not part of "all", for the reason 10-gpui-shell gives: this reads the gpui
# window, which a default build does not have until G4.
#
# ASCII only on purpose. PowerShell 5.1 reads a BOM-less UTF-8 script as CP932,
# so a Japanese literal here would arrive mangled.

$ErrorActionPreference = "Continue"
$exe = "C:\Test\winremap.exe"
$outPath = "C:\Test\11-gpui-edit.txt"
$config = "C:\Test\edit-work.toml"

$lines = New-Object System.Collections.Generic.List[string]
$checks = [ordered]@{}
$total = [System.Diagnostics.Stopwatch]::StartNew()
function Say([string]$s) { $lines.Add($s) }
function Check([string]$name, $Ok, [string]$detail) {
    $ok = if ($Ok -is [bool]) { $Ok } else { @($Ok | Where-Object { $_ }).Count -gt 0 }
    $checks[$name] = $ok
    Say ("CHECK {0,-28} {1}  {2}" -f $name, $(if ($ok) { "pass" } else { "FAIL" }), $detail)
}
function Flush { $lines | Set-Content $outPath -Encoding UTF8 }
trap { Say "EXCEPTION: $_"; Say $_.ScriptStackTrace; Flush; exit 1 }

. "$PSScriptRoot\ui-helpers.ps1"

$settings = "WinRemap*settings"
$editType = [System.Windows.Automation.ControlType]::Edit

function Alive { return [bool](Get-Process winremap -ErrorAction SilentlyContinue) }
function Window { return (Get-WindowLike $settings) }
function Has([string]$name) { return [bool](Find-Named (Window) $name) }
function Press([string]$name) {
    $e = Find-Named (Window) $name
    if (-not $e) { Say "  no element named '$name'"; return $false }
    Invoke-Element $e | Out-Null
    Start-Sleep -Milliseconds 700
    return $true
}
function File-Text { return [IO.File]::ReadAllText($config) }
# The keymap's page, where the boxes this check uses are.
function Show-Keymap([string]$name) {
    Focus-Window (Window) | Out-Null
    return (Press $name)
}

Say ("started " + (Get-Date -Format "yyyy-MM-dd HH:mm:ss"))
Copy-Item "C:\Test\uitest.toml" $config -Force
$before = File-Text

Say ""
Say "=== enter edit mode ==="
Start-App $config | Out-Null
Check "settings-opens" (Open-Settings) "tray menu -> invoke 1003"
Show-Keymap "notepad" | Out-Null
Check "edit-button" (Has "Edit") "the header offers Edit while viewing"
Press "Edit" | Out-Null
Check "save-and-revert" ((Has "Save") -and (Has "Revert") -and -not (Has "Edit")) "Edit gives way to Save and Revert"
$boxes = @((Window).FindAll($desc, (New-Object System.Windows.Automation.PropertyCondition([System.Windows.Automation.AutomationElement]::ControlTypeProperty, $editType))))
Check "boxes-present" ($boxes.Count -ge 4) ("$($boxes.Count) text boxes: name, application, rule input, rule output")
$reading = @(Get-Texts (Window) | Where-Object { $_ -like "* Ctrl + h" })
Check "rule-reading" ($reading.Count -eq 1) "the rule's input is read back under its box"

Say ""
Say "=== revert ==="
Press "Target all applications" | Out-Null
Check "all-apps-hides-buttons" (-not (Has "Target all applications") -and (Has "Excluded applications")) "with * on the list the add buttons go and the exclusions appear"
Press "Revert" | Out-Null
Check "revert-leaves-edit" ((Has "Edit") -and -not (Has "Save")) "Revert goes back to viewing"
Check "revert-keeps-file" ((File-Text) -eq $before) "the file is what it was"

Say ""
Say "=== close with an unsaved draft ==="
Press "Edit" | Out-Null
Press "Add rule" | Out-Null
Close-WindowLike $settings | Out-Null
Check "close-asks" ([bool](Window) -and (Has "Close without saving?")) "the window stays and the footer asks"
Press "Cancel" | Out-Null
Check "cancel-keeps-draft" ([bool](Window) -and (Has "Save") -and -not (Has "Close without saving?")) "Cancel keeps the window in edit mode"
Close-WindowLike $settings | Out-Null
Press "Close" | Out-Null
Start-Sleep -Seconds 1
Check "discard-closes" ((Count-WindowsLike $settings) -eq 0) "Close drops the draft and the window"
Check "discard-keeps-app" (Alive) "winremap is still running"
Check "discard-keeps-file" ((File-Text) -eq $before) "the file is what it was"

Say ""
Say "=== the draft's other controls ==="
function Count-Type($type) {
    $c = New-Object System.Windows.Automation.PropertyCondition([System.Windows.Automation.AutomationElement]::ControlTypeProperty, $type)
    return @((Window).FindAll($desc, $c)).Count
}
function Boxes {
    $c = New-Object System.Windows.Automation.PropertyCondition([System.Windows.Automation.AutomationElement]::ControlTypeProperty, $editType)
    return @((Window).FindAll($desc, $c))
}
$treeType = [System.Windows.Automation.ControlType]::TreeItem
Open-Settings | Out-Null
Show-Keymap "notepad" | Out-Null
Press "Edit" | Out-Null
$rows = Count-Type $treeType
Press "Add keymap" | Out-Null
Check "keymap-added" ((Count-Type $treeType) -eq ($rows + 1)) "Add keymap puts one more row in the tree"
Press "Delete keymap" | Out-Null
Check "keymap-deleted" ((Count-Type $treeType) -eq $rows) "Delete keymap takes the selected one out again"

# Nothing is brought to the front during the countdown, so the app in front
# is winremap itself - not a useful entry, but a new row all the same.
$had = (Boxes).Count
Press "Capture the foreground app" | Out-Null
Start-Sleep -Seconds 5
Check "capture-adds-row" ((Boxes).Count -eq ($had + 1)) ("boxes: $had before, $((Boxes).Count) after the countdown")

# The rule's input box: name, the two applications, then this one.
$boxes = Boxes
if ($boxes.Count -ge 4) {
    Focus-Window (Window) | Out-Null
    Click-Element $boxes[3]
    [Nat]::Key(0x23)
    [Nat]::Key(0x32)
    Start-Sleep -Seconds 1
}
$warn = [string][char]0x26A0
$warned = @(Get-Texts (Window) | Where-Object { $_.StartsWith($warn) })
Check "bad-notation-warned" ($warned.Count -ge 1) ("C-h2 is not a key: " + ($warned.Count) + " warning line(s)")
Press "Save" | Out-Null
Start-Sleep -Seconds 1
Check "bad-save-refused" ((Has "Save") -and ((File-Text) -eq $before)) "saving a draft that does not parse keeps edit mode and the file"
Press "Revert" | Out-Null

Say ""
Say "=== the file changed underneath ==="
Press "Edit" | Out-Null
Press "Target all applications" | Out-Null
Add-Content $config "# touched from outside"
Press "Save" | Out-Null
Start-Sleep -Seconds 1
Check "outside-change-asks" ((Has "Overwrite") -and (Has "Re-read (discard edits)")) "Save does not overwrite an outside edit silently"
Press "Re-read (discard edits)" | Out-Null
Check "reread-restarts-draft" ((Has "Save") -and -not (Has "Overwrite") -and (Has "Target all applications")) "Re-read starts the draft again from the file"
Check "outside-change-kept" ((File-Text) -match 'touched from outside') "the outside edit is still in the file"
Press "Revert" | Out-Null

Say ""
Say "=== a slider ==="
Press "General" | Out-Null
Press "Edit" | Out-Null
$sliderType = [System.Windows.Automation.ControlType]::Slider
$c = New-Object System.Windows.Automation.PropertyCondition([System.Windows.Automation.AutomationElement]::ControlTypeProperty, $sliderType)
$sliders = @((Window).FindAll($desc, $c))
Check "slider-present" ($sliders.Count -ge 1) ("$($sliders.Count) slider(s) on the general page")
if ($sliders.Count) {
    # A click in the middle of the track: about half of the range.
    Focus-Window (Window) | Out-Null
    Click-Element $sliders[0]
}
Press "Save" | Out-Null
Start-Sleep -Seconds 2
$delay = [regex]::Match((File-Text), 'delay_ms\s*=\s*(\d+)')
Check "slider-saved" ($delay.Success -and [int]$delay.Groups[1].Value -gt 0) ("the file says: " + $delay.Value)

Say ""
Say "=== type, then save ==="
Check "settings-reopens" (Open-Settings) "tray menu -> invoke 1003"
Show-Keymap "notepad" | Out-Null
Check "reopened-viewing" ((Has "Edit") -and -not (Has "Save")) "the discarded draft is not carried into the next opening"
Press "Edit" | Out-Null
$boxes = @((Window).FindAll($desc, (New-Object System.Windows.Automation.PropertyCondition([System.Windows.Automation.AutomationElement]::ControlTypeProperty, $editType))))
if ($boxes.Count) {
    # The first box is the keymap's name. End, then one digit: the name the
    # file should end up with is "notepad2".
    Focus-Window (Window) | Out-Null
    Click-Element $boxes[0]
    [Nat]::Key(0x23)
    [Nat]::Key(0x32)
    Start-Sleep -Seconds 1
}
Check "typing-reaches-tree" (Has "notepad2") "the tree's label follows the name box"
Press "Target all applications" | Out-Null
Press "Save" | Out-Null
Start-Sleep -Seconds 2
$after = File-Text
Say "--- file after save ---"
foreach ($l in ($after -split "`n")) { Say ("  | " + $l.TrimEnd()) }
Check "save-leaves-edit" ((Has "Edit") -and -not (Has "Save")) "a successful save goes back to viewing"
Check "save-writes-name" ($after -match 'name\s*=\s*"notepad2"') "the typed name is in the file"
Check "save-writes-apps" ($after -match 'application\s*=\s*\[\s*"\*"\s*\]') "the application list is * in the file"
Check "save-keeps-rule" ($after -match '"C-h"\s*=\s*"x"') "the rule nobody touched is still there"
Check "save-keeps-comments" ($after -match 'Not an example for users') "the file's comments survive the save"
Check "view-shows-saved" (Has "notepad2") "the viewer shows the reloaded config"

Say ""
Say ("=== wall clock: {0:mm\:ss} ===" -f $total.Elapsed)
Get-Process winremap -ErrorAction SilentlyContinue | Stop-Process -Force -ErrorAction SilentlyContinue
$failed = @($checks.Keys | Where-Object { -not $checks[$_] })
Say ""
Say ("RESULT: {0} of {1} checks passed" -f ($checks.Count - $failed.Count), $checks.Count)
if ($failed.Count) { Say ("FAILED: " + ($failed -join ', ')) }
Flush
exit $(if ($failed.Count) { 1 } else { 0 })
