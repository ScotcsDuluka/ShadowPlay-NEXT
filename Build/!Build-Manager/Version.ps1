#requires -Version 5.1
function Get-SpnVersion([string]$Directory) {
    $markers = @(Get-ChildItem -LiteralPath $Directory -File -Force | Where-Object Name -Match '^\d+\.\d+\.\d+\.\d+-\[[A-Za-z0-9][A-Za-z0-9_-]*\]$')
    if ($markers.Count -ne 1) { throw "Expected exactly one version marker; found $($markers.Count)" }
    $name = $markers[0].Name
    if ($name -notmatch '^(\d+)\.(\d+)\.(\d+)\.(\d+)-\[([A-Za-z0-9][A-Za-z0-9_-]*)\]$') { throw 'Invalid marker' }
    $v = @([int]$Matches[1],[int]$Matches[2],[int]$Matches[3],[int]$Matches[4])
    $tag = $Matches[5]
    foreach ($n in $v) { if ($n -lt 0 -or $n -gt 65535) { throw 'Version component outside Windows file version range' } }
    if ($v[2] -ge 65535) { throw 'Build component exhausted' }
    $next = @($v[0],$v[1],($v[2]+1),$v[3])
    [pscustomobject]@{ Marker=$name; Version=($v -join '.'); Tag=$tag; NextVersion=($next -join '.'); NextMarker=('{0}-[{1}]' -f ($next -join '.'),$tag); ProductFolder=('{0} [{1}]' -f ($v -join '.'),$tag) }
}


# One transaction per build operation. Nested module builds share its candidate.
# The actual marker moves only after every command in the operation succeeds.
function Get-SpnBuildVersion([string]$Directory) {
    $state=Get-SpnVersion $Directory
    if($null -ne $SpnBuildTransaction -and $SpnBuildTransaction.Root -eq ([IO.Path]::GetFullPath($Directory))) {
        if($state.Marker -ne $SpnBuildTransaction.Original){throw 'Build marker changed during transaction'}
        $state.Version=$SpnBuildTransaction.Version
    }
    return $state
}
# Finalize the new local Ro.Build metadata only after the canonical marker is committed.
# The installed Container still uses its existing trusted ro.build; the creator stages ro.build.new.
function Invoke-SpnRoBuildFinalizer([string]$BuildRoot) {
    $full=[IO.Path]::GetFullPath($BuildRoot)
    if($full -ne 'A:\ShadowPlay-NEXT\Production\Build'){return}
    $creator=Join-Path $full 'Ro.Build\Tools\Create-RoBuild.ps1'
    if(!(Test-Path -LiteralPath $creator -PathType Leaf)){throw 'Ro.Build finalizer missing after successful build'}
    $pwsh=Get-Command pwsh -CommandType Application -ErrorAction Stop | Select-Object -First 1
    & $pwsh.Source -NoLogo -NoProfile -NonInteractive -File $creator
    if($LASTEXITCODE -ne 0){throw 'Build version committed, but Ro.Build finalization failed; inspect the error before packaging'}
    Write-Output 'RO.BUILD FINALIZED: verified staged metadata'
}
function Invoke-SpnVersionedBuild([string]$BuildRoot,[scriptblock]$Build) {
    $canonical=[IO.Path]::GetFullPath($BuildRoot)
    if($null -ne $SpnBuildTransaction) {
        if($SpnBuildTransaction.Root -ne $canonical){throw 'Nested build root differs'}
        & $Build
        return
    }
    $lockDirectory=Join-Path $canonical '!Build-Manager\Staging'
    [IO.Directory]::CreateDirectory($lockDirectory) | Out-Null
    $lockPath=Join-Path $lockDirectory 'shared-version.lock'
    $lock=[IO.File]::Open($lockPath,[IO.FileMode]::OpenOrCreate,[IO.FileAccess]::ReadWrite,[IO.FileShare]::None)
    $previous=$env:SPN_BUILD_VERSION
    try {
        $initial=Get-SpnVersion $canonical
        $SpnBuildTransaction=[pscustomobject]@{Root=$canonical;Original=$initial.Marker;Version=$initial.NextVersion}
        $env:SPN_BUILD_VERSION=$initial.NextVersion
        & $Build
        $after=Get-SpnVersion $canonical
        if($after.Marker -ne $initial.Marker){throw 'Build marker changed during transaction'}
        [IO.File]::Move((Join-Path $canonical $initial.Marker),(Join-Path $canonical $initial.NextMarker))
        Write-Output ("BUILD VERSION COMMITTED: "+$initial.NextVersion)
        Invoke-SpnRoBuildFinalizer $canonical
    } finally {
        $env:SPN_BUILD_VERSION=$previous
        $lock.Dispose()
    }
}