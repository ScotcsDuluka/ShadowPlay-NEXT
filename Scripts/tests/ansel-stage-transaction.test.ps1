# Isolated stage transaction regression. Never points to the installed product.
$ErrorActionPreference = 'Stop'
. (Join-Path (Split-Path -Parent $PSScriptRoot) 'ansel-stage-transaction.ps1')
function Assert([bool]$ok, [string]$message) { if (-not $ok) { throw "FAIL: $message" } }
function Put([string]$path, [string]$value) {
    [IO.Directory]::CreateDirectory([IO.Path]::GetDirectoryName($path)) | Out-Null
    [IO.File]::WriteAllText($path, $value)
}
$dir = Join-Path $env:TEMP ('SPN-StageTest-' + [guid]::NewGuid().ToString('N'))
[IO.Directory]::CreateDirectory($dir) | Out-Null
try {
    $src = Join-Path $dir 'source'
    $root = Join-Path $dir 'runtime'
    [IO.Directory]::CreateDirectory($src) | Out-Null
    [IO.Directory]::CreateDirectory($root) | Out-Null
    $a = Join-Path $src 'a.txt'
    $b = Join-Path $src 'b.txt'
    $target = Join-Path $root 'a.txt'
    Put $a 'NEW_A'
    Put $b 'NEW_B'
    Put $target 'OLD_A'

    $bak = Join-Path $dir 'missing'
    $failed = $false
    try {
        Invoke-AnselStageTransaction -RuntimeRoot $root -BackupRoot $bak -Manifest @(
            @{ Source = (Join-Path $src 'missing.txt'); Relative = 'a.txt' }
        ) | Out-Null
    } catch { $failed = $true }
    Assert $failed 'missing file rejected'
    Assert (([IO.File]::ReadAllText($target)) -eq 'OLD_A') 'no overwrite on missing input'
    Assert (-not (Test-Path -LiteralPath $bak)) 'no backup directory on preflight error'
    Write-Output 'PASS missing-source fail-closed'

    $bak = Join-Path $dir 'traversal'
    $failed = $false
    try {
        Invoke-AnselStageTransaction -RuntimeRoot $root -BackupRoot $bak -Manifest @(
            @{ Source = $a; Relative = '..\escape.txt' }
        ) | Out-Null
    } catch { $failed = $true }
    Assert $failed 'path escape rejected'
    Assert (-not (Test-Path -LiteralPath $bak)) 'escape did not mutate backup'
    $bak = Join-Path $dir 'duplicate'
    $failed = $false
    try {
        Invoke-AnselStageTransaction -RuntimeRoot $root -BackupRoot $bak -Manifest @(
            @{ Source = $a; Relative = 'a.txt' }, @{ Source = $b; Relative = 'A.TXT' }
        ) | Out-Null
    } catch { $failed = $true }
    Assert $failed 'case-insensitive duplicate rejected'
    Assert (-not (Test-Path -LiteralPath $bak)) 'duplicate did not mutate backup'
    Write-Output 'PASS path containment and duplicate rejection'

    # An incomplete journal from an older release must block the NEXT release,
    # instead of accepting a fresh attestation against a partly staged Runtime.
    $interrupted = Join-Path $dir 'ansel-interrupted'
    [IO.Directory]::CreateDirectory($interrupted) | Out-Null
    $previousJournal = Join-Path $interrupted 'transaction.json'
    (@{schemaVersion=1;runtimeRoot=$root;backupRoot=$interrupted} |
        ConvertTo-Json -Depth 4) | Set-Content -LiteralPath $previousJournal
    $bak = Join-Path $dir 'ansel-followup'
    $failed = $false
    try {
        Invoke-AnselStageTransaction -RuntimeRoot $root -BackupRoot $bak -Manifest @(
            @{ Source = $a; Relative = 'a.txt' }
        ) | Out-Null
    } catch { $failed = $_.Exception.Message -match 'INCOMPLETE_STAGE_JOURNAL' }
    Assert $failed 'unresolved previous release blocked'
    Assert (([IO.File]::ReadAllText($target)) -eq 'OLD_A') 'unfinished-journal gate preserved runtime'
    Assert (-not (Test-Path -LiteralPath $bak)) 'unfinished-journal gate did not create new backup'
    Write-Output 'PASS incomplete previous Ansel stage blocks another release'

    # A damaged recovery journal must also fail closed and require inspection.
    Put (Join-Path $interrupted 'stage-manually-restored.marker') 'verified sandbox restore'
    $corrupt = Join-Path $dir 'ansel-corrupt-journal'
    Put (Join-Path $corrupt 'transaction.json') '{invalid-json'
    $failed = $false
    try {
        Invoke-AnselStageTransaction -RuntimeRoot $root -BackupRoot $bak -Manifest @(
            @{ Source = $a; Relative = 'a.txt' }
        ) | Out-Null
    } catch { $failed = $_.Exception.Message -match 'INCOMPLETE_STAGE_JOURNAL' }
    Assert $failed 'corrupted previous Ansel journal blocks release'
    Assert (-not (Test-Path -LiteralPath $bak)) 'corrupted-journal gate did not create backup'
    Remove-Item -LiteralPath $corrupt -Recurse -Force
    Write-Output 'PASS corrupted old journal blocks a fresh release'

    # Valid unfinished journals for a different sandbox Runtime do not block
    # this one. This keeps the safety check scoped to the exact Runtime root.
    $foreign = Join-Path $dir 'ansel-foreign-runtime'
    [IO.Directory]::CreateDirectory($foreign) | Out-Null
    (@{schemaVersion=1;runtimeRoot=$src;backupRoot=$foreign} |
        ConvertTo-Json -Depth 4) | Set-Content -LiteralPath (Join-Path $foreign 'transaction.json')
    $result = Invoke-AnselStageTransaction -RuntimeRoot $root -BackupRoot $bak -Manifest @(
        @{ Source = $a; Relative = 'a.txt' }
    )
    Assert ($result.Verified -and $result.AppliedCount -eq 1) 'manual restore permits a new stage'
    Assert (([IO.File]::ReadAllText($target)) -eq 'NEW_A') 'post-restore stage installed'
    Put $target 'OLD_A'
    Write-Output 'PASS verified manual recovery marker and foreign Runtime journal allow a fresh release'

    # A release plan may inspect real hashes but must perform zero filesystem writes.
    $bak = Join-Path $dir 'plan-only'
    $plan = Invoke-AnselStageTransaction -RuntimeRoot $root -BackupRoot $bak -PlanOnly -Manifest @(
        @{ Source = $a; Relative = 'a.txt' }, @{ Source = $b; Relative = 'nested\b.txt' }
    )
    Assert ($plan.FileCount -eq 2 -and @($plan.Files | Where-Object { $_.Changed }).Count -eq 2) 'plan detects changes'
    Assert (([IO.File]::ReadAllText($target)) -eq 'OLD_A') 'plan left runtime untouched'
    Assert (-not (Test-Path -LiteralPath $bak)) 'plan created no backup folder'
    Write-Output 'PASS read-only stage plan'

    # Attestation handoff is revalidated in the actual transaction preflight.
    # This prevents swapping source or destination after an approved rehearsal.
    $pinned = @([pscustomobject]@{
        relative='a.txt';existed=$true
        proposedHash=(Get-FileHash -LiteralPath $a -Algorithm SHA256).Hash
        runtimeHash=(Get-FileHash -LiteralPath $target -Algorithm SHA256).Hash
    })
    $bak = Join-Path $dir 'pinned-source-drift'
    $badPinned = @([pscustomobject]@{
        relative='a.txt';existed=$true
        proposedHash=('0'*64);runtimeHash=$pinned[0].runtimeHash
    })
    $failed=$false
    try {
        Invoke-AnselStageTransaction -RuntimeRoot $root -BackupRoot $bak -Manifest @(
            @{Source=$a;Relative='a.txt'}
        ) -PinnedSnapshot $badPinned | Out-Null
    } catch { $failed=$_.Exception.Message -match 'ATTESTATION_FAIL' }
    Assert $failed 'transaction rejected changed source since attestation'
    Assert (-not(Test-Path -LiteralPath $bak)) 'source drift did not create staging backup'
    $bak = Join-Path $dir 'pinned-runtime-drift'
    $badPinned = @([pscustomobject]@{
        relative='a.txt';existed=$true
        proposedHash=$pinned[0].proposedHash;runtimeHash=('0'*64)
    })
    $failed=$false
    try {
        Invoke-AnselStageTransaction -RuntimeRoot $root -BackupRoot $bak -Manifest @(
            @{Source=$a;Relative='a.txt'}
        ) -PinnedSnapshot $badPinned | Out-Null
    } catch { $failed=$_.Exception.Message -match 'ATTESTATION_FAIL' }
    Assert $failed 'transaction rejected changed runtime since attestation'
    Assert (-not(Test-Path -LiteralPath $bak)) 'runtime drift did not create staging backup'
    Write-Output 'PASS pinned Source/Runtime snapshot handoff'

    # Simulate a live Runtime process; the gate must refuse an actual stage.
    function Get-CimInstance {
        [CmdletBinding()]
        param([string]$ClassName)
        [pscustomobject]@{ ProcessId = 4242; ExecutablePath = (Join-Path $script:root 'fake-runtime-host.exe') }
    }
    try {
        $bak = Join-Path $dir 'process-gate'
        $failed = $false
        try {
            Invoke-AnselStageTransaction -RuntimeRoot $root -BackupRoot $bak -Manifest @(
                @{ Source = $a; Relative = 'a.txt' }
            ) | Out-Null
        } catch { $failed = $true }
        Assert $failed 'running process blocked'
        Assert (-not (Test-Path -LiteralPath $bak)) 'running process made no backup'
        $plan = Invoke-AnselStageTransaction -RuntimeRoot $root -BackupRoot $bak -PlanOnly -Manifest @(
            @{ Source = $a; Relative = 'a.txt' }
        )
        Assert (@($plan.RunningPids).Count -eq 1) 'plan reports active process'
    } finally { Remove-Item Function:\Get-CimInstance -ErrorAction SilentlyContinue }
    Write-Output 'PASS live-process safety gate (mocked telemetry)'

    $unchangedSource = Join-Path $src 'unchanged.txt'
    $unchangedTarget = Join-Path $root 'unchanged.txt'
    Put $unchangedSource 'IDENTICAL'
    Put $unchangedTarget 'IDENTICAL'
    $oldTimestamp = [DateTime]::SpecifyKind([DateTime]'2020-01-02T03:04:05',[DateTimeKind]::Utc)
    [IO.File]::SetLastWriteTimeUtc($unchangedTarget,$oldTimestamp)
    $bak = Join-Path $dir 'success'
    $successSnapshot = @(
        [pscustomobject]@{relative='a.txt';existed=$true
            proposedHash=(Get-FileHash -LiteralPath $a -Algorithm SHA256).Hash
            runtimeHash=(Get-FileHash -LiteralPath $target -Algorithm SHA256).Hash},
        [pscustomobject]@{relative='nested\b.txt';existed=$false
            proposedHash=(Get-FileHash -LiteralPath $b -Algorithm SHA256).Hash;runtimeHash=''},
        [pscustomobject]@{relative='unchanged.txt';existed=$true
            proposedHash=(Get-FileHash -LiteralPath $unchangedSource -Algorithm SHA256).Hash
            runtimeHash=(Get-FileHash -LiteralPath $unchangedTarget -Algorithm SHA256).Hash}
    )
    $result = Invoke-AnselStageTransaction -RuntimeRoot $root -BackupRoot $bak -Manifest @(
        @{ Source = $a; Relative = 'a.txt' }, @{ Source = $b; Relative = 'nested\b.txt' },
        @{ Source = $unchangedSource; Relative = 'unchanged.txt' }
    ) -PinnedSnapshot $successSnapshot
    Assert ($result.Verified -and $result.FileCount -eq 3 -and $result.AppliedCount -eq 2) 'only changed files copied'
    Assert (([IO.File]::ReadAllText($target)) -eq 'NEW_A') 'overwrite installed'
    Assert (([IO.File]::ReadAllText((Join-Path $root 'nested\b.txt'))) -eq 'NEW_B') 'new file installed'
    Assert (([IO.File]::ReadAllText((Join-Path $bak 'a.txt'))) -eq 'OLD_A') 'backup original stored'
    Assert ([IO.File]::GetLastWriteTimeUtc($unchangedTarget) -eq $oldTimestamp) 'unchanged file timestamp preserved'
    Assert (Test-Path -LiteralPath (Join-Path $bak 'transaction.json')) 'journal persisted before stage'
    Assert (Test-Path -LiteralPath (Join-Path $bak 'stage-committed.marker')) 'stage committed marker persisted'
    Write-Output 'PASS success install, unchanged skip, journal and backup'

    Put $target 'OLD_AGAIN'
    $blocker = Join-Path $root 'blocked'
    Put $blocker 'NOT_A_DIRECTORY'
    $bak = Join-Path $dir 'rollback'
    $failed = $false
    try {
        Invoke-AnselStageTransaction -RuntimeRoot $root -BackupRoot $bak -Manifest @(
            @{ Source = $a; Relative = 'a.txt' }, @{ Source = $b; Relative = 'blocked\child.txt' }
        ) | Out-Null
    } catch {
        $failed = $true
        Assert ($_.Exception.Message -match 'rolled back') 'rollback confirmation'
    }
    Assert $failed 'induced failure caught'
    Assert (([IO.File]::ReadAllText($target)) -eq 'OLD_AGAIN') 'prior installed file restored'
    Assert (([IO.File]::ReadAllText((Join-Path $bak 'a.txt'))) -eq 'OLD_AGAIN') 'failure backup retained'
    Assert (([IO.File]::ReadAllText($blocker)) -eq 'NOT_A_DIRECTORY') 'blocker unchanged'
    Assert (Test-Path -LiteralPath (Join-Path $bak 'stage-rolled-back.marker')) 'failure rollback marker exists'
    Write-Output 'PASS mid-copy failure rolled back'

    # New destinations must also disappear after a later copy fails.
    $bak = Join-Path $dir 'rollback-created'
    $created = Join-Path $root 'new-file.txt'
    $failed = $false
    try {
        Invoke-AnselStageTransaction -RuntimeRoot $root -BackupRoot $bak -Manifest @(
            @{ Source = $a; Relative = 'new-file.txt' },
            @{ Source = $b; Relative = 'blocked\another.txt' }
        ) | Out-Null
    } catch { $failed = $true }
    Assert $failed 'new-file rollback induced'
    Assert (-not (Test-Path -LiteralPath $created)) 'newly installed file removed during rollback'
    Write-Output 'PASS rollback removes newly created files'

    Write-Output 'PASS ALL STAGE TRANSACTION TESTS (11 groups)'
} finally {
    if (Test-Path -LiteralPath $dir) { Remove-Item -LiteralPath $dir -Recurse -Force }
}
