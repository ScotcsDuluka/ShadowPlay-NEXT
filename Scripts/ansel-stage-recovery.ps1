# Manual recovery for an interrupted Ansel/Host stage. Dot-source, then pass
# -JournalPath and the exact authorized -RuntimeRoot.
# Without -Apply this is READ-ONLY. Never automatically restore Production.
function Invoke-AnselStageRecovery {
    [CmdletBinding()]
    param(
        [Parameter(Mandatory=$true)][string]$JournalPath,
        [Parameter(Mandatory=$true)][string]$RuntimeRoot,
        [switch]$Apply,
        [switch]$AllowCommitted,
        [switch]$AcceptPartial
    )
    $journalFile = [IO.Path]::GetFullPath($JournalPath)
    if ([IO.Path]::GetFileName($journalFile) -ine 'transaction.json') {
        throw 'Expected a transaction.json journal.'
    }
    if (-not (Test-Path -LiteralPath $journalFile -PathType Leaf)) {
        throw "Recovery journal does not exist: $journalFile"
    }
    $backupRoot = [IO.Path]::GetDirectoryName($journalFile).TrimEnd('\','/')
    $root = [IO.Path]::GetFullPath($RuntimeRoot).TrimEnd('\','/')
    $rootBoundary = $root + '\'
    if (-not (Test-Path -LiteralPath $root -PathType Container)) {
        throw 'Recovery Runtime directory missing.'
    }
    if ($backupRoot.StartsWith($rootBoundary,[StringComparison]::OrdinalIgnoreCase)) {
        throw 'Recovery backup must be outside of Runtime root.'
    }
    $journal = Get-Content -LiteralPath $journalFile -Raw | ConvertFrom-Json
    if ($journal.schemaVersion -ne 1) { throw 'Unsupported staging journal schema.' }
    if ([IO.Path]::GetFullPath([string]$journal.runtimeRoot).TrimEnd('\','/') -ine $root) {
        throw 'Recovery journal Runtime root does not match the requested root.'
    }
    if ([IO.Path]::GetFullPath([string]$journal.backupRoot).TrimEnd('\','/') -ine $backupRoot) {
        throw 'Recovery journal backup root mismatch.'
    }
    if ($null -eq $journal.entries -or @($journal.entries).Count -lt 1) {
        throw 'Recovery journal contains no files.'
    }

    $committedMarker = Join-Path $backupRoot 'stage-committed.marker'
    if (Test-Path -LiteralPath $committedMarker -PathType Leaf) {
        if (-not $AllowCommitted) {
            throw 'Transaction was committed. Refusing rollback without explicit -AllowCommitted.'
        }
    }
    $seen = [Collections.Generic.HashSet[string]]::new([StringComparer]::OrdinalIgnoreCase)
    $entries = [Collections.Generic.List[object]]::new()
    foreach ($entry in @($journal.entries)) {
        $relative = [string]$entry.relative
        if ([string]::IsNullOrWhiteSpace($relative) -or [IO.Path]::IsPathRooted($relative)) {
            throw "Invalid recovery relative path: $relative"
        }
        $target = [IO.Path]::GetFullPath((Join-Path $root $relative))
        $backed = [IO.Path]::GetFullPath((Join-Path $backupRoot $relative))
        if (-not $target.StartsWith($rootBoundary,[StringComparison]::OrdinalIgnoreCase) -or
            -not $backed.StartsWith($backupRoot + '\',[StringComparison]::OrdinalIgnoreCase)) {
            throw "Recovery path escapes an authorized directory: $relative"
        }
        if (-not $seen.Add($target)) { throw "Duplicate recovery destination: $relative" }
        $existed = [bool]$entry.existed
        $oldHash = [string]$entry.oldHash
        $newHash = [string]$entry.proposedHash
        if ($newHash -notmatch '^[0-9a-fA-F]{64}$') { throw "Malformed proposed hash: $relative" }
        if ($existed) {
            if ($oldHash -notmatch '^[0-9a-fA-F]{64}$') { throw "Malformed original hash: $relative" }
            if (-not (Test-Path -LiteralPath $backed -PathType Leaf)) {
                throw "Required recovery backup missing: $relative"
            }
            if ((Get-FileHash -LiteralPath $backed -Algorithm SHA256).Hash -ne $oldHash) {
                throw "Recovery backup hash mismatch: $relative"
            }
        } elseif ($oldHash -ne '') {
            throw "Unexpected original hash for new file: $relative"
        }
        if (Test-Path -LiteralPath $target -PathType Container) {
            throw "Recovery destination is an existing directory: $relative"
        }
        $currentlyExists = Test-Path -LiteralPath $target -PathType Leaf
        $currentHash = if ($currentlyExists) {
            (Get-FileHash -LiteralPath $target -Algorithm SHA256).Hash
        } else { '' }
        if ($currentlyExists -and $currentHash -notin @($oldHash,$newHash) -and -not $AcceptPartial) {
            throw "Unexpected/partial runtime hash at $relative; require explicit -AcceptPartial after inspection."
        }
        $entries.Add([pscustomobject]@{
            Relative=$relative; Destination=$target; Backup=$backed
            Existed=$existed; OriginalHash=$oldHash
        })
    }
    # No data change before all entries/backup SHA hashes have been validated.
    $report = [pscustomobject]@{
        Files=$entries.Count
        Journal=$journalFile
        Runtime=$root
        Apply=[bool]$Apply
        Committed=[bool](Test-Path -LiteralPath $committedMarker -PathType Leaf)
        AcceptPartial=[bool]$AcceptPartial
    }
    if (-not $Apply) {
        Write-Host "RECOVERY_PLAN_ONLY files=$($entries.Count) committed=$($report.Committed) no changes"
        return $report
    }

    $running = @(Get-CimInstance Win32_Process -ErrorAction Stop | Where-Object {
        if (-not $_.ExecutablePath) { return $false }
        try {
            $path = [IO.Path]::GetFullPath([string]$_.ExecutablePath)
            return $path.StartsWith($rootBoundary,[StringComparison]::OrdinalIgnoreCase)
        } catch { return $false }
    })
    if ($running.Count -gt 0) {
        throw "Refusing recovery while Runtime processes run: PID $($running[0].ProcessId)"
    }
    for ($i=$entries.Count-1; $i -ge 0; $i--) {
        $entry = $entries[$i]
        if ($entry.Existed) {
            [IO.Directory]::CreateDirectory([IO.Path]::GetDirectoryName($entry.Destination)) | Out-Null
            Copy-Item -LiteralPath $entry.Backup -Destination $entry.Destination -Force -ErrorAction Stop
            if ((Get-FileHash -LiteralPath $entry.Destination -Algorithm SHA256).Hash -ne $entry.OriginalHash) {
                throw "Restored Runtime checksum mismatch: $($entry.Relative)"
            }
        } elseif (Test-Path -LiteralPath $entry.Destination -PathType Leaf) {
            Remove-Item -LiteralPath $entry.Destination -Force -ErrorAction Stop
        }
    }
    [IO.File]::WriteAllText((Join-Path $backupRoot 'stage-manually-restored.marker'),
        [DateTime]::UtcNow.ToString('o'))
    Write-Host "PASS MANUAL_ANSEL_STAGE_RECOVERY files=$($entries.Count)"
    return $report
}
