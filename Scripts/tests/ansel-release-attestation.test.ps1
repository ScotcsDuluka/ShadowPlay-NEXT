# Pure sandbox regression tests for staging attestation. No Production changes.
$ErrorActionPreference='Stop'
$repo=Split-Path -Parent (Split-Path -Parent $PSScriptRoot)
. (Join-Path $repo 'Scripts\ansel-release-attestation.ps1')
$root=Join-Path $repo ('build_test\AnselStageRehearsal\AttestationTest-'+[guid]::NewGuid().ToString('N'))
$runtime=Join-Path $root 'runtime'
$sources=Join-Path $root 'sources'
$rehearsal=Join-Path $root 'proof'
$attest=Join-Path $rehearsal 'manifest-attestation.json'
$resultPath=Join-Path $rehearsal 'result.json'
$toolRoot=Join-Path $root 'tooling'
$head='a'*40
function Assert($truth,[string]$message){if(-not $truth){throw "FAIL $message"}}
function WriteJson($p,$obj){$obj|ConvertTo-Json -Depth 9|Set-Content -LiteralPath $p -Encoding UTF8}
function ExpectFail([string]$name,[scriptblock]$action,[string]$contains){
    $err=$null
    try{& $action|Out-Null}catch{$err=$_.Exception.Message}
    Assert ($err -and $err.Contains($contains)) "$name error missing '$contains' actual='$err'"
    Write-Output "PASS $name"
}
[IO.Directory]::CreateDirectory((Join-Path $runtime 'app'))|Out-Null
[IO.Directory]::CreateDirectory($sources)|Out-Null
[IO.Directory]::CreateDirectory($rehearsal)|Out-Null
$toolNames=@('build-ansel.ps1','ansel-stage-transaction.ps1','ansel-release-attestation.ps1',
    'ansel-stage-recovery.ps1','tests\ansel-package-rehearsal.ps1')
foreach($name in $toolNames){
    $file=Join-Path $toolRoot $name
    [IO.Directory]::CreateDirectory([IO.Path]::GetDirectoryName($file))|Out-Null
    [IO.File]::WriteAllText($file,'TEST-TOOL-'+$name)
}
$original=Join-Path $runtime 'app\a.dll'
$unchanged=Join-Path $runtime 'app\b.dll'
$srcA=Join-Path $sources 'a.dll'
$srcB=Join-Path $sources 'b.dll'
[IO.File]::WriteAllText($original,'OLD_A')
[IO.File]::WriteAllText($unchanged,'SAME_B')
[IO.File]::WriteAllText($srcA,'NEW_A')
[IO.File]::WriteAllText($srcB,'SAME_B')
$sha={param([string]$p) (Get-FileHash -LiteralPath $p -Algorithm SHA256).Hash}
$manifest=@(
    @{Relative='app\a.dll';Source=$srcA},
    @{Relative='app\b.dll';Source=$srcB}
)
$proof=[pscustomobject]@{
    schemaVersion=2;generatedUtc=[DateTimeOffset]::UtcNow.ToString('o')
    gitHead=$head;worktreeDirty=$true;manifestCount=2
    changedCount=1;rehearsalPassed=$true;runtimeProcesses=0
    diskHeadroomReady=$true
    toolingHashes=Get-AnselReleaseToolingHashes -ToolingRoot $toolRoot
    entries=@(
        [pscustomobject]@{relative='app\a.dll';existed=$true;changed=$true
            runtimeHash=(& $sha $original);proposedHash=(& $sha $srcA)},
        [pscustomobject]@{relative='app\b.dll';existed=$true;changed=$false
            runtimeHash=(& $sha $unchanged);proposedHash=(& $sha $srcB)}
    )
}
$result=[pscustomobject]@{
    status='PASS';manifestCount=2;changedCount=1
    syntheticSuccessVerified=$true;syntheticFailureRolledBack=$true
    simulatedInterruptedRecoveryVerified=$true;originalRuntimeUnchanged=$true
}
function Verify {
    Assert-AnselReleaseAttestation -Manifest $manifest -RuntimeRoot $runtime -AttestationPath $attest -ExpectedGitHead $head -RehearsalRoot (Join-Path $repo 'build_test\AnselStageRehearsal') -ToolingRoot $toolRoot
}
try {
    WriteJson $attest $proof;WriteJson $resultPath $result
    $clean=Verify
    Assert ($clean.Verified -eq $true -and $clean.ChangedCount -eq 1) 'matching package snapshot'
    Write-Output 'PASS MATCHING_RELEASE_SNAPSHOT'

    ExpectFail 'RELEASE_TOOL_CHANGED_BLOCKED' {
        $fakeTool=Join-Path $toolRoot 'build-ansel.ps1'
        [IO.File]::WriteAllText($fakeTool,'MUTATED-RELEASE-TOOL')
        Verify
    } 'release tooling hash changed'
    [IO.File]::WriteAllText((Join-Path $toolRoot 'build-ansel.ps1'),'TEST-TOOL-build-ansel.ps1')

    ExpectFail 'OLD_SCHEMA_WITHOUT_TOOLING_BLOCKED' {
        $proof.schemaVersion=1
        WriteJson $attest $proof
        Verify
    } 'rehearsal success'
    $proof.schemaVersion=2
    WriteJson $attest $proof

    ExpectFail 'SHA_CHANGED_SOURCE_BLOCKED' {
        [IO.File]::WriteAllText($srcA,'NEW_A_CHANGED');Verify
    } 'source hash changed'
    [IO.File]::WriteAllText($srcA,'NEW_A')

    ExpectFail 'SHA_CHANGED_RUNTIME_BLOCKED' {
        [IO.File]::WriteAllText($original,'TAMPERED_OLD_A');Verify
    } 'Runtime file changed'
    [IO.File]::WriteAllText($original,'OLD_A')

    ExpectFail 'WRONG_HEAD_BLOCKED' {
        $proof.gitHead='b'*40;WriteJson $attest $proof;Verify
    } 'Git HEAD changed'
    $proof.gitHead=$head;WriteJson $attest $proof

    ExpectFail 'OLD_ATTESTATION_BLOCKED' {
        $proof.generatedUtc=[DateTimeOffset]::UtcNow.AddHours(-24).ToString('o')
        WriteJson $attest $proof;Verify
    } 'too old'
    $proof.generatedUtc=[DateTimeOffset]::UtcNow.ToString('o');WriteJson $attest $proof

    ExpectFail 'REHEARSAL_FAILURE_BLOCKED' {
        $result.syntheticFailureRolledBack=$false;WriteJson $resultPath $result;Verify
    } 'rehearsal success'
    $result.syntheticFailureRolledBack=$true;WriteJson $resultPath $result

    ExpectFail 'RUNNING_PROCESSES_BLOCKED' {
        $proof.runtimeProcesses=1;WriteJson $attest $proof;Verify
    } 'running Runtime processes'
    $proof.runtimeProcesses=0;WriteJson $attest $proof

    ExpectFail 'MISSING_MANIFEST_ENTRY_BLOCKED' {
        $proof.entries=@($proof.entries[0]);WriteJson $attest $proof;Verify
    } 'manifest count differs'
    $proof.entries=@(
        [pscustomobject]@{relative='app\a.dll';existed=$true;changed=$true
            runtimeHash=(& $sha $original);proposedHash=(& $sha $srcA)},
        [pscustomobject]@{relative='app\b.dll';existed=$true;changed=$false
            runtimeHash=(& $sha $unchanged);proposedHash=(& $sha $srcB)}
    );WriteJson $attest $proof

    ExpectFail 'DUPLICATE_MANIFEST_ENTRY_BLOCKED' {
        $proof.entries[1].relative='app\a.dll';WriteJson $attest $proof;Verify
    } 'duplicate/invalid'
    $proof.entries[1].relative='app\b.dll';WriteJson $attest $proof

    ExpectFail 'WRONG_CHANGED_COUNT_BLOCKED' {
        $proof.changedCount=0;WriteJson $attest $proof;Verify
    } 'changed-file count'
    $proof.changedCount=1;WriteJson $attest $proof

    ExpectFail 'WRONG_PROOF_DIRECTORY_BLOCKED' {
        Assert-AnselReleaseAttestation -Manifest $manifest -RuntimeRoot $runtime -AttestationPath (Join-Path $repo 'Scripts\manifest-attestation.json') -ExpectedGitHead $head -RehearsalRoot (Join-Path $repo 'build_test\AnselStageRehearsal') -ToolingRoot $toolRoot
    } 'file must be a release rehearsal manifest'

    $verify2=Verify
    Assert ($verify2.Verified -eq $true) 'valid snapshot after negative tests'
    Write-Output 'PASS ALL ANSEL RELEASE ATTESTATION TESTS (13 cases)'
}finally{
    if(Test-Path -LiteralPath $root){Remove-Item -LiteralPath $root -Force -Recurse}
}
