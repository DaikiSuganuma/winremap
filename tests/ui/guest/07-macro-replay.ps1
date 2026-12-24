# Runs inside the guest, in session 1. A recorded macro is replayed into
# Notepad while modifier keys are pressed, held and released on top of it: the
# digits must arrive as digits, and no modifier may stay down (ADR 0099).
#
# The library's tests cover the order of the keys against a pretend keyboard.
# This covers the half they cannot: the hook, SendInput and GetAsyncKeyState
# agreeing with each other about a real application.
#
# The keys are pressed on the virtual machine's keyboard by the host, so this
# is X-1 against the build that ships (ADR 0100).
#
# ASCII only on purpose. PowerShell 5.1 reads a BOM-less UTF-8 script as CP932,
# so a Japanese literal here would arrive mangled.
#
# Host side: .\run-vm-ui-test.ps1 -Check 07-macro-replay

$ErrorActionPreference = "Continue"
$exe = "C:\Test\winremap.exe"
$outPath = "C:\Test\07-macro-replay.txt"

. "$PSScriptRoot\report.ps1"
trap { Stop-OnError $_ }

. "$PSScriptRoot\ui-helpers.ps1"
. "$PSScriptRoot\host-keys.ps1"

Add-Type -TypeDefinition @'
using System;
using System.Runtime.InteropServices;
public class Kb {
  [DllImport("user32.dll")] static extern short GetAsyncKeyState(int vk);
  public static bool IsDown(int vk) { return GetAsyncKeyState(vk) < 0; }
}
'@

$DIGITS = "12345678901234567890"

function Get-PadText {
    foreach ($e in $pad.FindAll($desc, $any)) {
        if ("$($e.Current.ControlType.ProgrammaticName)" -notmatch "Document|Edit") { continue }
        # An empty one is skipped: Notepad has more than one such element.
        try {
            $v = [string]$e.GetCurrentPattern([System.Windows.Automation.ValuePattern]::Pattern).Current.Value
            if ($v) { return $v.Trim() }
        }
        catch { Say ("  cannot read '" + $e.Current.Name + "': $_") }
    }
    return ""
}

function Clear-Pad {
    Send-HostKeys "+LCtrl 40 a 40 -LCtrl 100 Delete"
    Start-Sleep -Milliseconds 500
}

# Every modifier, either side. Empty means the keyboard is at rest.
function Get-ModifiersDown {
    $down = @()
    foreach ($vk in 0xA0..0xA5 + 0x5B, 0x5C) { if ([Kb]::IsDown($vk)) { $down += ("{0:X2}" -f $vk) } }
    return ($down -join " ")
}

# Replays into an empty document, pressing $During some 80 ms in, and returns
# the text once the replay has had time to finish.
function Get-Replayed([string]$During) {
    Clear-Pad
    Send-HostKeys "+F10 40 -F10 40 $During"
    Start-Sleep -Milliseconds 1500
    return Get-PadText
}

Start-App "C:\Test\macro-replay.toml" "en" | Out-Null
# A config with a mistake in it leaves a dialog and no remapper.
Check "winremap-running" ([bool](Get-Process winremap -ErrorAction SilentlyContinue) -and -not (Get-AppWindows)) "started, and nothing to complain about"
Start-Process notepad.exe
Start-Sleep -Seconds 5
$pad = $null
foreach ($w in $root.FindAll($kids, $any)) { if ($w.Current.ClassName -eq "Notepad") { $pad = $w; break } }
Check "notepad-takes-the-keys" ([bool]$pad -and (Focus-Window $pad)) "the keys go to another application"
if (-not $pad) { Complete-Report }
Start-Sleep -Seconds 1

Send-HostKeys ("+LShift 40 F10 40 -LShift 250 " + ($DIGITS.ToCharArray() -join " ") + " 250 +LShift 40 F10 40 -LShift")
Start-Sleep -Milliseconds 500
$t = Get-PadText
Save-Shot "C:\Test\macro-replay.png" $pad
Check "the-digits-are-typed" ($t -eq $DIGITS) "'$t'"
if ($t -ne $DIGITS) {
    foreach ($e in $pad.FindAll($desc, $any)) { Say ("  " + $e.Current.ControlType.ProgrammaticName + " '" + $e.Current.Name + "'") }
}

$t = Get-Replayed ""
Check "undisturbed-replay" ($t -eq $DIGITS) "'$t'"

foreach ($m in @(@("ctrl", 0xA2, "LCtrl"), @("shift", 0xA0, "LShift"))) {
    $name = $m[0]; $vk = $m[1]; $key = $m[2]

    $t = Get-Replayed "+$key 80 -$key"
    $left = Get-ModifiersDown
    Check "$name-tapped-midway" ($t -eq $DIGITS) "'$t'"
    Check "$name-tapped-is-up-after" (-not $left) "still down: '$left'"

    $t = Get-Replayed "+$key"
    $held = [Kb]::IsDown($vk)
    Send-HostKeys "-$key"
    Start-Sleep -Milliseconds 300
    $left = Get-ModifiersDown
    Check "$name-held-to-the-end" ($t -eq $DIGITS) "'$t'"
    Check "$name-held-still-works-after" $held "the user's own key is given back"
    Check "$name-released-is-up-after" (-not $left) "still down: '$left'"

    # Down before the replay starts, let go in the middle of it.
    Clear-Pad
    Send-HostKeys "+F10 -F10 +$key 120 -$key"
    Start-Sleep -Milliseconds 1500
    $t = Get-PadText
    $left = Get-ModifiersDown
    Check "$name-let-go-midway" ($t -eq $DIGITS) "'$t'"
    Check "$name-let-go-is-up-after" (-not $left) "still down: '$left'"
}

# The same press at a dozen different moments. Whether a key is lost depends on
# where in the hook the press is when the next digit goes out: before v2.1 was
# finished, one replay in seven came back a digit short.
$short = @()
foreach ($round in 0..11) {
    $wait = 10 + 13 * $round
    $press = if ($round % 2) { "+LCtrl 40 h 40 -LCtrl" } else { "+LCtrl 80 -LCtrl" }
    $t = Get-Replayed "$wait $press"
    if (($t -replace "x", "") -ne $DIGITS) { $short += "'$t' at $wait ms" }
}
Check "no-digit-is-lost-at-any-moment" ($short.Count -eq 0) "$($short.Count) of 12 replays came back wrong $($short -join ', ')"

# A remap on top of a replay: its x lands somewhere among the digits, and
# nothing is deleted or selected.
$t = Get-Replayed "+LCtrl 40 h 40 -LCtrl"
Check "a-remap-midway-keeps-the-digits" (($t -replace "x", "") -eq $DIGITS -and $t -match "x") "'$t'"

Clear-Pad
Send-HostKeys "a b c"
Start-Sleep -Milliseconds 500
$t = Get-PadText
Check "typing-afterwards-is-plain" ($t -ceq "abc") "'$t'"

Get-Process notepad, winremap -ErrorAction SilentlyContinue | Stop-Process -Force -ErrorAction SilentlyContinue
Complete-Report
