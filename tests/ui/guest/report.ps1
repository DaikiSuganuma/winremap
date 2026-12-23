# Dot-sourced first by the guest-side check scripts: how a check says what it
# found. One result file per script, made of the CHECK, RESULT, FAILED and
# EXCEPTION lines that run-vm-ui-test.ps1 reads its verdict from.
#
# The caller sets $outPath before dot-sourcing this, and follows it with
#
#     trap { Stop-OnError $_ }
#
# which has to be written in the script itself: a trap set in here would only
# cover this file. Whatever happens, the host gets a result file - vmrun does
# not carry guest stdout back, so a script that dies silently is
# indistinguishable from one that never ran.
#
# Nothing here touches the app or the desktop, so scripts that must not depend
# on ui-helpers.ps1 can still use it.
#
# ASCII only on purpose. PowerShell 5.1 reads a BOM-less UTF-8 script as CP932,
# so a Japanese literal here would arrive mangled.

# Long names, because dot-sourcing puts them in the caller's own scope and
# PowerShell ignores case: a check with a $lines of its own would replace the
# report with it.
$reportLines = New-Object System.Collections.Generic.List[string]
$reportChecks = [ordered]@{}
$reportClock = [System.Diagnostics.Stopwatch]::StartNew()

function Say([string]$s) { $reportLines.Add($s) }

# $Ok is deliberately untyped. `-match` against an array returns the matching
# elements rather than a boolean, and a [bool] parameter then throws mid-run,
# which loses every check after it, including the ones that would have failed.
# Anything truthy that came back counts as a pass; an empty result does not.
function Check([string]$name, $Ok, [string]$detail) {
    $passed = if ($Ok -is [bool]) { $Ok } else { @($Ok | Where-Object { $_ }).Count -gt 0 }
    $reportChecks[$name] = $passed
    Say ("CHECK {0,-34} {1}  {2}" -f $name, $(if ($passed) { "pass" } else { "FAIL" }), $detail)
}

function Flush { $reportLines | Set-Content $outPath -Encoding UTF8 }

function Stop-OnError($e) {
    Say "EXCEPTION: $e"
    Say $e.ScriptStackTrace
    Flush
    exit 1
}

# The last line of every script: the tally, the file, the exit code.
function Complete-Report {
    $failed = @($reportChecks.Keys | Where-Object { -not $reportChecks[$_] })
    Say ""
    Say ("=== wall clock: {0:mm\:ss} ===" -f $reportClock.Elapsed)
    Say ""
    Say ("RESULT: {0} of {1} checks passed" -f ($reportChecks.Count - $failed.Count), $reportChecks.Count)
    if ($failed.Count) { Say ("FAILED: " + ($failed -join ', ')) }
    Flush
    exit $(if ($failed.Count) { 1 } else { 0 })
}
