# Dot-sourced by the guest-side checks that press real keys. The keys are
# pressed by the host on the virtual machine's keyboard, so they are not
# injections and the shipped build acts on them (ADR 0100). The other half, and
# what a sequence looks like, is tests\ui\host-keys.ps1.
#
# Such a check needs HostKeys = $true in run-vm-ui-test.ps1's table.
#
# ASCII only on purpose. PowerShell 5.1 reads a BOM-less UTF-8 script as CP932,
# so a Japanese literal here would arrive mangled.

$vmtoolsd = "C:\Program Files\VMware\VMware Tools\vmtoolsd.exe"
$script:hostKeysAsked = 0

# Returns once the host has pressed the last key of the sequence.
function Send-HostKeys([string]$Sequence) {
    $script:hostKeysAsked++
    & $vmtoolsd --cmd "info-set guestinfo.keys $script:hostKeysAsked $Sequence" | Out-Null
    $clock = [System.Diagnostics.Stopwatch]::StartNew()
    while ($clock.Elapsed.TotalSeconds -lt 60) {
        $answer = (& $vmtoolsd --cmd "info-get guestinfo.keysdone" 2>$null | Out-String).Trim()
        if ($answer -eq "$script:hostKeysAsked") { return }
        Start-Sleep -Milliseconds 100
    }
    throw "the host did not press '$Sequence'"
}
