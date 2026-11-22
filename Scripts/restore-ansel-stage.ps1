# Operator-invoked recovery of an interrupted Ansel/Host staging transaction.
# DEFAULT IS READ-ONLY. Never run -Apply against Production without explicit
# deployment/recovery authorization and with every product process stopped.
param(
    [Parameter(Mandatory=$true)][string]$JournalPath,
    [Parameter(Mandatory=$true)][string]$RuntimeRoot,
    [switch]$Apply,
    [switch]$AllowCommitted,
    [switch]$AcceptPartial
)
$ErrorActionPreference = 'Stop'
. (Join-Path $PSScriptRoot 'ansel-stage-recovery.ps1')
$result = Invoke-AnselStageRecovery -JournalPath $JournalPath -RuntimeRoot $RuntimeRoot -Apply:$Apply -AllowCommitted:$AllowCommitted -AcceptPartial:$AcceptPartial
if ($Apply) {
    Write-Output "RECOVERY_APPLIED=$($result.Files) runtime=$($result.Runtime)"
} else {
    Write-Output "RECOVERY_PREVIEW=$($result.Files) committed=$($result.Committed) no changes made"
}
