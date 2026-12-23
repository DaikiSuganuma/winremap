# Guest side of vm-check.ps1: runs the probe on the VM's interactive desktop
# and leaves everything an observer can see in vm-result.txt. ASCII only, and
# no Japanese window titles on the command line - the guest runs this under
# Windows PowerShell 5.1, which reads a BOM-less script in the ANSI code page.
$ErrorActionPreference = 'Continue'
Set-Location $PSScriptRoot
& {
    'video: ' + ((Get-CimInstance Win32_VideoController | ForEach-Object { $_.Name + ' / driver ' + $_.DriverVersion }) -join '; ')
    'os: ' + (Get-CimInstance Win32_OperatingSystem).Caption + ' ' + (Get-CimInstance Win32_OperatingSystem).Version
    '=== start (no windows expected)'; .\drive.ps1 -Step start
    '=== settings'; .\drive.ps1 -Step cmd -Arg settings
    .\drive.ps1 -Step uia -Arg WinRemap
    .\drive.ps1 -Step shot -Arg WinRemap
    Get-ChildItem shot-*.png | Select-Object -First 1 | Move-Item -Destination vm-shot-settings.png -Force
    .\drive.ps1 -Step cmd -Arg close-settings | Select-Object -Last 1
    '=== log'; .\drive.ps1 -Step cmd -Arg log | Select-Object -Last 1
    .\drive.ps1 -Step uia -Arg WinRemap | Select-Object -First 6
    .\drive.ps1 -Step shot -Arg WinRemap
    Get-ChildItem shot-*.png | Select-Object -First 1 | Move-Item -Destination vm-shot-log.png -Force
    .\drive.ps1 -Step cmd -Arg close-log | Select-Object -Last 1
    '=== idle, zero windows'; .\drive.ps1 -Step stat
    .\drive.ps1 -Step cmd -Arg quit | Out-Null
    '=== probe.log'; Get-Content probe.log -Encoding UTF8
} *>&1 | Out-File vm-result.txt -Encoding utf8
