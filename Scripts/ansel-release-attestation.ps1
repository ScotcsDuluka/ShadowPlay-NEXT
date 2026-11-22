# Snapshot gate for an *explicitly authorized* stage of the coherent release.
# Checks Source, Runtime and release-tool SHA hashes from a successful rehearsal.
# Local attestation is NOT a cryptographic signature or deployment authorization.
function Get-AnselReleaseToolingHashes {
    [CmdletBinding()]
    param([Parameter(Mandatory=$true)][string]$ToolingRoot)
    $root = [IO.Path]::GetFullPath($ToolingRoot)
    $files = @(
        'build-ansel.ps1',
        'ansel-stage-transaction.ps1',
        'ansel-release-attestation.ps1',
        'ansel-stage-recovery.ps1',
        'tests\ansel-package-rehearsal.ps1'
    )
    $hashes = [ordered]@{}
    foreach ($relative in $files) {
        $path = Join-Path $root $relative
        if (-not (Test-Path -LiteralPath $path -PathType Leaf)) {
            throw "ATTESTATION_FAIL release tool missing: $relative"
        }
        $hashes[$relative] = (Get-FileHash -LiteralPath $path -Algorithm SHA256).Hash
    }
    return $hashes
}
function Assert-AnselReleaseAttestation {
    [CmdletBinding()]
    param(
        [Parameter(Mandatory=$true)][object[]]$Manifest,
        [Parameter(Mandatory=$true)][string]$RuntimeRoot,
        [Parameter(Mandatory=$true)][string]$AttestationPath,
        [Parameter(Mandatory=$true)][string]$ExpectedGitHead,
        [Parameter(Mandatory=$true)][string]$RehearsalRoot,
        [Parameter(Mandatory=$true)][string]$ToolingRoot
    )
    if($Manifest.Count -lt 1){throw 'ATTESTATION_FAIL empty release manifest'}
    $allowed=[IO.Path]::GetFullPath($RehearsalRoot).TrimEnd('\','/')+'\'
    $file=[IO.Path]::GetFullPath($AttestationPath)
    if(-not $file.StartsWith($allowed,[StringComparison]::OrdinalIgnoreCase) -or
       [IO.Path]::GetFileName($file) -ine 'manifest-attestation.json'){
        throw 'ATTESTATION_FAIL file must be a release rehearsal manifest under build_test'
    }
    if(-not(Test-Path -LiteralPath $file -PathType Leaf)){throw 'ATTESTATION_FAIL file missing'}
    $resultFile=Join-Path (Split-Path -Parent $file) 'result.json'
    if(-not(Test-Path -LiteralPath $resultFile -PathType Leaf)){throw 'ATTESTATION_FAIL matching rehearsal result missing'}
    try{
        $proof=Get-Content -LiteralPath $file -Raw | ConvertFrom-Json
        $result=Get-Content -LiteralPath $resultFile -Raw | ConvertFrom-Json
    }catch{
        throw "ATTESTATION_FAIL invalid JSON: $($_.Exception.Message)"
    }
    if($proof.schemaVersion -ne 2 -or $proof.rehearsalPassed -ne $true -or
       $result.status -ne 'PASS' -or $result.syntheticSuccessVerified -ne $true -or
       $result.syntheticFailureRolledBack -ne $true -or
       $result.simulatedInterruptedRecoveryVerified -ne $true -or
       $result.originalRuntimeUnchanged -ne $true){
        throw 'ATTESTATION_FAIL rehearsal success/rollback/recovery incomplete'
    }
    # Git HEAD alone cannot protect dirty, uncommitted release scripts.
    # Verify all release/rollback tooling hashes, not only the deploy payload.
    $actualTools = Get-AnselReleaseToolingHashes -ToolingRoot $ToolingRoot
    if($null -eq $proof.toolingHashes -or
       @($proof.toolingHashes.PSObject.Properties).Count -ne $actualTools.Count){
        throw 'ATTESTATION_FAIL release tooling manifest missing/incorrect'
    }
    foreach($tool in $actualTools.Keys){
        $pinnedTool=$proof.toolingHashes.PSObject.Properties[$tool]
        if($null -eq $pinnedTool -or [string]$pinnedTool.Value -ine [string]$actualTools[$tool]){
            throw "ATTESTATION_FAIL release tooling hash changed after rehearsal: $tool"
        }
    }
    $head=[string]$ExpectedGitHead
    if($head -notmatch '^[a-fA-F0-9]{40}$' -or
       [string]$proof.gitHead -ine $head){
        throw 'ATTESTATION_FAIL Git HEAD changed after rehearsal'
    }
    try{
        $age=[DateTimeOffset]::UtcNow-[DateTimeOffset]::Parse([string]$proof.generatedUtc)
    }catch{
        throw 'ATTESTATION_FAIL invalid attestation timestamp'
    }
    if($age.TotalSeconds -lt -120 -or $age.TotalHours -gt 12){
        throw 'ATTESTATION_FAIL attestation too old/future; rerun release rehearsal'
    }
    if($proof.runtimeProcesses -ne 0 -or $proof.diskHeadroomReady -ne $true){
        throw 'ATTESTATION_FAIL prior plan had running Runtime processes or inadequate disk space'
    }
    $records=@($proof.entries)
    if($records.Count -ne $Manifest.Count -or $proof.manifestCount -ne $Manifest.Count -or
       $result.manifestCount -ne $Manifest.Count){
        throw 'ATTESTATION_FAIL manifest count differs'
    }
    $root=[IO.Path]::GetFullPath($RuntimeRoot).TrimEnd('\','/')
    $pathSet=[Collections.Generic.HashSet[string]]::new([StringComparer]::OrdinalIgnoreCase)
    $recordMap=[Collections.Generic.Dictionary[string,object]]::new([StringComparer]::OrdinalIgnoreCase)
    foreach($entry in $records){
        $relative=[string]$entry.relative
        if([string]::IsNullOrWhiteSpace($relative) -or [IO.Path]::IsPathRooted($relative) -or
           $recordMap.ContainsKey($relative)){
            throw 'ATTESTATION_FAIL duplicate/invalid recorded file path'
        }
        $recordMap.Add($relative,$entry)
        $canonical=[IO.Path]::GetFullPath((Join-Path $root $relative))
        if(-not $canonical.StartsWith($root+'\',[StringComparison]::OrdinalIgnoreCase)){
            throw 'ATTESTATION_FAIL attested path escapes Runtime'
        }
    }
    $changed=0
    foreach($item in $Manifest){
        $relative=[string]$item.Relative
        if(-not $pathSet.Add($relative) -or -not $recordMap.ContainsKey($relative)){
            throw "ATTESTATION_FAIL unrecognized/duplicate package path: $relative"
        }
        $destination=[IO.Path]::GetFullPath((Join-Path $root $relative))
        if(-not $destination.StartsWith($root+'\',[StringComparison]::OrdinalIgnoreCase)){
            throw "ATTESTATION_FAIL manifest destination escapes Runtime: $relative"
        }
        $source=[string]$item.Source
        if(-not(Test-Path -LiteralPath $source -PathType Leaf)){
            throw "ATTESTATION_FAIL source missing: $relative"
        }
        $entry=$recordMap[$relative]
        $sourceHash=(Get-FileHash -LiteralPath $source -Algorithm SHA256).Hash
        if([string]$entry.proposedHash -ine $sourceHash){
            throw "ATTESTATION_FAIL source hash changed after rehearsal: $relative"
        }
        $exists=Test-Path -LiteralPath $destination -PathType Leaf
        if($exists -ne [bool]$entry.existed){
            throw "ATTESTATION_FAIL Runtime file presence changed: $relative"
        }
        $runtimeHash=if($exists){(Get-FileHash -LiteralPath $destination -Algorithm SHA256).Hash}else{''}
        if([string]$entry.runtimeHash -ine $runtimeHash){
            throw "ATTESTATION_FAIL Runtime file changed after rehearsal: $relative"
        }
        $isChanged=-not $exists -or $sourceHash -ne $runtimeHash
        if([bool]$entry.changed -ne $isChanged){
            throw "ATTESTATION_FAIL changed flag mismatch: $relative"
        }
        if($isChanged){$changed++}
    }
    if($changed -ne $proof.changedCount -or $changed -ne $result.changedCount){
        throw 'ATTESTATION_FAIL changed-file count differs'
    }
    Write-Host "PASS RELEASE_ATTESTATION_FRESH_AND_IDENTICAL files=$($Manifest.Count) changed=$changed sha256=verified"
    return [pscustomobject]@{Verified=$true;FileCount=$Manifest.Count;ChangedCount=$changed;GitHead=$head;Entries=$records}
}
