# Runs inside the guest, in session 1. Check 10-gpui-shell: the gpui build's
# GUI thread and its two windows (v2.0 plan G1, ADR 0089).
#
# Asserts only what the shell is responsible for - the windows are empty until
# G2 and G3, so nothing here reads their contents:
#
#   - nothing is on screen until the tray is asked
#   - "Settings" and "Show log" each open exactly one window, also when asked
#     twice
#   - closing a window leaves the process running, and the window can be
#     opened again (the loop is never torn down)
#   - with every window closed the process uses no CPU
#   - both windows carry the app icon
#   - the process holds no socket, with windows open or closed. The toolkit's
#     dependency tree contains crates that can use the network; WinRemap never
#     calls them, and README, SECURITY.md and the privacy page say so in public
#
# The name is from when the windows moved to gpui and this build was opt-in
# (v2.0 plan G1); it has been part of "all" since gpui became the only GUI.
#
# ASCII only on purpose. PowerShell 5.1 reads a BOM-less UTF-8 script as CP932,
# so a Japanese literal here would arrive mangled.

$ErrorActionPreference = "Continue"
$exe = "C:\Test\winremap.exe"
$outPath = "C:\Test\10-gpui-shell.txt"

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

Add-Type -TypeDefinition @'
using System;
using System.Runtime.InteropServices;
public class Threads {
  [DllImport("kernel32.dll")] static extern IntPtr OpenThread(uint access, bool inherit, uint id);
  [DllImport("kernel32.dll")] static extern bool CloseHandle(IntPtr h);
  [DllImport("kernel32.dll")] static extern int GetThreadDescription(IntPtr h, out IntPtr text);
  [DllImport("kernel32.dll")] static extern IntPtr LocalFree(IntPtr p);
  // The name a thread was given (Rust names the ones it spawns with a name),
  // or "" for one that has none.
  public static string Name(int id) {
    IntPtr h = OpenThread(0x0800, false, (uint)id); // THREAD_QUERY_LIMITED_INFORMATION
    if (h == IntPtr.Zero) return "?";
    IntPtr text;
    string name = "";
    if (GetThreadDescription(h, out text) >= 0 && text != IntPtr.Zero) {
      name = Marshal.PtrToStringUni(text);
      LocalFree(text);
    }
    CloseHandle(h);
    return name;
  }
}
public class Icons {
  [DllImport("user32.dll")] public static extern IntPtr SendMessageW(IntPtr h, uint m, IntPtr w, IntPtr l);
  // WM_GETICON: 0 = ICON_SMALL, 1 = ICON_BIG.
  public static bool Both(IntPtr h) {
    return SendMessageW(h, 0x7F, IntPtr.Zero, IntPtr.Zero) != IntPtr.Zero
        && SendMessageW(h, 0x7F, (IntPtr)1, IntPtr.Zero) != IntPtr.Zero;
  }
}
'@

# Titles under --lang en. The separator is an em dash, which this file cannot
# spell, hence the wildcards.
$settings = "WinRemap*settings"
$log = "WinRemap*log"

function Alive { return [bool](Get-Process winremap -ErrorAction SilentlyContinue) }
function Titles { return ((Get-AppWindows | ForEach-Object { "'" + $_.Current.Name + "'" }) -join ", ") }
function Has-Icons([string]$TitleLike) {
    $w = Get-WindowLike $TitleLike
    if (-not $w) { return $false }
    return [Icons]::Both([IntPtr]$w.Current.NativeWindowHandle)
}

# Every TCP connection, TCP listener and UDP endpoint the process owns. A
# sample, not a trace: it catches a socket that is held open, not one opened
# and closed between two looks.
function Sockets {
    $found = @()
    foreach ($p in @(Get-Process winremap -ErrorAction SilentlyContinue)) {
        $found += @(Get-NetTCPConnection -OwningProcess $p.Id -ErrorAction SilentlyContinue |
                ForEach-Object { "tcp " + $_.LocalAddress + ":" + $_.LocalPort + " " + $_.State })
        $found += @(Get-NetUDPEndpoint -OwningProcess $p.Id -ErrorAction SilentlyContinue |
                ForEach-Object { "udp " + $_.LocalAddress + ":" + $_.LocalPort })
    }
    return $found
}
function No-Sockets([string]$name) {
    $s = @(Sockets)
    Check $name ($s.Count -eq 0) ("sockets: " + $(if ($s.Count) { $s -join ", " } else { "none" }))
}

Say ("started " + (Get-Date -Format "yyyy-MM-dd HH:mm:ss"))

Say ""
Say "=== launch ==="
Start-App "C:\Test\minimal.toml" | Out-Null
Check "process-running" (Alive) "winremap is up"
Check "silent-launch" ((Get-AppWindows).Count -eq 0) ("windows: " + (Titles))

Say ""
Say "=== settings ==="
Check "settings-acted" (Open-Settings) "tray menu -> invoke 1003"
Check "settings-open" ((Count-WindowsLike $settings) -eq 1) ("windows: " + (Titles))
Check "settings-icons" (Has-Icons $settings) "WM_GETICON small and big"
Check "settings-again-acted" (Open-Settings) "tray menu -> invoke 1003, second time"
Check "settings-still-one" ((Count-WindowsLike $settings) -eq 1) ("windows: " + (Titles))

Say ""
Say "=== log ==="
Check "log-acted" (Open-Log) "tray menu -> invoke 1004"
Check "log-open" ((Count-WindowsLike $log) -eq 1) ("windows: " + (Titles))
Check "log-icons" (Has-Icons $log) "WM_GETICON small and big"
Check "both-open" (((Count-WindowsLike $settings) -eq 1) -and ((Count-WindowsLike $log) -eq 1)) ("windows: " + (Titles))
No-Sockets "no-sockets-windows-open"

Say ""
Say "=== close both ==="
Check "settings-close-acted" (Close-WindowLike $settings) "WindowPattern.Close"
Check "settings-gone" ((Count-WindowsLike $settings) -eq 0) ("windows: " + (Titles))
Check "log-survives" ((Count-WindowsLike $log) -eq 1) "closing one window leaves the other"
Check "log-close-acted" (Close-WindowLike $log) "WindowPattern.Close"
Check "all-gone" ((Get-AppWindows).Count -eq 0) ("windows: " + (Titles))
Check "process-survives" (Alive) "closing the last window does not end the process"

Say ""
Say "=== idle ==="
$p = Get-Process winremap -ErrorAction SilentlyContinue | Select-Object -First 1
if ($p) {
    Start-Sleep -Seconds 2
    $p.Refresh(); $before = $p.TotalProcessorTime
    Start-Sleep -Seconds 5
    $p.Refresh(); $used = [int]($p.TotalProcessorTime - $before).TotalMilliseconds
    Say ("cpu over 5s with no window: ${used}ms, threads=" + $p.Threads.Count + ", private=" + [int]($p.PrivateMemorySize64 / 1MB) + "MB")
    # Not zero: the tray and the hook's message loop share the process. Fifty
    # milliseconds in five seconds is 1% of one core, far below what a window
    # left repainting would cost.
    Check "idle-when-closed" ($used -le 50) "${used}ms of CPU in 5s"
    # A longer look, reported and not judged. Five seconds cannot tell a
    # steady trickle from the tail of closing two windows: three runs of the
    # line above gave 16, 62 and 31 ms (2026-12-23).
    $p.Refresh(); $before = $p.TotalProcessorTime
    $perThread = @{}
    foreach ($t in $p.Threads) { $perThread[$t.Id] = $t.TotalProcessorTime }
    Start-Sleep -Seconds 20
    $p.Refresh(); $long = [int]($p.TotalProcessorTime - $before).TotalMilliseconds
    Say ("cpu over the next 20s with no window: ${long}ms")
    foreach ($t in $p.Threads) {
        if (-not $perThread.ContainsKey($t.Id)) { Say ("  thread " + $t.Id + " is new: '" + [Threads]::Name($t.Id) + "'"); continue }
        $ms = [int]($t.TotalProcessorTime - $perThread[$t.Id]).TotalMilliseconds
        if ($ms -gt 0) { Say ("  thread " + $t.Id + " '" + [Threads]::Name($t.Id) + "' used ${ms}ms, state " + $t.ThreadState + " " + $t.WaitReason) }
    }
}
else { Check "idle-when-closed" $false "no process to measure" }
No-Sockets "no-sockets-idle"

Say ""
Say "=== reopen ==="
Check "log-reopen-acted" (Open-Log) "tray menu -> invoke 1004"
Check "log-reopened" ((Count-WindowsLike $log) -eq 1) ("windows: " + (Titles))
Check "settings-reopen-acted" (Open-Settings) "tray menu -> invoke 1003"
Check "settings-reopened" ((Count-WindowsLike $settings) -eq 1) ("windows: " + (Titles))
No-Sockets "no-sockets-reopened"

Say ""
Say "=== quit ==="
Check "quit-acted" (Quit-App) "tray menu -> invoke 1005"
$gone = $false
foreach ($i in 1..20) {
    if (-not (Alive)) { $gone = $true; break }
    Start-Sleep -Milliseconds 500
}
Check "quit-exits" $gone "no winremap process is left, windows open or not"

Say ""
Say ("=== wall clock: {0:mm\:ss} ===" -f $total.Elapsed)
Get-Process winremap -ErrorAction SilentlyContinue | Stop-Process -Force -ErrorAction SilentlyContinue
$failed = @($checks.Keys | Where-Object { -not $checks[$_] })
Say ""
Say ("RESULT: {0} of {1} checks passed" -f ($checks.Count - $failed.Count), $checks.Count)
if ($failed.Count) { Say ("FAILED: " + ($failed -join ', ')) }
Flush
exit $(if ($failed.Count) { 1 } else { 0 })
