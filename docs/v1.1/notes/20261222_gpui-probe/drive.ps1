# Drives gpui-probe.exe and reports what an outside observer (UI Automation,
# the window list, the process counters) can see.
param(
    [Parameter(Mandatory)] [string] $Step,
    [string] $Arg
)
$ErrorActionPreference = 'Stop'
$dir = $PSScriptRoot
$exe = Join-Path $dir 'target\release\gpui-probe.exe'

Add-Type -AssemblyName UIAutomationClient, UIAutomationTypes, System.Drawing
Add-Type @'
using System;
using System.Collections.Generic;
using System.Runtime.InteropServices;
using System.Text;
public static class W {
    public delegate bool EnumProc(IntPtr h, IntPtr l);
    [DllImport("user32.dll")] public static extern bool EnumWindows(EnumProc p, IntPtr l);
    [DllImport("user32.dll")] public static extern uint GetWindowThreadProcessId(IntPtr h, out uint pid);
    [DllImport("user32.dll")] public static extern bool IsWindowVisible(IntPtr h);
    [DllImport("user32.dll", CharSet=CharSet.Unicode)] public static extern int GetWindowTextW(IntPtr h, StringBuilder s, int n);
    [DllImport("user32.dll", CharSet=CharSet.Unicode)] public static extern int GetClassNameW(IntPtr h, StringBuilder s, int n);
    [DllImport("user32.dll")] public static extern bool PostMessageW(IntPtr h, uint m, IntPtr w, IntPtr l);
    [DllImport("user32.dll")] public static extern IntPtr SendMessageW(IntPtr h, uint m, IntPtr w, IntPtr l);
    [DllImport("user32.dll")] public static extern bool GetWindowRect(IntPtr h, out RECT r);
    [DllImport("user32.dll")] public static extern bool SetForegroundWindow(IntPtr h);
    [DllImport("user32.dll")] public static extern int GetWindowLongW(IntPtr h, int i);
    [DllImport("user32.dll")] public static extern uint GetDpiForWindow(IntPtr h);
    [DllImport("user32.dll")] public static extern bool PrintWindow(IntPtr h, IntPtr dc, uint flags);
    [DllImport("user32.dll")] public static extern bool SetProcessDpiAwarenessContext(IntPtr c);
    [StructLayout(LayoutKind.Sequential)] public struct RECT { public int L, T, R, B; }
    public static List<string> List(uint pid) {
        var o = new List<string>();
        EnumWindows((h, l) => {
            uint p; uint tid = GetWindowThreadProcessId(h, out p);
            if (p == pid) {
                var t = new StringBuilder(256); GetWindowTextW(h, t, 256);
                var c = new StringBuilder(256); GetClassNameW(h, c, 256);
                o.Add(h.ToInt64() + "|" + tid + "|" + (IsWindowVisible(h) ? "visible" : "hidden") + "|" + c + "|" + t);
            }
            return true;
        }, IntPtr.Zero);
        return o;
    }
}
'@
[void][W]::SetProcessDpiAwarenessContext([IntPtr](-4))

function Get-Probe { Get-Process gpui-probe -ErrorAction SilentlyContinue | Select-Object -First 1 }
function Send-Cmd($c) { Set-Content -Path (Join-Path $dir 'cmd.txt') -Value $c -Encoding ascii -NoNewline; Start-Sleep -Milliseconds 400 }
function Get-Wins {
    $p = Get-Probe; if (-not $p) { return @() }
    [W]::List([uint32]$p.Id) | ForEach-Object {
        $a = $_ -split '\|', 5
        [pscustomobject]@{ Hwnd = [IntPtr][int64]$a[0]; Tid = $a[1]; Vis = $a[2]; Class = $a[3]; Title = $a[4] }
    }
}
function Find-Win($title) { Get-Wins | Where-Object { $_.Vis -eq 'visible' -and $_.Title -like "*$title*" } | Select-Object -First 1 }
function Dump-Uia($el, $depth = 0, $max = 7) {
    $c = $el.Current
    $pats = ($el.GetSupportedPatterns() | ForEach-Object { $_.ProgrammaticName -replace 'PatternIdentifiers.Pattern', '' }) -join ','
    '{0}{1} name="{2}" id="{3}" [{4}]' -f ('  ' * $depth), ($c.ControlType.ProgrammaticName -replace 'ControlType.', ''), $c.Name, $c.AutomationId, $pats
    if ($depth -ge $max) { return }
    $kids = $el.FindAll([System.Windows.Automation.TreeScope]::Children, [System.Windows.Automation.Condition]::TrueCondition)
    $n = 0
    foreach ($k in $kids) { $n++; if ($n -gt 14) { ('  ' * ($depth + 1)) + "... ($($kids.Count) children)"; break }; Dump-Uia $k ($depth + 1) $max }
}

switch ($Step) {
    'start' {
        Get-Process gpui-probe -ErrorAction SilentlyContinue | Stop-Process -Force
        Start-Process -FilePath $exe -WorkingDirectory $dir
        Start-Sleep -Seconds 3
        $p = Get-Probe
        "pid=$($p.Id) threads=$($p.Threads.Count) ws=$([int]($p.WorkingSet64/1MB))MB private=$([int]($p.PrivateMemorySize64/1MB))MB"
        Get-Wins | Format-Table Tid, Vis, Class, Title -AutoSize | Out-String
    }
    'stat' {
        $p = Get-Probe; if (-not $p) { 'NOT RUNNING'; break }
        $c0 = $p.TotalProcessorTime; Start-Sleep -Seconds 5; $p.Refresh(); $c1 = $p.TotalProcessorTime
        "alive pid=$($p.Id) cpu over 5s = $([int]($c1 - $c0).TotalMilliseconds)ms threads=$($p.Threads.Count) ws=$([int]($p.WorkingSet64/1MB))MB private=$([int]($p.PrivateMemorySize64/1MB))MB"
        Get-Wins | Format-Table Tid, Vis, Class, Title -AutoSize | Out-String
    }
    'cmd' { Send-Cmd $Arg; Start-Sleep -Seconds 2; Get-Content (Join-Path $dir 'probe.log') -Encoding utf8 | Select-Object -Last 6 }
    'uia' {
        $w = Find-Win $Arg; if (-not $w) { "no window like $Arg"; break }
        Dump-Uia ([System.Windows.Automation.AutomationElement]::FromHandle($w.Hwnd))
    }
    'shot' {
        $w = Find-Win $Arg; if (-not $w) { "no window like $Arg"; break }
        $r = New-Object W+RECT; [void][W]::GetWindowRect($w.Hwnd, [ref]$r)
        $bmp = New-Object System.Drawing.Bitmap ($r.R - $r.L), ($r.B - $r.T)
        $g = [System.Drawing.Graphics]::FromImage($bmp); $dc = $g.GetHdc(); [void][W]::PrintWindow($w.Hwnd, $dc, 2); $g.ReleaseHdc($dc); $g.Dispose()
        $out = Join-Path $PSScriptRoot ("shot-" + (Get-Date -Format 'HHmmss') + ".png"); $bmp.Save($out); $bmp.Dispose()
        "saved $out  rect=$($r.L),$($r.T),$($r.R),$($r.B) dpi=$([W]::GetDpiForWindow($w.Hwnd))"
        # WM_GETICON: 0 = ICON_SMALL, 1 = ICON_BIG
        "icon small=$([W]::SendMessageW($w.Hwnd, 0x7F, [IntPtr]0, [IntPtr]0)) big=$([W]::SendMessageW($w.Hwnd, 0x7F, [IntPtr]1, [IntPtr]0))"
    }
    'wmclose' {
        $w = Find-Win $Arg; if (-not $w) { "no window like $Arg"; break }
        [void][W]::PostMessageW($w.Hwnd, 0x10, [IntPtr]0, [IntPtr]0); Start-Sleep -Seconds 1
        Get-Content (Join-Path $dir 'probe.log') -Encoding utf8 | Select-Object -Last 4
        Get-Wins | Format-Table Tid, Vis, Class, Title -AutoSize | Out-String
    }
    'invoke' {
        # $Arg = "<window title>|<element name>" — presses a control the way the UI tests do.
        $t, $n = $Arg -split '\|', 2
        $w = Find-Win $t; if (-not $w) { "no window like $t"; break }
        $root = [System.Windows.Automation.AutomationElement]::FromHandle($w.Hwnd)
        $cond = New-Object System.Windows.Automation.PropertyCondition ([System.Windows.Automation.AutomationElement]::NameProperty), $n
        $el = $root.FindFirst([System.Windows.Automation.TreeScope]::Descendants, $cond)
        if (-not $el) { "element '$n' not found"; break }
        $pat = $null
        if ($el.TryGetCurrentPattern([System.Windows.Automation.InvokePattern]::Pattern, [ref]$pat)) { $pat.Invoke(); 'invoked' }
        elseif ($el.TryGetCurrentPattern([System.Windows.Automation.TogglePattern]::Pattern, [ref]$pat)) { $pat.Toggle(); "toggled -> $($pat.Current.ToggleState)" }
        else { 'no Invoke/Toggle pattern' }
        Start-Sleep -Milliseconds 500
        Get-Content (Join-Path $dir 'probe.log') -Encoding utf8 | Select-Object -Last 3
    }
    'log' { Get-Content (Join-Path $dir 'probe.log') -Encoding utf8 }
    'kill' { Get-Process gpui-probe -ErrorAction SilentlyContinue | Stop-Process -Force; 'killed' }
}
