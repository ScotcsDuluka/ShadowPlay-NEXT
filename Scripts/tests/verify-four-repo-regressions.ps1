# Main integration gate: offline tests across the four split ShadowPlay NEXT repos.
# Not a live overlay, capture, deployment or remote-provider acceptance test.
param([switch]$CheckOnly)
$ErrorActionPreference='Stop'
$production=Split-Path -Parent (Split-Path -Parent $PSScriptRoot)
$workspace=Split-Path -Parent $production
$private=Join-Path $workspace 'Production - Private'
$checks=@(
    [pscustomobject]@{Name='Production.NodeAPI';Root=(Join-Path $production 'Project\_BUILD\Overlay On-Screen Control\NEXT ShadowPlay');Executable='node';Args=@('--test','--test-concurrency=2')},
    [pscustomobject]@{Name='Ontology.API';Root=(Join-Path $private 'ShadowPlay-NEXT-Ontology-API');Executable='node';Args=@('--test','--test-concurrency=2','tests/identity-resolution.test.cjs','tests/release-integrity.test.cjs')},
    [pscustomobject]@{Name='WebSite';Root=(Join-Path $private 'ShadowPlay-NEXT-WebSite');Executable='npm';Args=@('test')},
    [pscustomobject]@{Name='Server.Isolated';Root=(Join-Path $private 'ShadowPlay-NEXT-Server');Executable='powershell.exe';Args=@('-NoProfile','-ExecutionPolicy','Bypass','-File','verify-full-regression.ps1')}
)
foreach($test in $checks){
    if(-not(Test-Path -LiteralPath $test.Root -PathType Container)){
        throw "Missing split repo: $($test.Name), $($test.Root)"
    }
    $head=@(& git -C $test.Root rev-parse HEAD)
    if($LASTEXITCODE -ne 0 -or $head.Count -ne 1){throw "Cannot read Git HEAD: $($test.Name)"}
    Write-Output "FOUND $($test.Name) head=$($head[0].Substring(0,10))"
}
$serverScript=Join-Path $checks[3].Root 'verify-full-regression.ps1'
if(-not(Test-Path -LiteralPath $serverScript -PathType Leaf)){throw "Server regression entrypoint absent: $serverScript"}
if($CheckOnly){
    & powershell.exe -NoProfile -ExecutionPolicy Bypass -File $serverScript -CheckOnly
    if($LASTEXITCODE -ne 0){throw 'Server isolated regression layout unavailable'}
    Write-Output 'PASS FOUR_REPO_REGRESSION_CHECK_ONLY (no tests or deployments run)'
    return
}
$logs=Join-Path $production ('build_test\CrossRepoRegression\'+(Get-Date -Format 'yyyyMMdd-HHmmss')+'-'+[guid]::NewGuid().ToString('N').Substring(0,6))
[IO.Directory]::CreateDirectory($logs)|Out-Null
$results=[Collections.Generic.List[object]]::new()
foreach($test in $checks){
    $log=Join-Path $logs ($test.Name+'.txt')
    Write-Output "START $($test.Name)"
    Push-Location $test.Root
    try{
        $arguments = [string[]]$test.Args
        & $test.Executable @arguments 2>&1 | Out-File -LiteralPath $log -Encoding UTF8
        $code=$LASTEXITCODE
    }finally{Pop-Location}
    $head=(& git -C $test.Root rev-parse HEAD).Trim()
    if($LASTEXITCODE -ne 0){throw "Git HEAD changed/unavailable: $($test.Name)"}
    $dirty=@(& git -C $test.Root status --porcelain).Count -gt 0
    $knownMismatches=0
    if($test.Name -eq 'Server.Isolated'){
        $match=[regex]::Match([IO.File]::ReadAllText($log),'Contract mismatches confirmed \(fixes required elsewhere\):\s*(\d+)')
        if($match.Success){$knownMismatches=[int]$match.Groups[1].Value}
    }
    $result=[pscustomobject]@{
        name=$test.Name;gitHead=$head;worktreeDirty=$dirty
        exitCode=$code;log=$log;knownContractMismatches=$knownMismatches
    }
    $results.Add($result)
    Write-Output "COMPLETE $($test.Name) exit=$code"
    Get-Content -LiteralPath $log -Tail 13
    if($code -ne 0){break}
}
$summary=[ordered]@{
    generatedUtc=[DateTimeOffset]::UtcNow.ToString('o')
    executed=$results.Count
    expected=$checks.Count
    passed=@($results|Where-Object{$_.exitCode -eq 0}).Count
    knownContractMismatches=@($results|Measure-Object -Property knownContractMismatches -Sum)[0].Sum
    results=@($results)
}
$report=Join-Path $logs 'summary.json'
($summary|ConvertTo-Json -Depth 6)|Set-Content -LiteralPath $report -Encoding UTF8
Write-Output "FOUR_REPO_REGRESSION_REPORT=$report"
if($summary.passed -ne $checks.Count){throw "Split-repo regression incomplete: $($summary.passed)/$($checks.Count) passed"}
if($summary.knownContractMismatches -gt 0){
    Write-Warning "Offline tests passed but tracked Server contract mismatches remain: $($summary.knownContractMismatches)"
}
Write-Output 'PASS ALL FOUR SPLIT-REPO OFFLINE TEST RUNNERS (not a live Production certification)'
