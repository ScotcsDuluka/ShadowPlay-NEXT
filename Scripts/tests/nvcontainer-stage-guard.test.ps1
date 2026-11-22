# Negative regression tests for direct NvContainer installation/deployment entrypoints.
# No Production deployment, stop, restart or network request.
$ErrorActionPreference='Stop'
$repo=Split-Path -Parent (Split-Path -Parent $PSScriptRoot)
$install=Join-Path $repo 'Scripts\Install-NvContainerBuild.ps1'
$deploy=Join-Path $repo 'Scripts\Deploy-NvContainerControlledDx9.ps1'
$runtime=Join-Path $repo 'Build\NVIDIA ShadowPlay'
$source=Join-Path $repo 'Project\NVIDIA Container\bin\Release\net10.0-windows10.0.26100.0'
$subdir=Join-Path $runtime 'NVIDIA Container\never-create-unsafe-subdir'
$outside=Join-Path $repo 'build_test\unused-nvcontainer-installer-guard'
$watched=@(
    (Join-Path $runtime 'NVIDIA Container\NvContainer.dll'),
    (Join-Path $runtime 'NVIDIA Container\NvContainer.exe'),
    (Join-Path $runtime 'NVIDIA Config\nvcontainer.json')
)
$before=@($watched|ForEach-Object{(Get-FileHash -LiteralPath $_ -Algorithm SHA256).Hash})
$cases=@(
    @{Label='installer-default';File=$install;Args=@();Expected='Refusing implicit Production NvContainer install'},
    @{Label='installer-stage-only';File=$install;Args=@('-StageOnly');Expected='Refusing implicit Production NvContainer install'},
    @{Label='installer-production-child';File=$install;Args=@('-SourceDirectory',$source,'-BuildDirectory',$subdir);Expected='Refusing implicit Production NvContainer install'},
    @{Label='installer-misused-allow';File=$install;Args=@('-BuildDirectory',$outside,'-AllowProductionStage');Expected='AllowProductionStage is only valid'},
    @{Label='controlled-deploy-default';File=$deploy;Args=@();Expected='Refusing implicit live Container deployment'},
    @{Label='controlled-deploy-with-backup';File=$deploy;Args=@('-ExpectedBackup',$outside);Expected='Refusing implicit live Container deployment'}
)
foreach($c in $cases){
    $prev=$ErrorActionPreference
    try {
        $ErrorActionPreference='Continue'
        $output=@(& powershell.exe -NoProfile -ExecutionPolicy Bypass -File $c.File @($c.Args) 2>&1)
        $exitCode=$LASTEXITCODE
    } finally { $ErrorActionPreference=$prev }
    if($exitCode -eq 0 -or -not @($output|Where-Object{[string]$_ -like ('*'+$c.Expected+'*')}).Count){
        throw "Refusal failed for $($c.Label) exit=$exitCode"
    }
    Write-Output "PASS NVCONTAINER_PRODUCTION_GUARD_$($c.Label)"
}
if(Test-Path -LiteralPath $subdir){throw 'Direct Installer changed forbidden Production child destination.'}
$after=@($watched|ForEach-Object{(Get-FileHash -LiteralPath $_ -Algorithm SHA256).Hash})
for($i=0;$i -lt $watched.Count;$i++){
    if($before[$i] -ne $after[$i]){throw "Production file changed: $($watched[$i])"}
}
Write-Output 'PASS NVCONTAINER_DIRECT_ENTRYPOINTS_PRODUCTION_HASHES_UNCHANGED'
