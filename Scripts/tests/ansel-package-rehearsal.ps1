# Full-manifest stage rehearsal in build_test only. Dot-source after actual release manifest is built.
function Invoke-AnselPackageRehearsal {
    [CmdletBinding()]
    param(
        [Parameter(Mandatory=$true)][object[]]$Manifest,
        [Parameter(Mandatory=$true)][string]$RuntimeRoot,
        [Parameter(Mandatory=$true)][string]$SandboxRoot
    )
    $repo = Split-Path -Parent (Split-Path -Parent $PSScriptRoot)
    $safe = [IO.Path]::GetFullPath((Join-Path $repo 'build_test')).TrimEnd('\','/') + '\'
    $sandbox = [IO.Path]::GetFullPath($SandboxRoot).TrimEnd('\','/')
    if (-not $sandbox.StartsWith($safe, [StringComparison]::OrdinalIgnoreCase)) {
        throw 'Package rehearsal sandbox must be under build_test.'
    }
    if (Test-Path -LiteralPath $sandbox) { throw 'Package rehearsal sandbox must be new.' }
    $realRoot = [IO.Path]::GetFullPath($RuntimeRoot).TrimEnd('\','/')
    if (-not (Test-Path -LiteralPath $realRoot -PathType Container)) {
        throw 'Production root missing; rehearsal cannot establish baseline.'
    }
    if ($Manifest.Count -lt 1) { throw 'Empty Release manifest.' }
    $paths = [Collections.Generic.HashSet[string]]::new([StringComparer]::OrdinalIgnoreCase)
    $items = [Collections.Generic.List[object]]::new()
    foreach ($entry in $Manifest) {
        $relative = [string]$entry.Relative
        $source = [string]$entry.Source
        if ([IO.Path]::IsPathRooted($relative) -or [string]::IsNullOrWhiteSpace($relative)) {
            throw "Invalid Release destination: $relative"
        }
        $actual = [IO.Path]::GetFullPath((Join-Path $realRoot $relative))
        if (-not $actual.StartsWith($realRoot + '\',[StringComparison]::OrdinalIgnoreCase)) {
            throw "Release destination escapes Runtime: $relative"
        }
        if (-not $paths.Add($relative)) { throw "Duplicate Release destination: $relative" }
        if (-not (Test-Path -LiteralPath $source -PathType Leaf)) {
            throw "Missing Release source: $source"
        }
        if (Test-Path -LiteralPath $actual -PathType Container) {
            throw "Release destination is a directory: $relative"
        }
        $exists = Test-Path -LiteralPath $actual -PathType Leaf
        $sourceHash = (Get-FileHash -LiteralPath $source -Algorithm SHA256).Hash
        $currentHash = if ($exists) {
            (Get-FileHash -LiteralPath $actual -Algorithm SHA256).Hash
        } else { '' }
        $items.Add([pscustomobject]@{
            Relative=$relative; Source=[IO.Path]::GetFullPath($source)
            Runtime=$actual; Existed=$exists
            OriginalHash=$currentHash; ProposedHash=$sourceHash
        })
    }
    $successRoot = Join-Path $sandbox 'success-runtime'
    $failureRoot = Join-Path $sandbox 'failure-runtime'
    $successBackup = Join-Path $sandbox 'success-backup'
    $failureBackup = Join-Path $sandbox 'failure-backup'
    [IO.Directory]::CreateDirectory($successRoot) | Out-Null
    [IO.Directory]::CreateDirectory($failureRoot) | Out-Null
    $result = [ordered]@{
        status = 'FAILED'
        manifestCount = $items.Count
        changedCount = @($items | Where-Object { -not $_.Existed -or $_.OriginalHash -ne $_.ProposedHash }).Count
        originalFiles = @($items | Where-Object { $_.Existed }).Count
        syntheticSuccessVerified = $false
        syntheticFailureRolledBack = $false
        simulatedInterruptedRecoveryVerified = $false
        originalRuntimeUnchanged = $false
        sandbox = $sandbox
        testType = 'real-release-manifest-copied-to-test-owned-sandbox'
    }
    try {
        $manifest = @($items | ForEach-Object { @{ Source=$_.Source; Relative=$_.Relative } })
        foreach ($item in $items) {
            if (-not $item.Existed) { continue }
            foreach ($root in @($successRoot,$failureRoot)) {
                $target = Join-Path $root $item.Relative
                [IO.Directory]::CreateDirectory([IO.Path]::GetDirectoryName($target)) | Out-Null
                Copy-Item -LiteralPath $item.Runtime -Destination $target -ErrorAction Stop
                if ((Get-FileHash -LiteralPath $target -Algorithm SHA256).Hash -ne $item.OriginalHash) {
                    throw "Sandbox initial copy mismatch: $($item.Relative)"
                }
            }
        }
        $success = Invoke-AnselStageTransaction -Manifest $manifest -RuntimeRoot $successRoot -BackupRoot $successBackup
        if (-not $success.Verified -or $success.FileCount -ne $items.Count -or
            $success.AppliedCount -ne $result.changedCount) {
            throw 'Success transaction failed to acknowledge full package.'
        }
        foreach ($item in $items) {
            $target = Join-Path $successRoot $item.Relative
            if ((Get-FileHash -LiteralPath $target -Algorithm SHA256).Hash -ne $item.ProposedHash) {
                throw "Sandbox install differs from Source: $($item.Relative)"
            }
            if ($item.Existed) {
                $backed = Join-Path $successBackup $item.Relative
                if ((Get-FileHash -LiteralPath $backed -Algorithm SHA256).Hash -ne $item.OriginalHash) {
                    throw "Full-package backup corrupted: $($item.Relative)"
                }
            }
        }
        $result.syntheticSuccessVerified = $true
        Write-Host "PASS FULL_PACKAGE_SYNTHETIC_INSTALL_AND_BACKUP manifest=$($items.Count) actualWrites=$($success.AppliedCount)"

        # A test-only blocked destination fails after all real manifest files applied.
        $blocker = Join-Path $failureRoot 'blocked'
        [IO.File]::WriteAllText($blocker, 'deliberate-directory-blocker')
        $fakeSource = Join-Path $sandbox 'test-only-source.txt'
        [IO.File]::WriteAllText($fakeSource,'test-only-failure-injection')
        $failureManifest = @($manifest) + @(@{ Source=$fakeSource; Relative='blocked\child.txt' })
        $failed = $false
        try {
            Invoke-AnselStageTransaction -Manifest $failureManifest -RuntimeRoot $failureRoot -BackupRoot $failureBackup | Out-Null
        } catch {
            $failed = $true
            if ($_.Exception.Message -notmatch 'rolled back') {
                throw "Full-package rollback not confirmed: $($_.Exception.Message)"
            }
        }
        if (-not $failed) { throw 'Deliberately induced post-package failure did not occur.' }
        foreach ($item in $items) {
            $target = Join-Path $failureRoot $item.Relative
            if ($item.Existed) {
                if ((Get-FileHash -LiteralPath $target -Algorithm SHA256).Hash -ne $item.OriginalHash) {
                    throw "Full-package rollback hash mismatch: $($item.Relative)"
                }
            } elseif (Test-Path -LiteralPath $target) {
                throw "Rollback failed to remove newly created item: $($item.Relative)"
            }
        }
        if ([IO.File]::ReadAllText($blocker) -ne 'deliberate-directory-blocker') {
            throw 'Failure-injection blocker unexpectedly changed.'
        }
        $result.syntheticFailureRolledBack = $true
        Write-Host "PASS FULL_PACKAGE_SYNTHETIC_ROLLBACK files=$($items.Count)"

        # Simulated interruption after the whole package was copied but before
        # the commit marker could be persisted. Recovery is an explicit tool,
        # not automatically invoked against the real Runtime.
        . (Join-Path (Split-Path -Parent $PSScriptRoot) 'ansel-stage-recovery.ps1')
        $journalFile = Join-Path $successBackup 'transaction.json'
        if (-not (Test-Path -LiteralPath $journalFile -PathType Leaf)) {
            throw 'Staging did not write a durable recovery journal.'
        }
        $blockedCommitted = $false
        try {
            Invoke-AnselStageRecovery -JournalPath $journalFile -RuntimeRoot $successRoot -Apply | Out-Null
        } catch { $blockedCommitted = ($_.Exception.Message -match 'committed') }
        if (-not $blockedCommitted) { throw 'Recovery tool permitted rollback of committed stage without opt-in.' }
        # Only inside the test sandbox, simulate a crash before commit, then
        # replace a changed file with an intentionally incomplete byte sequence.
        Remove-Item -LiteralPath (Join-Path $successBackup 'stage-committed.marker') -Force
        $changed = @($items | Where-Object { -not $_.Existed -or $_.OriginalHash -ne $_.ProposedHash })
        if ($changed.Count -eq 0) { throw 'Cannot test partial-write recovery with no changed artifacts.' }
        $partial = Join-Path $successRoot $changed[0].Relative
        [IO.File]::WriteAllText($partial,'partial-write-from-simulated-interruption')
        $blockedPartial = $false
        try {
            Invoke-AnselStageRecovery -JournalPath $journalFile -RuntimeRoot $successRoot -Apply | Out-Null
        } catch { $blockedPartial = ($_.Exception.Message -match 'AcceptPartial') }
        if (-not $blockedPartial) { throw 'Recovery did not reject unexpected partial bytes without opt-in.' }
        $preview = Invoke-AnselStageRecovery -JournalPath $journalFile -RuntimeRoot $successRoot -AcceptPartial
        if ($preview.Apply) { throw 'Recovery preview unexpectedly applied changes.' }
        $restored = Invoke-AnselStageRecovery -JournalPath $journalFile -RuntimeRoot $successRoot -Apply -AcceptPartial
        if (-not $restored.Apply -or $restored.Files -ne $items.Count) {
            throw 'Simulated interrupted recovery did not acknowledge all entries.'
        }
        foreach ($item in $items) {
            $target = Join-Path $successRoot $item.Relative
            if ($item.Existed) {
                if ((Get-FileHash -LiteralPath $target -Algorithm SHA256).Hash -ne $item.OriginalHash) {
                    throw "Interrupted recovery checksum mismatch: $($item.Relative)"
                }
            } elseif (Test-Path -LiteralPath $target) {
                throw "Interrupted recovery did not remove created file: $($item.Relative)"
            }
        }
        $result.simulatedInterruptedRecoveryVerified = $true
        Write-Host "PASS SIMULATED_INTERRUPTED_STAGE_MANUAL_RECOVERY files=$($items.Count)"

        foreach ($item in $items) {
            $exists = Test-Path -LiteralPath $item.Runtime -PathType Leaf
            if ($exists -ne $item.Existed) { throw "Real Runtime file presence changed: $($item.Relative)" }
            if ($exists -and (Get-FileHash -LiteralPath $item.Runtime -Algorithm SHA256).Hash -ne $item.OriginalHash) {
                throw "Real Runtime changed during rehearsal: $($item.Relative)"
            }
        }
        $result.originalRuntimeUnchanged = $true
        $result.status = 'PASS'
        Write-Host 'PASS FULL_PACKAGE_REAL_RUNTIME_HASHES_UNCHANGED'
    } finally {
        # Keep audit JSON, not 2 heavyweight replicas of Native binaries.
        foreach ($root in @($successRoot,$failureRoot,$successBackup,$failureBackup)) {
            if (Test-Path -LiteralPath $root) { Remove-Item -LiteralPath $root -Recurse -Force -ErrorAction Stop }
        }
        $report = Join-Path $sandbox 'result.json'
        ($result | ConvertTo-Json -Depth 5) | Set-Content -LiteralPath $report -Encoding UTF8
        Write-Host "PACKAGE_REHEARSAL_REPORT=$report"
    }
    return [pscustomobject]$result
}
