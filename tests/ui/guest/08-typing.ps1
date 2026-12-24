# Runs inside the guest, in session 1. The two items of the acceptance
# checklist that every release measures, H-1 and H-2, with the build that ships
# and keys pressed on the virtual machine's keyboard (ADR 0100):
#
#   H-1  at a terminal prompt, C-h deletes one character and C-a goes to the
#        start of the line - the problem this project was started for
#   H-2  with the pointer's colour on, typing while the IME goes on and off
#        loses no key and does not stall
#
# H-1 is asked a second time with WinRemap gone: the prompt's own Ctrl+A
# selects the line instead, so the first answer is WinRemap's doing.
#
# H-2 is judged against the same typing without WinRemap, because how evenly
# keys arrive in a virtual machine is not WinRemap's to promise.
#
# ASCII only on purpose. PowerShell 5.1 reads a BOM-less UTF-8 script as CP932,
# so a Japanese literal here would arrive mangled.
#
# Host side: .\run-vm-ui-test.ps1 -Check 08-typing

$ErrorActionPreference = "Continue"
$exe = "C:\Test\winremap.exe"
$outPath = "C:\Test\08-typing.txt"

. "$PSScriptRoot\report.ps1"
trap { Stop-OnError $_ }

. "$PSScriptRoot\ui-helpers.ps1"
. "$PSScriptRoot\host-keys.ps1"

# --- H-1 -------------------------------------------------------------------

# Types at a real prompt and returns the line it took, from its own history.
function Get-PromptLine([string]$Sequence, [string]$Shot) {
    $history = "C:\Test\prompt-history.txt"
    Remove-Item $history -Force -ErrorAction SilentlyContinue
    $before = @(Get-Process powershell | ForEach-Object { $_.Id })
    Start-Process powershell.exe -ArgumentList '-NoProfile', '-NoExit', '-Command',
        "`$Host.UI.RawUI.WindowTitle = 'typing-prompt'; Set-PSReadLineOption -HistorySavePath $history"
    $window = $null
    for ($i = 0; $i -lt 30 -and -not $window; $i++) {
        Start-Sleep -Milliseconds 500
        foreach ($w in $root.FindAll($kids, $any)) { if ($w.Current.Name -like "*typing-prompt*") { $window = $w; break } }
    }
    if (-not $window) { Say "  no prompt appeared"; return "" }
    Say ("  the terminal's window class: " + $window.Current.ClassName)
    if (-not (Focus-Window $window)) { return "" }
    Start-Sleep -Seconds 1
    Send-HostKeys $Sequence
    Start-Sleep -Milliseconds 500
    if ($Shot) { Save-Shot $Shot $window }
    Send-HostKeys "Enter"
    Start-Sleep -Seconds 1
    Get-Process powershell | Where-Object { $before -notcontains $_.Id } | Stop-Process -Force -ErrorAction SilentlyContinue
    Start-Sleep -Seconds 1
    return "$(Get-Content $history -ErrorAction SilentlyContinue | Select-Object -First 1)"
}

$EDIT = "a b c Space d e f 100 +LCtrl 40 h 40 -LCtrl 100 +LCtrl 40 a 40 -LCtrl 100 x"

Start-App "C:\Test\manual-minimum.toml" "en" | Out-Null
Check "winremap-running" ([bool](Get-Process winremap -ErrorAction SilentlyContinue) -and -not (Get-AppWindows)) "the build that ships, no --accept-injected"
$line = Get-PromptLine $EDIT "C:\Test\typing-terminal.png"
Check "terminal-one-character-and-home" ($line -ceq "xabc de") "'$line'"

# Three taps and then one press that repeats twice, all under one Ctrl: six
# characters go, and no plain h slips in.
$line = Get-PromptLine "a b c d e f g h i j 100 +LCtrl 40 h h h +h 40 +h 40 +h 40 -h 40 -LCtrl 100" ""
Check "terminal-repeats-under-one-ctrl" ($line -ceq "abcd") "'$line'"

Get-Process winremap -ErrorAction SilentlyContinue | Stop-Process -Force -ErrorAction SilentlyContinue
Start-Sleep -Seconds 1
$line = Get-PromptLine $EDIT ""
Check "without-winremap-it-differs" ($line -and $line -cne "xabc de") "'$line'"

# --- H-2 -------------------------------------------------------------------

# A box that notes when each key arrives. Digits, because the IME leaves their
# order alone: what it does to them, the text at the end shows.
Add-Type -ReferencedAssemblies System.Windows.Forms, System.Drawing -TypeDefinition @'
using System;
using System.Collections.Generic;
using System.Diagnostics;
using System.Windows.Forms;
public class PaceBox : Form {
  public readonly TextBox Box = new TextBox();
  public readonly List<double> Arrivals = new List<double>();
  readonly Stopwatch clock = Stopwatch.StartNew();
  // Under the IME a key arrives as VK_PROCESSKEY; it arrived all the same.
  class Filter : IMessageFilter {
    public PaceBox Owner;
    public bool PreFilterMessage(ref Message m) {
      if (m.Msg == 0x0100) {
        int vk = (int)m.WParam, scan = ((int)(long)m.LParam >> 16) & 0xFF;
        if (scan >= 2 && scan <= 11) Owner.Arrivals.Add(Owner.clock.Elapsed.TotalMilliseconds);
      }
      return false;
    }
  }
  public PaceBox() {
    Text = "pace-box"; Width = 700; Height = 200; TopMost = true;
    Box.Dock = DockStyle.Fill; Box.Multiline = true; Box.ImeMode = ImeMode.NoControl;
    Controls.Add(Box);
    Application.AddMessageFilter(new Filter { Owner = this });
  }
}
'@

function Wait-Pumping([int]$Milliseconds) {
    $wait = [System.Diagnostics.Stopwatch]::StartNew()
    while ($wait.ElapsedMilliseconds -lt $Milliseconds) { [System.Windows.Forms.Application]::DoEvents(); Start-Sleep -Milliseconds 5 }
}

# The window's messages have to be pumped by the thread that made it, so the
# host is asked for the keys and the answer is awaited by hand.
function Measure-Typing([string]$Sequence, [string]$Shot) {
    $form = New-Object PaceBox
    $form.Show()
    Wait-Pumping 500
    # A click, because a script has no right to put its own window in front.
    # More than one, because the first can land before the window has settled.
    $middle = $form.Box.PointToScreen((New-Object System.Drawing.Point(($form.Box.Width / 2), ($form.Box.Height / 2))))
    foreach ($attempt in 1..5) {
        [Nat]::SetCursorPos($middle.X, $middle.Y) | Out-Null
        Wait-Pumping 200
        [Nat]::mouse_event(0x0002, 0, 0, 0, [IntPtr]::Zero)
        Wait-Pumping 80
        [Nat]::mouse_event(0x0004, 0, 0, 0, [IntPtr]::Zero)
        Wait-Pumping 1000
        if ($form.Box.Focused -and [Nat]::GetForegroundWindow() -eq $form.Handle) { break }
    }
    Say ("  the box has the keyboard: " + $form.Box.Focused + ", in front: " + ([Nat]::GetForegroundWindow() -eq $form.Handle))
    $clock = [System.Diagnostics.Stopwatch]::StartNew()
    $script:hostKeysAsked++
    & $vmtoolsd --cmd "info-set guestinfo.keys $script:hostKeysAsked $Sequence" | Out-Null
    $clock.Restart()
    # Long enough for the sequence and for the last key to arrive.
    while ($clock.ElapsedMilliseconds -lt 30000 -and $form.Arrivals.Count -lt $EXPECTED.Length) {
        [System.Windows.Forms.Application]::DoEvents(); Start-Sleep -Milliseconds 2
    }
    Wait-Pumping 1500
    if ($Shot) {
        $me = [System.Windows.Automation.AutomationElement]::FromHandle($form.Handle)
        Save-Shot $Shot $me
    }
    $gaps = @(for ($i = 1; $i -lt $form.Arrivals.Count; $i++) { $form.Arrivals[$i] - $form.Arrivals[$i - 1] })
    $sorted = @($gaps | Sort-Object)
    $result = @{
        Text = $form.Box.Text; Count = $form.Arrivals.Count
        Median = $(if ($sorted.Count) { $sorted[[int]($sorted.Count / 2)] } else { 0 })
        Worst = $(if ($sorted.Count) { $sorted[-1] } else { 0 })
    }
    $form.Close(); $form.Dispose()
    Say ("  {0} keys, median gap {1:n0} ms, longest {2:n0} ms, text '{3}'" -f $result.Count, $result.Median, $result.Worst, $result.Text)
    return $result
}

# Ten rounds of three digits without the IME and three with it, which Enter
# then commits. This guest has a US keyboard, where the IME is turned over by
# Alt and the key left of 1.
$rounds = 10
$EXPECTED = "123123" * $rounds
$typing = (@("1 2 3 +LAlt Grave -LAlt 60 1 2 3 Enter +LAlt Grave -LAlt 60") * $rounds) -join " "

# The first window a process shows takes its state from how the process was
# started, which here is hidden. This one takes that turn.
$first = New-Object System.Windows.Forms.Form
$first.Show(); Wait-Pumping 200; $first.Close(); $first.Dispose()

$plain = Measure-Typing $typing ""
Start-App "C:\Test\manual-minimum.toml" "en" | Out-Null
$ours = Measure-Typing $typing "C:\Test\typing-ime.png"

function Test-Digits([string]$text) {
    # Full-width when the IME was on; the same digits either way.
    return $text.Normalize([System.Text.NormalizationForm]::FormKC) -replace "\s", ""
}
Check "the-ime-was-turned-over" ($ours.Text -match "[\uFF10-\uFF19]" -and $ours.Text -match "[0-9]") "both widths of digit are in the text"
Check "no-key-is-lost" ((Test-Digits $ours.Text) -eq $EXPECTED) "$($ours.Count) of $($EXPECTED.Length) arrived, in order"
Check "typing-does-not-stall" ($plain.Count -eq $EXPECTED.Length -and $ours.Count -eq $EXPECTED.Length -and $ours.Worst -le $plain.Worst + 100) ("longest gap {0:n0} ms, {1:n0} ms without WinRemap" -f $ours.Worst, $plain.Worst)

Get-Process winremap -ErrorAction SilentlyContinue | Stop-Process -Force -ErrorAction SilentlyContinue
Complete-Report
