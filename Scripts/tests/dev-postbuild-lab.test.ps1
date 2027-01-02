# Isolated invocation test for existing Version.ps1 transaction.
# Overrides only the LAB test finalizer in this process. No real ro.build, services, keys or product authorization.
$ErrorActionPreference = 'Stop'
$worktree = [IO.Path]::GetFullPath((Join-Path $PSScriptRoot '..\..'))
if ($worktree -ne 'A:\ShadowPlay-NEXT\Local-Only\DEV-Signing-LAB-20270102') { throw 'LAB worktree only' }
. (Join-Path $worktree 'Build\!Build-Manager\Version.ps1')
. (Join-Path $worktree 'Build\!Build-Manager\DevLabFinalizer.ps1')
$script:SpnBuildTransaction = $null
$script:fixture = Join-Path $worktree ('postbuild-fixture-' + [guid]::NewGuid().ToString('N'))
$script:calls = 0
$script:failSign = $false
$script:verified = $false
$script:pass = 0
$script:labKey = [Security.Cryptography.ECDsa]::Create()
$script:labKey.GenerateKey([Security.Cryptography.ECCurve+NamedCurves]::nistP256)
function Assert-Lab([bool]$ok,[string]$name) {
    if (!$ok) { throw "FAIL $name" }; $script:pass++; Write-Output "PASS $name"
}
function Invoke-SpnRoBuildFinalizer([string]$BuildRoot) {
    if ([IO.Path]::GetFullPath($BuildRoot) -ne $script:fixture) { throw 'Synthetic fixture only' }
    $script:calls++
    $script:verified = $false
    if ($script:failSign) { throw 'Synthetic signing failure' }
        $result = Invoke-SpnDevLabFinalizer -SyntheticBuildRoot $BuildRoot
    if (!$result.Verified -or $result.Files -ne 758) { throw 'LAB finalizer did not verify all files' }
$script:verified = $true
}
try {
    [IO.Directory]::CreateDirectory($script:fixture)|Out-Null
    [IO.File]::WriteAllText((Join-Path $script:fixture '4.10.1004.1-[DEV-LAB]'),'')
    $payload = Join-Path $script:fixture 'synthetic-output'
    [IO.Directory]::CreateDirectory($payload)|Out-Null
    $before = (Get-SpnVersion $script:fixture).Marker
    try { Invoke-SpnVersionedBuild $script:fixture { throw 'Synthetic build failure' }; throw 'Expected failure' } catch { if ($_.Exception.Message -ne 'Synthetic build failure') { throw } }
    Assert-Lab ($script:calls -eq 0 -and !$script:verified) 'failed build never finalizes'
    Assert-Lab ((Get-SpnVersion $script:fixture).Marker -eq $before) 'failed build preserves version marker'
    Invoke-SpnVersionedBuild $script:fixture {
        foreach ($i in 1..758) { [IO.File]::WriteAllText((Join-Path $payload ('synthetic-{0:D4}.txt' -f $i)),"LAB-$i") }
    }
    Assert-Lab ($script:calls -eq 1 -and $script:verified) 'successful build finalizes and verifies all 758 synthetic files'
    $script:failSign = $true
    $failed = $false
    try { Invoke-SpnVersionedBuild $script:fixture { [IO.File]::WriteAllText((Join-Path $payload 'synthetic-0001.txt'),'next synthetic build') } }
    catch { if ($_.Exception.Message -ne 'Synthetic signing failure') { throw }; $failed = $true }
    Assert-Lab ($failed -and !$script:verified -and $script:calls -eq 2) 'signing failure prevents LAB ready result'
    $blocked = $false
    try { Invoke-SpnDevLabFinalizer -SyntheticBuildRoot 'C:\ShadowPlay-NEXT\Build-DEV' | Out-Null }
    catch { if ($_.Exception.Message -ne 'LAB synthetic root required') { throw }; $blocked = $true }
    Assert-Lab $blocked 'live Build-DEV path rejected before signing'
    Write-Output "DEV POSTBUILD LAB $script:pass/5 PASS. Real Version.ps1 sequence; synthetic build and signer only."
} finally {
    $script:labKey.Dispose()
    $resolved=[IO.Path]::GetFullPath($script:fixture)
    if ($resolved.StartsWith($worktree+'\postbuild-fixture-',[StringComparison]::OrdinalIgnoreCase) -and (Test-Path -LiteralPath $resolved)) { Remove-Item -LiteralPath $resolved -Recurse -Force }
}