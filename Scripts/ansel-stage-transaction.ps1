# Failure-recoverable file staging. Dot-source and invoke only after offline validation.
# Runtime replacement is NOT crash-atomic; failures during this process are rolled back.
function Invoke-AnselStageTransaction {
    [CmdletBinding()]
    param(
        [Parameter(Mandatory = $true)][object[]]$Manifest,
        [Parameter(Mandatory = $true)][string]$RuntimeRoot,
        [Parameter(Mandatory = $true)][string]$BackupRoot,
        [switch]$PlanOnly,
        [object[]]$PinnedSnapshot
    )

    $root = [IO.Path]::GetFullPath($RuntimeRoot).TrimEnd('\', '/')
    $rootBoundary = $root + [IO.Path]::DirectorySeparatorChar
    $backup = [IO.Path]::GetFullPath($BackupRoot).TrimEnd('\', '/')
    $backupBoundary = $backup + [IO.Path]::DirectorySeparatorChar
    if ($backupBoundary.StartsWith($rootBoundary, [StringComparison]::OrdinalIgnoreCase)) {
        throw 'Backup directory must be outside the runtime root.'
    }
    if (Test-Path -LiteralPath $backup) {
        throw "Backup path already exists: $backup"
    }
    if (-not (Test-Path -LiteralPath $root -PathType Container)) {
        throw "Runtime root does not exist: $root"
    }
    if ($Manifest.Count -lt 1) { throw 'Empty staging manifest.' }

    $seen = [Collections.Generic.HashSet[string]]::new([StringComparer]::OrdinalIgnoreCase)
    $entries = [Collections.Generic.List[object]]::new()
    foreach ($item in $Manifest) {
        $relative = [string]$item.Relative
        $source = [string]$item.Source
        if ([string]::IsNullOrWhiteSpace($relative) -or [IO.Path]::IsPathRooted($relative)) {
            throw "Invalid staging destination: $relative"
        }
        if (-not (Test-Path -LiteralPath $source -PathType Leaf)) {
            throw "Staging source missing: $source"
        }
        $dest = [IO.Path]::GetFullPath((Join-Path $root $relative))
        if (-not $dest.StartsWith($rootBoundary, [StringComparison]::OrdinalIgnoreCase)) {
            throw "Staging path escapes runtime root: $relative"
        }
        if (-not $seen.Add($dest)) { throw "Duplicate staging destination: $relative" }
        if (Test-Path -LiteralPath $dest -PathType Container) {
            throw "Staging destination is a directory: $dest"
        }
        $existed = Test-Path -LiteralPath $dest -PathType Leaf
        $oldHash = if ($existed) { (Get-FileHash -LiteralPath $dest -Algorithm SHA256).Hash } else { '' }
        $entries.Add([pscustomobject]@{
            Relative = $relative; Source = [IO.Path]::GetFullPath($source)
            Destination = $dest; Existed = $existed; OldHash = $oldHash
            SourceHash = (Get-FileHash -LiteralPath $source -Algorithm SHA256).Hash
            Backup = [IO.Path]::GetFullPath((Join-Path $backup $relative))
            Prepared = [IO.Path]::GetFullPath((Join-Path $backup (Join-Path '.prepared' $relative)))
        })
    }

    # Bind transaction preflight to the attested exact SHA snapshot. Without
    # this, a concurrent agent edit BETWEEN attestation validation and the
    # initial SourceHash calculation could silently publish an unreviewed build.
    if ($null -ne $PinnedSnapshot) {
        if ($PinnedSnapshot.Count -ne $entries.Count) {
            throw 'ATTESTATION_FAIL pinned manifest count changed before staging'
        }
        $pinnedMap = [Collections.Generic.Dictionary[string,object]]::new([StringComparer]::OrdinalIgnoreCase)
        foreach ($pinned in $PinnedSnapshot) {
            $relative = [string]$pinned.relative
            if ([string]::IsNullOrWhiteSpace($relative) -or $pinnedMap.ContainsKey($relative)) {
                throw 'ATTESTATION_FAIL invalid/duplicate pinned manifest destination'
            }
            $pinnedMap.Add($relative,$pinned)
        }
        foreach ($entry in $entries) {
            if (-not $pinnedMap.ContainsKey($entry.Relative)) {
                throw "ATTESTATION_FAIL unexpected release entry: $($entry.Relative)"
            }
            $expected = $pinnedMap[$entry.Relative]
            if ($entry.SourceHash -ine [string]$expected.proposedHash -or
                $entry.OldHash -ine [string]$expected.runtimeHash -or
                $entry.Existed -ne [bool]$expected.existed) {
                throw "ATTESTATION_FAIL Source/Runtime changed during handoff: $($entry.Relative)"
            }
        }
    }

    # Account for BOTH prepared payload copies and backups before touching
    # any destination. Add a conservative 32 MiB buffer for filesystem overhead.
    $preparedBytes = [long]0
    $backupBytes = [long]0
    $runtimeGrowthBytes = [long]0
    foreach ($entry in $entries) {
        $newSize = [long]([IO.FileInfo]::new($entry.Source)).Length
        $oldSize = if ($entry.Existed) { [long]([IO.FileInfo]::new($entry.Destination)).Length } else { [long]0 }
        $preparedBytes += $newSize
        $backupBytes += $oldSize
        if ($newSize -gt $oldSize) { $runtimeGrowthBytes += ($newSize - $oldSize) }
    }
    $backupRequired = $preparedBytes + $backupBytes + [long](32MB)
    $runtimeRequired = $runtimeGrowthBytes + [long](16MB)
    $backupVolume = [IO.Path]::GetPathRoot($backup)
    $runtimeVolume = [IO.Path]::GetPathRoot($root)
    $availableBackup = [long]([IO.DriveInfo]::new($backupVolume)).AvailableFreeSpace
    $availableRuntime = [long]([IO.DriveInfo]::new($runtimeVolume)).AvailableFreeSpace
    $sameVolume = $backupVolume.Equals($runtimeVolume,[StringComparison]::OrdinalIgnoreCase)
    $spaceRequired = if ($sameVolume) { $backupRequired + $runtimeRequired } else { $backupRequired }
    $spaceReady = $availableBackup -ge $spaceRequired -and ($sameVolume -or $availableRuntime -ge $runtimeRequired)

    # Do not copy NodeAPI/OSC binaries while ANY process from this runtime runs.
    # No process is stopped here; operators must arrange a safe maintenance window.
    $running = @(Get-CimInstance Win32_Process -ErrorAction Stop | Where-Object {
        if (-not $_.ExecutablePath) { return $false }
        # WMI may return an 8.3/short executable path even when Root is long.
        # GetFullPath expands existing short parent segments before comparison.
        try {
            $processPath = [IO.Path]::GetFullPath([string]$_.ExecutablePath)
            return $processPath.StartsWith($rootBoundary, [StringComparison]::OrdinalIgnoreCase)
        } catch {
            return $false
        }
    })
    if ($PlanOnly) {
        return [pscustomobject]@{
            FileCount = $entries.Count
            DiskSpace = [pscustomobject]@{
                PreparedBytes = $preparedBytes
                BackupBytes = $backupBytes
                BackupVolumeFreeBytes = $availableBackup
                EstimatedMinimumBytes = $spaceRequired
                Sufficient = $spaceReady
            }
            RunningPids = @($running | ForEach-Object { $_.ProcessId })
            Files = @($entries | ForEach-Object {
                [pscustomobject]@{
                    Relative = $_.Relative
                    Existed = $_.Existed
                    Changed = (-not $_.Existed) -or ($_.SourceHash -ne $_.OldHash)
                    SourceHash = $_.SourceHash
                    CurrentHash = $_.OldHash
                }
            })
        }
    }
    # A new release must not bury an older interrupted Ansel transaction.
    # A prior journal without a commit or verified manual-restore marker
    # indicates that the installed Runtime may contain a partial version.
    # Never auto-recover; make the operator inspect and explicitly restore it.
    $historyParent = [IO.Path]::GetDirectoryName($backup)
    if (Test-Path -LiteralPath $historyParent -PathType Container) {
        foreach ($historyDir in @(Get-ChildItem -LiteralPath $historyParent -Directory -Filter 'ansel-*' -ErrorAction Stop)) {
            if ($historyDir.FullName -ieq $backup) { continue }
            $previousJournal = Join-Path $historyDir.FullName 'transaction.json'
            if (-not (Test-Path -LiteralPath $previousJournal -PathType Leaf)) { continue }
            if (Test-Path -LiteralPath (Join-Path $historyDir.FullName 'stage-committed.marker') -PathType Leaf) { continue }
            if (Test-Path -LiteralPath (Join-Path $historyDir.FullName 'stage-manually-restored.marker') -PathType Leaf) { continue }
            try {
                $previous = Get-Content -LiteralPath $previousJournal -Raw -ErrorAction Stop | ConvertFrom-Json -ErrorAction Stop
                $previousRoot = [IO.Path]::GetFullPath([string]$previous.runtimeRoot).TrimEnd('\','/')
            } catch {
                throw "INCOMPLETE_STAGE_JOURNAL: unreadable Ansel recovery journal $previousJournal. Inspect manually before staging."
            }
            if ($previousRoot -ieq $root) {
                throw "INCOMPLETE_STAGE_JOURNAL: unfinished Ansel release $previousJournal. Run explicit recovery inspection first; refusing a new Stage."
            }
        }
    }
    if ($running.Count -gt 0) {
        throw "Refusing to stage while runtime processes are running (PID $($running[0].ProcessId))."
    }
    if (-not $spaceReady) {
        throw "Insufficient disk headroom for prepared files and backups: required=$spaceRequired available=$availableBackup"
    }

    foreach ($item in $entries) {
        if ($item.Existed -and [IO.Path]::GetExtension($item.Destination) -ieq '.dll') {
            $handle = [IO.File]::Open($item.Destination, [IO.FileMode]::Open,
                [IO.FileAccess]::ReadWrite, [IO.FileShare]::Read)
            $handle.Dispose()
        }
    }

    # Prepare every source and back up every destination BEFORE touching runtime.
    [IO.Directory]::CreateDirectory($backup) | Out-Null
    foreach ($item in $entries) {
        [IO.Directory]::CreateDirectory([IO.Path]::GetDirectoryName($item.Prepared)) | Out-Null
        Copy-Item -LiteralPath $item.Source -Destination $item.Prepared -ErrorAction Stop
        if ((Get-FileHash -LiteralPath $item.Prepared -Algorithm SHA256).Hash -ne $item.SourceHash) {
            throw "Prepared file failed checksum: $($item.Relative)"
        }
        if ($item.Existed) {
            [IO.Directory]::CreateDirectory([IO.Path]::GetDirectoryName($item.Backup)) | Out-Null
            Copy-Item -LiteralPath $item.Destination -Destination $item.Backup -ErrorAction Stop
            if ((Get-FileHash -LiteralPath $item.Backup -Algorithm SHA256).Hash -ne $item.OldHash) {
                throw "Backup failed checksum: $($item.Relative)"
            }
        }
    }

    # Persist a recovery journal after ALL old binaries have been backed up,
    # but BEFORE touching any Runtime destination. If PowerShell/the process
    # crashes mid-copy, this describes the complete original state. A journal
    # is recoverable, not an atomic guarantee against abrupt power loss.
    $journalPath = Join-Path $backup 'transaction.json'
    $journal = [ordered]@{
        schemaVersion = 1
        runtimeRoot = $root
        backupRoot = $backup
        createdUtc = [DateTime]::UtcNow.ToString('o')
        entries = @($entries | ForEach-Object {
            [pscustomobject]@{
                relative = $_.Relative
                existed = $_.Existed
                oldHash = $_.OldHash
                proposedHash = $_.SourceHash
            }
        })
    }
    [IO.File]::WriteAllText($journalPath, ($journal | ConvertTo-Json -Depth 7), [Text.UTF8Encoding]::new($false))
    if (-not (Test-Path -LiteralPath $journalPath -PathType Leaf)) {
        throw 'Could not persist crash-recovery journal before staging.'
    }

    $applied = [Collections.Generic.List[object]]::new()
    try {
        foreach ($item in $entries) {
            # Fail closed if another writer changed a target after the backup.
            $stillExists = Test-Path -LiteralPath $item.Destination -PathType Leaf
            if ($stillExists -ne $item.Existed) { throw "Runtime changed during stage: $($item.Relative)" }
            if ($stillExists -and (Get-FileHash -LiteralPath $item.Destination -Algorithm SHA256).Hash -ne $item.OldHash) {
                throw "Runtime hash changed during stage: $($item.Relative)"
            }
            # Re-check every destination, but only REPLACE changed artifacts.
            # The 22-file manifest often has 15 identical files; rewriting
            # those unnecessarily extends the maintenance window and risk.
            if ($item.Existed -and $item.OldHash -eq $item.SourceHash) { continue }
            # Mark before the copy: even a partial failed write is recoverable.
            $applied.Add($item)
            [IO.Directory]::CreateDirectory([IO.Path]::GetDirectoryName($item.Destination)) | Out-Null
            Copy-Item -LiteralPath $item.Prepared -Destination $item.Destination -Force -ErrorAction Stop
            if ((Get-FileHash -LiteralPath $item.Destination -Algorithm SHA256).Hash -ne $item.SourceHash) {
                throw "Installed file failed checksum: $($item.Relative)"
            }
        }
        # Created only AFTER every destination passes checksum verification.
        [IO.File]::WriteAllText((Join-Path $backup 'stage-committed.marker'),[DateTime]::UtcNow.ToString('o'))
    } catch {
        $failure = $_.Exception.Message
        $rollbackErrors = [Collections.Generic.List[string]]::new()
        for ($i = $applied.Count - 1; $i -ge 0; $i--) {
            $item = $applied[$i]
            try {
                if ($item.Existed) {
                    Copy-Item -LiteralPath $item.Backup -Destination $item.Destination -Force -ErrorAction Stop
                    if ((Get-FileHash -LiteralPath $item.Destination -Algorithm SHA256).Hash -ne $item.OldHash) {
                        throw 'Restored checksum mismatch.'
                    }
                } elseif (Test-Path -LiteralPath $item.Destination -PathType Leaf) {
                    Remove-Item -LiteralPath $item.Destination -Force -ErrorAction Stop
                }
            } catch {
                $rollbackErrors.Add("$($item.Relative): $($_.Exception.Message)")
            }
        }
        if ($rollbackErrors.Count -gt 0) {
            [IO.File]::WriteAllText((Join-Path $backup 'stage-rollback-incomplete.marker'),$rollbackErrors -join [Environment]::NewLine)
            throw "Staging failed: $failure. ROLLBACK INCOMPLETE: $($rollbackErrors -join '; '). Backup: $backup"
        }
        [IO.File]::WriteAllText((Join-Path $backup 'stage-rolled-back.marker'),[DateTime]::UtcNow.ToString('o'))
        throw "Staging failed and applied files were rolled back: $failure. Backup: $backup"
    }

    return [pscustomobject]@{
        FileCount = $entries.Count
        AppliedCount = $applied.Count
        BackupRoot = $backup
        RuntimeRoot = $root
        Verified = $true
    }
}
