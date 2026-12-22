<#
.SYNOPSIS
    Runs the gpui probe inside WinRemap's UI-test VM and brings back what it saw.

.DESCRIPTION
    Answers one question of the v2.0 plan's G0: does a gpui window come up in
    the VMware guest the UI tests run in? gpui draws with Direct3D 11, where
    egui used OpenGL, so the guest's 3D support is a new dependency.

    Same shape as tests\ui\run-vm-ui-test.ps1: revert to the golden snapshot,
    copy the payload, run on the interactive desktop, copy the result back.
    Connection details come from this repository's .secrets\test-vm.json and
    are never echoed.

.EXAMPLE
    .\vm-check.ps1 -Exe ..\..\..\..\target\gpui-probe\release\gpui-probe.exe
#>
param(
    # The probe build to test. Defaults to this folder's own target directory.
    [string]$Exe = (Join-Path $PSScriptRoot 'target\release\gpui-probe.exe'),
    [string]$EntryScript = 'C:\Projects\GitLab\windows-utility\test-vm\scripts\run-in-vm-vmware.ps1',
    [string]$Snapshot = 'ready',
    [string]$OutDir = (Join-Path $env:TEMP 'winremap-gpui-probe'),
    [switch]$NoRevert
)
$ErrorActionPreference = 'Stop'
$repoRoot = (Resolve-Path (Join-Path $PSScriptRoot '..\..\..\..')).Path
$configPath = Join-Path $repoRoot '.secrets\test-vm.json'
$vm = Get-Content $configPath -Raw -Encoding UTF8 | ConvertFrom-Json
$vmrun = @("$env:ProgramFiles\VMware\VMware Workstation\vmrun.exe", "${env:ProgramFiles(x86)}\VMware\VMware Workstation\vmrun.exe") |
    Where-Object { Test-Path $_ } | Select-Object -First 1
if (-not $vmrun) { throw 'vmrun.exe not found' }
if (-not (Test-Path $Exe)) { throw "probe exe not found: $Exe" }
function Guest { & $vmrun -T ws -gu $vm.UserName -gp $vm.Password @args 2>&1 }

if (-not $NoRevert) {
    Write-Host "reverting to '$Snapshot' and waiting for the guest..."
    & $EntryScript -ConfigPath $configPath -Restore -Snapshot $Snapshot `
        -Command "Write-Output 'guest is ready'" -TimeoutMin 5 6>&1 2>&1 | ForEach-Object { Write-Host "  $_" }
    if ($LASTEXITCODE -ne 0) { throw 'revert failed' }
}

$g = 'C:\Test\gpui'
foreach ($dir in 'C:\Test', $g, "$g\target", "$g\target\release") { Guest createDirectoryInGuest $vm.VmxPath $dir | Out-Null }
$payload = @{
    $Exe                                    = "$g\target\release\gpui-probe.exe"
    (Join-Path $PSScriptRoot 'drive.ps1')    = "$g\drive.ps1"
    (Join-Path $PSScriptRoot 'vm-guest.ps1') = "$g\vm-guest.ps1"
}
foreach ($local in $payload.Keys) {
    Guest copyFileFromHostToGuest $vm.VmxPath $local $payload[$local] | Out-Null
    if ($LASTEXITCODE -ne 0) { throw "copying $local failed" }
}
Write-Host 'running the probe in the guest...'
$ps = 'C:\Windows\System32\WindowsPowerShell\v1.0\powershell.exe'
Guest runProgramInGuest $vm.VmxPath -interactive $ps -NoProfile -ExecutionPolicy Bypass -File "$g\vm-guest.ps1" | Out-Null
Write-Host "  guest exit: $LASTEXITCODE"

New-Item -ItemType Directory -Force $OutDir | Out-Null
foreach ($name in 'vm-result.txt', 'vm-shot-settings.png', 'vm-shot-log.png') {
    Remove-Item (Join-Path $OutDir $name) -Force -ErrorAction SilentlyContinue
    Guest copyFileFromGuestToHost $vm.VmxPath "$g\$name" (Join-Path $OutDir $name) | Out-Null
}
Write-Host "results: $OutDir"
if (-not $NoRevert) {
    $psi = [System.Diagnostics.ProcessStartInfo]::new($vmrun)
    foreach ($a in '-T', 'ws', 'revertToSnapshot', $vm.VmxPath, $Snapshot) { $psi.ArgumentList.Add($a) }
    $psi.UseShellExecute = $false; $psi.CreateNoWindow = $true
    [System.Diagnostics.Process]::Start($psi).WaitForExit()
}
Get-Content (Join-Path $OutDir 'vm-result.txt') -Encoding UTF8
