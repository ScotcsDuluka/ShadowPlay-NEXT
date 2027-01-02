# Isolated regression. No signers, registry fixture, installation or real services.
[CmdletBinding()]
param([string]$Label='HOLD',[switch]$SkipCandidate)
$ErrorActionPreference='Stop'
Set-Location -LiteralPath (Split-Path -Parent $PSScriptRoot)
. "$PSScriptRoot\Global-V2-Env.ps1" -Label $Label
$shared='V:\ShadowPlay-NEXT-Package-Validation\Dynamic-Setup-101'
$env:NEXT_SETUP_ALIAS_FIXTURE="$shared\Astra-lab\ASTRA~1"
$env:NEXT_SETUP_LONG_FIXTURE="$shared\Astra-lab\Long Directory Name Astra"
$env:NEXT_SETUP_JUNCTION_FIXTURE="$shared\Astra-Redesign\fixture-link"
$env:ASTRA_NEW_EXE="$lab\$Label\NEXT Setup.exe"
if (!$SkipCandidate) {
    # Build writes the checksum last, after both PE checks.
    $sum = (Get-Content -LiteralPath "$lab\$Label\SHA256SUMS.txt" -Raw).Trim()
    $digest = (Get-FileHash -LiteralPath $env:ASTRA_NEW_EXE -Algorithm SHA256).Hash.ToLowerInvariant()
    if ($sum -cne "$digest  NEXT Setup.exe") { throw 'Candidate missing or incomplete. Finish the isolated build first.' }
}
# An earlier lab run may still have the same Windows test binary open.
$active = @(Get-Process -Name 'next_rust_setup-*' -ErrorAction SilentlyContinue |
    Where-Object { $_.Path -and $_.Path.StartsWith($env:CARGO_TARGET_DIR+'\',[StringComparison]::OrdinalIgnoreCase) })
foreach($testProcess in $active) {
    if (!$testProcess.WaitForExit(600000)) { throw 'An earlier lab test is still running. Preserving its output.' }
}
function Invoke-SetupTests([string]$suite,[string[]]$options) {
    $log="$lab\logs\$suite.log"
    # Windows PowerShell 5.1 turns redirected Cargo progress into terminating
    # errors under Stop. Preserve both streams, then require Cargo's real exit
    # status and a completed test result. No weakening of the Rust checks.
    $cargo=Join-Path $shared 'Astra-RC107-Recovery\toolchain\bin\cargo.exe'
    if (!(Test-Path -LiteralPath $cargo -PathType Leaf)) {throw 'Missing isolated Rust toolchain'}
    $stderr="$lab\temp\$suite-$PID.stderr"
    $stdout="$lab\temp\$suite-$PID.stdout"
    $run=Start-Process -FilePath $cargo -ArgumentList (@('test','--offline','--locked') + $options) -WorkingDirectory $project -NoNewWindow -Wait -PassThru -RedirectStandardOutput $stdout -RedirectStandardError $stderr
    $result=[IO.File]::ReadAllText($stdout)
    [IO.File]::WriteAllText($log,([IO.File]::ReadAllText($stderr) + [Environment]::NewLine + $result))
    Get-Content -LiteralPath $log | Select-String '^test result:|^error|^failures:|^test .+ FAILED'
    if ($run.ExitCode -ne 0 -or $result -notmatch '(?m)^test result: ok\. [1-9][0-9]* passed; 0 failed;' -or $result -match '(?m)^test result: FAILED') {throw "Test failed or incomplete. See $log"}
}
Invoke-SetupTests 'core' @('--lib','--','dynamic_plan::','dynamic_service::','package_download::','uninstall_entry_contract::','maintenance::tests::existing_arp','maintenance::tests::arp_is_fixed','maintenance::tests::embedded_maintenance','maintenance::tests::transition_metadata','recovery::tests::','partition_rename_never_replaces','--test-threads=2')
Invoke-SetupTests 'maintenance-transition' @('--lib','maintenance_predecessor_retained_without_replace','--','--ignored','--nocapture')
Invoke-SetupTests 'apps' @('--bin','next-rust-setup','--bin','next-setup-bootstrap','--','--test-threads=1')
Invoke-SetupTests 'contracts' @('--test','permission_contract','--test','supersession_contract','--','--test-threads=1')
$split=@('--test','global_v2','--','--ignored','--nocapture','--test-threads=1')
if($SkipCandidate){$split+=@('--skip','old_metadata')}
Invoke-SetupTests 'split' $split

