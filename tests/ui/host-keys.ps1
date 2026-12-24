# Dot-sourced by run-vm-ui-test.ps1. Presses keys on the guest's own keyboard.
#
# Every key a script inside the guest can press is an injection, which the
# shipped build passes through (ADR 0053). VMware's VNC server is outside the
# guest: what arrives there is pressed on the virtual keyboard, comes in
# through the keyboard driver, and carries no LLKHF_INJECTED. So the binary
# under test can be the one that ships (ADR 0100).
#
# The guest script says what to press and when (Send-HostKeys in
# guest\host-keys.ps1): it leaves "<number> <sequence>" in guestinfo.keys and
# waits for guestinfo.keysdone to say that number. A sequence is words:
#
#     +F10   press        -F10   release        h   press, 30 ms, release
#     40     wait that many milliseconds
#
# so a moment that matters is timed here, inside one sequence, and never
# depends on how long the two sides take to talk.

# Only this machine can reach the port, and only while a check that asks for
# it is running: the line goes into the .vmx after the revert, and the next
# revert takes it out again.
$hostKeysPort = 5973

Add-Type -TypeDefinition @'
using System;
using System.Collections.Generic;
using System.IO;
using System.Net.Sockets;
using System.Text;
using System.Threading;

// As much of RFB 3.8 (RFC 6143) as pressing a key takes.
public sealed class HostKeyboard : IDisposable {
  static readonly Dictionary<string, uint> Names = new Dictionary<string, uint>(StringComparer.OrdinalIgnoreCase) {
    {"BackSpace",0xFF08},{"Tab",0xFF09},{"Enter",0xFF0D},{"Esc",0xFF1B},{"Home",0xFF50},{"Left",0xFF51},
    {"Up",0xFF52},{"Right",0xFF53},{"Down",0xFF54},{"End",0xFF57},{"Delete",0xFFFF},{"Space",0x20},
    {"LShift",0xFFE1},{"RShift",0xFFE2},{"LCtrl",0xFFE3},{"RCtrl",0xFFE4},{"LAlt",0xFFE9},{"RAlt",0xFFEA},
    {"Grave",0x60},{"Minus",0x2D},{"Semicolon",0x3B},{"Period",0x2E}
  };
  readonly TcpClient tcp;
  readonly NetworkStream net;
  readonly HashSet<uint> down = new HashSet<uint>();

  public HostKeyboard(int port) {
    tcp = new TcpClient();
    tcp.NoDelay = true;
    tcp.Connect("127.0.0.1", port);
    net = tcp.GetStream();
    net.ReadTimeout = 10000;
    Read(12);
    Write(Encoding.ASCII.GetBytes("RFB 003.008\n"));
    int count = Read(1)[0];
    if (count == 0) throw new IOException("the VNC server refused the connection");
    if (Array.IndexOf(Read(count), (byte)1) < 0) throw new IOException("the VNC server wants a password");
    Write(new byte[] { 1 });
    if (BitConverter.ToInt32(Read(4), 0) != 0) throw new IOException("the VNC handshake failed");
    Write(new byte[] { 1 });          // shared: somebody may be watching
    byte[] init = Read(24);
    Read((init[20] << 24) | (init[21] << 16) | (init[22] << 8) | init[23]);
  }

  static uint KeySym(string name) {
    uint sym; int n;
    if (Names.TryGetValue(name, out sym)) return sym;
    if (name.Length == 1) return char.ToLowerInvariant(name[0]);
    if ((name[0] == 'F' || name[0] == 'f') && int.TryParse(name.Substring(1), out n) && n >= 1 && n <= 12)
      return (uint)(0xFFBE + n - 1);
    throw new ArgumentException("unknown key in a sequence: " + name);
  }

  void Key(uint sym, bool press) {
    Write(new byte[] { 4, (byte)(press ? 1 : 0), 0, 0, (byte)(sym >> 24), (byte)(sym >> 16), (byte)(sym >> 8), (byte)sym });
    if (press) down.Add(sym); else down.Remove(sym);
  }

  public void Play(string sequence) {
    foreach (string word in sequence.Split(new[] { ' ' }, StringSplitOptions.RemoveEmptyEntries)) {
      int ms;
      // A digit alone is the key; a wait is always two digits or more.
      if (word.Length > 1 && int.TryParse(word, out ms) && word[0] != '+' && word[0] != '-') Thread.Sleep(ms);
      else if (word.Length > 1 && word[0] == '+') Key(KeySym(word.Substring(1)), true);
      else if (word.Length > 1 && word[0] == '-') Key(KeySym(word.Substring(1)), false);
      else { uint sym = KeySym(word); Key(sym, true); Thread.Sleep(30); Key(sym, false); Thread.Sleep(30); }
    }
  }

  void Write(byte[] data) { net.Write(data, 0, data.Length); net.Flush(); }
  byte[] Read(int count) {
    byte[] data = new byte[count];
    for (int at = 0; at < count; ) {
      int got = net.Read(data, at, count - at);
      if (got <= 0) throw new IOException("the VNC server closed the connection");
      at += got;
    }
    return data;
  }
  // Whatever a failed check left down is let go: the guest may live on.
  public void Dispose() {
    try { foreach (uint sym in new List<uint>(down)) Key(sym, false); } catch (IOException) { }
    tcp.Dispose();
  }
}
'@

# Called between the revert and the boot, because VMware reads it at power-on.
function Enable-HostKeys {
    $vmx = $script:vm.VmxPath
    $kept = @(Get-Content $vmx | Where-Object { $_ -notmatch '^\s*RemoteDisplay\.vnc\.' })
    $kept += 'RemoteDisplay.vnc.enabled = "TRUE"'
    $kept += 'RemoteDisplay.vnc.ip = "127.0.0.1"'
    $kept += "RemoteDisplay.vnc.port = `"$hostKeysPort`""
    Set-Content $vmx $kept
}

# Plays what the guest asks for until $Process, the guest script's vmrun, ends.
function Invoke-HostKeys {
    param([System.Diagnostics.Process]$Process, [int]$TimeoutMin = 10)
    $keyboard = [HostKeyboard]::new($hostKeysPort)
    $deadline = (Get-Date).AddMinutes($TimeoutMin)
    $done = 0
    try {
        while (-not $Process.HasExited) {
            if ((Get-Date) -gt $deadline) { $Process.Kill(); throw "the guest script did not end in $TimeoutMin minutes" }
            $asked = "$(Invoke-Vmrun readVariable $script:vm.VmxPath guestVar keys)".Trim()
            if ($asked -match '^(\d+) (.+)$' -and [int]$Matches[1] -gt $done) {
                $done = [int]$Matches[1]
                $keyboard.Play($Matches[2])
                Invoke-Vmrun writeVariable $script:vm.VmxPath guestVar keysdone "$done" | Out-Null
            }
            else { Start-Sleep -Milliseconds 100 }
        }
    }
    finally { $keyboard.Dispose() }
}
