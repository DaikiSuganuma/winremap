# Runs inside the guest, in session 1. Which file the next start opens, and
# whether a start from a terminal outlives the terminal (F-1 to F-4 and H-10 of
# the v1.0 checklist):
#
#   F-1  the file chosen in the settings window is the one the next start opens
#   F-2  --config is for that one start and does not change the choice
#   F-3  a chosen file that is gone falls back to config.toml
#   F-4  the tray menu names the file in effect, and keeps naming the old one
#        when the new one does not load
#   H-10 closing the terminal it was started from leaves it running
#
# The count in the tray icon's tooltip says which file is in effect: the two
# files hold a different number of keymaps.
#
# The keys are pressed on the virtual machine's keyboard (ADR 0100).
#
# ASCII only on purpose. PowerShell 5.1 reads a BOM-less UTF-8 script as CP932,
# so a Japanese literal here would arrive mangled.
#
# Host side: .\run-vm-ui-test.ps1 -Check 13-config-files

$ErrorActionPreference = "Continue"
$exe = "C:\Test\winremap.exe"
$outPath = "C:\Test\13-config-files.txt"

. "$PSScriptRoot\report.ps1"
trap { Stop-OnError $_ }

. "$PSScriptRoot\ui-helpers.ps1"
. "$PSScriptRoot\winapp-helpers.ps1"
. "$PSScriptRoot\host-keys.ps1"

$folder = "$env:APPDATA\winremap"
$memory = "$folder\last-config.txt"
$many = @(Select-String -Path "C:\Test\personal-ja.toml" -Pattern '^\[\[keymap\]\]').Count

New-Item -ItemType Directory -Force $folder | Out-Null
Copy-Item "C:\Test\minimal.toml" "$folder\config.toml" -Force
Copy-Item "C:\Test\personal-ja.toml" "$folder\second.toml" -Force
Copy-Item "C:\Test\broken.toml" "$folder\zz-broken.toml" -Force
Remove-Item $memory -Force -ErrorAction SilentlyContinue

function Stop-Ours {
    Get-Process winremap -ErrorAction SilentlyContinue | Stop-Process -Force -ErrorAction SilentlyContinue
    Start-Sleep -Seconds 2
}
function Start-Plain([string[]]$Extra = @()) {
    Stop-Ours
    Start-Process $exe -ArgumentList (@("--lang", "en") + $Extra)
    Start-Sleep -Seconds 6
}
function Get-Tip { $i = Find-Icon; if ($i) { return [string]$i.Current.Name } else { return "" } }
# The shell's name for the icon runs its first tooltip and the present one
# together (see 03-tray-actions.ps1), so the last count is the one that holds.
# It changes in the shell's own time, so it is waited for.
function Get-Count([int]$Expected) {
    $n = -1
    foreach ($i in 1..15) {
        $all = [regex]::Matches((Get-Tip), '(\d+) keymap')
        $n = if ($all.Count) { [int]$all[$all.Count - 1].Groups[1].Value } else { -1 }
        if ($n -eq $Expected) { break }
        Start-Sleep -Seconds 1
    }
    return $n
}

# Everything the tray menu says, as one string.
function Get-MenuText {
    $h = Open-TrayMenu
    if ($h -eq [IntPtr]::Zero) { return "" }
    $names = @(foreach ($e in (WinappElements @("-w", "$([int64]$h)"))) { WinappName $e }) | Where-Object { $_ }
    [Nat]::Key(0x1B)
    return ($names -join " | ")
}

# Picks the nth file of the settings window's dropdown, from the keyboard.
function Select-File([int]$Nth) {
    if (-not (Get-WindowLike "*ettings*")) { Open-Settings | Out-Null }
    $w = Get-WindowLike "*ettings*"
    if (-not (Focus-Window $w)) { return }
    $combo = $w.FindFirst($desc, (New-Object System.Windows.Automation.PropertyCondition(
                [System.Windows.Automation.AutomationElement]::ControlTypeProperty,
                [System.Windows.Automation.ControlType]::ComboBox)))
    if (-not $combo) { Say "  no dropdown in the settings window"; return }
    Click-Element $combo
    Send-HostKeys ((@("Down 100") * $Nth) -join " ")
    Save-Shot "C:\Test\config-files-menu.png" $w
    Send-HostKeys "Enter"
    Start-Sleep -Seconds 3
}

Start-Plain
$n = Get-Count 1
Check "starts-with-config-toml" ($n -eq 1) "$n keymap(s), '$(Get-Tip)'"

Select-File 2
$n = Get-Count $many
$menu = Get-MenuText
Check "switched-in-the-window" ($n -eq $many) "$n keymap(s) of $many"
Check "menu-names-the-new-file" ($menu -match "second\.toml") "'$menu'"

Select-File 3
$menu = Get-MenuText
Check "a-broken-file-keeps-the-old-name" ($menu -match "second\.toml" -and $menu -notmatch "zz-broken") "'$menu'"
# The broken one is the choice now, and a start on it stops with a message
# rather than quietly opening another (ADR 0077), so choose the good one again.
Select-File 2

Start-Plain
$n = Get-Count $many
$remembered = "$(Get-Content $memory -ErrorAction SilentlyContinue)"
Say "  last-config.txt: '$remembered'"
Check "next-start-opens-the-chosen-file" ($n -eq $many) "$n keymap(s)"

Start-Plain @("--config", "$folder\config.toml")
$n = Get-Count 1
Check "config-argument-wins" ($n -eq 1) "$n keymap(s)"
Start-Plain
$n = Get-Count $many
Check "and-is-not-remembered" ($n -eq $many) "$n keymap(s)"

Remove-Item "$folder\second.toml" -Force
Start-Plain
$n = Get-Count 1
Check "a-missing-file-falls-back" ($n -eq 1) "$n keymap(s), '$(Get-Tip)'"

# --- H-10 ------------------------------------------------------------------
Stop-Ours
$terminal = Start-Process cmd.exe -ArgumentList "/k $exe --lang en --config $folder\config.toml" -PassThru
Start-Sleep -Seconds 6
Stop-Process -Id $terminal.Id -Force
Start-Sleep -Seconds 2
Check "outlives-its-terminal" ([bool](Get-Process winremap -ErrorAction SilentlyContinue)) "the terminal is gone"

Start-Process notepad.exe
Start-Sleep -Seconds 5
$pad = $null
foreach ($w in $root.FindAll($kids, $any)) { if ($w.Current.ClassName -eq "Notepad") { $pad = $w; break } }
if (Focus-Window $pad) {
    Send-HostKeys "a b c 100 +LCtrl 40 h 40 -LCtrl"
    Start-Sleep -Seconds 1
}
$text = ""
foreach ($e in $pad.FindAll($desc, $any)) {
    if ("$($e.Current.ControlType.ProgrammaticName)" -notmatch "Document|Edit") { continue }
    try { $v = [string]$e.GetCurrentPattern([System.Windows.Automation.ValuePattern]::Pattern).Current.Value; if ($v) { $text = $v.Trim(); break } }
    catch { Say "  cannot read a text element: $_" }
}
Check "and-still-remaps" ($text -ceq "ab") "'$text'"

Get-Process notepad, winremap -ErrorAction SilentlyContinue | Stop-Process -Force -ErrorAction SilentlyContinue
Complete-Report
