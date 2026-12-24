# Runs inside the guest, in session 1. Not a check: it photographs the two
# overlay windows - the IME indicator and the macro banner - and a settings
# page full of symbol keys, so two builds can be compared (v2.1 plan C11, X5).
#
# Run by name, with -ExePath for the older build. Needs the test-inject build:
# the overlays appear when the hook sees a key.
#
# Notepad fills the screen behind them, because both are translucent and a
# picture taken over the desktop would differ for the desktop's reasons.
#
# ASCII only on purpose. PowerShell 5.1 reads a BOM-less UTF-8 script as CP932,
# so a Japanese literal here would arrive mangled.

$ErrorActionPreference = "Continue"
$exe = "C:\Test\winremap.exe"
$outPath = "C:\Test\94-overlay-shots.txt"

. "$PSScriptRoot\report.ps1"
trap { Stop-OnError $_ }

. "$PSScriptRoot\ui-helpers.ps1"

Add-Type -TypeDefinition @'
using System;
using System.Runtime.InteropServices;
public class Ov {
  [StructLayout(LayoutKind.Sequential)] public struct RECT { public int L, T, R, B; }
  [DllImport("user32.dll")] public static extern bool GetWindowRect(IntPtr h, out RECT r);
  [DllImport("user32.dll")] public static extern bool IsWindowVisible(IntPtr h);
  [DllImport("user32.dll")] public static extern bool ShowWindow(IntPtr h, int cmd);
}
'@

function Test-Overlay([string]$class) {
    $h = [Nat]::FindWindow($class, [NullString]::Value)
    return ($h -ne [IntPtr]::Zero -and [Ov]::IsWindowVisible($h))
}

# Photographs the overlay of that window class, if it is up.
function Save-Overlay([string]$class, [string]$name) {
    $h = [Nat]::FindWindow($class, [NullString]::Value)
    $up = Test-Overlay $class
    $r = New-Object Ov+RECT
    if ($up) {
        [Ov]::GetWindowRect($h, [ref]$r) | Out-Null
        $w = $r.R - $r.L; $t = $r.B - $r.T
        $bmp = New-Object System.Drawing.Bitmap($w, $t)
        $g = [System.Drawing.Graphics]::FromImage($bmp)
        $g.CopyFromScreen($r.L, $r.T, 0, 0, $bmp.Size)
        $bmp.Save("C:\Test\$name.png", [System.Drawing.Imaging.ImageFormat]::Png)
        $g.Dispose(); $bmp.Dispose()
    }
    Check $name $up "at $($r.L),$($r.T) to $($r.R),$($r.B)"
}

Start-App "C:\Test\overlays.toml" "en" @('--accept-injected') | Out-Null
Start-Process notepad.exe
Start-Sleep -Seconds 5
$pad = $null
foreach ($w in $root.FindAll($kids, $any)) { if ($w.Current.ClassName -eq "Notepad") { $pad = $w; break } }
Check "notepad-in-front" ([bool]$pad -and (Focus-Window $pad)) ""
if (-not $pad) { Complete-Report }
[Ov]::ShowWindow([IntPtr]$pad.Current.NativeWindowHandle, 3) | Out-Null
Start-Sleep -Seconds 7

# VK_IME_ON brings the panel up and VK_IME_OFF takes it down at once.
[Nat]::Key(0x16)
Start-Sleep -Milliseconds 700
Save-Overlay "winremap.ime_indicator" "overlay-ime-on"
[Nat]::Key(0x1A)
Start-Sleep -Milliseconds 700
Check "overlay-hides-when-off" (-not (Test-Overlay "winremap.ime_indicator")) ""
Start-Sleep -Seconds 7

[Nat]::Chord(0xA0, 0x79)
foreach ($vk in 0x31, 0x32, 0x33) { [Nat]::Key([byte]$vk) }
Start-Sleep -Milliseconds 500
Save-Overlay "winremap.macro_record_banner" "overlay-recording"
[Nat]::Chord(0xA0, 0x79)
Start-Sleep -Milliseconds 300
Check "banner-hides-when-stopped" (-not (Test-Overlay "winremap.macro_record_banner")) ""

Get-Process notepad -ErrorAction SilentlyContinue | Stop-Process -Force -ErrorAction SilentlyContinue
Open-Settings | Out-Null
$w = Get-WindowLike "*ettings*"
Focus-Window $w | Out-Null
Start-Sleep -Seconds 1
Save-Shot "C:\Test\symbols-general.png" $w
$row = Find-Named $w "symbols"
if ($row) { Invoke-Element $row | Out-Null }
Start-Sleep -Seconds 2
$w = Get-WindowLike "*ettings*"
Save-Shot "C:\Test\symbols-keymap.png" $w
foreach ($t in (Get-Texts $w)) { Say ("  | " + $t) }
Check "symbols-page-shown" $row ""

Get-Process winremap -ErrorAction SilentlyContinue | Stop-Process -Force -ErrorAction SilentlyContinue
Complete-Report
