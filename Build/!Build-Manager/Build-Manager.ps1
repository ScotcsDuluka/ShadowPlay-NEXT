#requires -Version 5.1
[CmdletBinding()]
param([ValidateSet('Status','Plan','SelfTest','LauncherTest','OscTest','OscDev','Osc128Test','Osc128Dev','Osc73Test','WBHelperTest','WBHelperDev','ContainerTest','ContainerDev','ContainerUserDev','ContainerUserDeploy','GraphicsTest','GraphicsDev','SPHelperTest','SPHelperDev','CatalogTest','RustProject')][string]$Action='Status',[ValidateSet('Fast','Economy')][string]$Mode='Economy',[string]$Project='All',[string]$TargetDir)
$ErrorActionPreference='Stop'
. (Join-Path $PSScriptRoot 'Version.ps1')
$root = Split-Path -Parent (Split-Path -Parent $PSScriptRoot)
$map = Get-Content -LiteralPath (Join-Path $PSScriptRoot 'BuildMap.json') -Raw | ConvertFrom-Json
$v = Get-SpnVersion (Split-Path -Parent $PSScriptRoot)
if ($Action -eq 'RustProject') { & (Join-Path $PSScriptRoot 'Build-RustProject.ps1') -Project $Project -TargetDir $TargetDir; return }
if ($Action -eq 'ContainerTest') { & (Join-Path $PSScriptRoot 'Build-Container.ps1'); return }
if ($Action -eq 'ContainerDev') { & (Join-Path $PSScriptRoot 'Build-Container.ps1') -DeployDev; return }
if ($Action -eq 'ContainerUserDev') { & (Join-Path $PSScriptRoot 'Build-Container.ps1') -DeployUserDev; return }
if ($Action -eq 'ContainerUserDeploy') { & (Join-Path $PSScriptRoot 'Build-Container.ps1') -DeployUserArtifact; return }
if ($Action -eq 'GraphicsTest') { & (Join-Path $PSScriptRoot 'Build-Graphics.ps1'); return }
if ($Action -eq 'GraphicsDev') { & (Join-Path $PSScriptRoot 'Build-Graphics.ps1') -DeployDev; return }
if ($Action -eq 'SPHelperTest') { & (Join-Path $PSScriptRoot 'Build-SPHelper.ps1'); return }
if ($Action -eq 'SPHelperDev') { & (Join-Path $PSScriptRoot 'Build-SPHelper.ps1') -DeployDev; return }
if ($Action -eq 'CatalogTest') { & (Join-Path $PSScriptRoot 'Build-Catalog.ps1') -Mode $Mode; return }
if ($Action -eq 'LauncherTest') { & (Join-Path $PSScriptRoot 'Build-Launcher.ps1') -Mode $Mode; return }
if ($Action -in 'Osc128Test','Osc128Dev') { & (Join-Path $PSScriptRoot 'Build-Osc.ps1') -Mode $Mode -OscHost Osc128 -DeployDev:($Action -eq 'Osc128Dev'); return }
if ($Action -eq 'Osc73Test') { & (Join-Path $PSScriptRoot 'Build-Osc73.ps1'); return }
if ($Action -in 'WBHelperTest','WBHelperDev') { & (Join-Path $PSScriptRoot 'Build-WBHelper.ps1') -DeployDev:($Action -eq 'WBHelperDev'); return }
if ($Action -eq 'OscTest') { & (Join-Path $PSScriptRoot 'Build-Osc.ps1') -Mode $Mode; return }
if ($Action -eq 'OscDev') { & (Join-Path $PSScriptRoot 'Build-Osc.ps1') -Mode $Mode -DeployDev; return }
if ($Action -eq 'SelfTest') {
    $temp = Join-Path ([IO.Path]::GetTempPath()) ('spn-version-test-'+[guid]::NewGuid())
    New-Item -ItemType Directory -Path $temp | Out-Null
    try {
        $f = Join-Path $temp '4.10.1001.1-[CBT1]'
        New-Item -ItemType File -Path $f | Out-Null
        $test=Get-SpnVersion $temp
        if($test.NextVersion -ne '4.10.1002.1' -or $test.ProductFolder -ne '4.10.1001.1 [CBT1]'){throw 'Version increment test failed'}
        New-Item -ItemType File -Path (Join-Path $temp '4.10.1002.1-[CBT1]') | Out-Null
        $rejected=$false
        try { Get-SpnVersion $temp | Out-Null } catch {$rejected=$true}
        if(!$rejected){throw 'Duplicate marker was accepted'}
        'PASS: version parsing, third-component increment, product folder format, duplicate rejection'
        # The duplicate fixture is removed before testing the transactional builder.
        Remove-Item -LiteralPath (Join-Path $temp '4.10.1002.1-[CBT1]')
        Invoke-SpnVersionedBuild $temp {
            if((Get-SpnBuildVersion $temp).Version -ne '4.10.1002.1'){throw 'Wrong candidate'}
            Invoke-SpnVersionedBuild $temp {
                if((Get-SpnBuildVersion $temp).Version -ne '4.10.1002.1'){throw 'Nested build incremented twice'}
            }
            if((Get-SpnVersion $temp).Version -ne '4.10.1001.1'){throw 'Premature version commit'}
        }
        if((Get-SpnVersion $temp).Version -ne '4.10.1002.1'){throw 'Successful build failed to advance'}
        try { Invoke-SpnVersionedBuild $temp { throw 'fixture failure' } } catch { if($_.Exception.Message -ne 'fixture failure'){throw} }
        if((Get-SpnVersion $temp).Version -ne '4.10.1002.1'){throw 'Failed build advanced version'}
        'PASS: shared candidate, nested operation, successful commit, failure preservation'
    } finally {Remove-Item -LiteralPath $temp -Recurse -Force}
    return
}
. (Join-Path $PSScriptRoot 'DevOutput.ps1')
Write-Host ("DEV output: "+(Get-SpnDevOutputRoot -BuildRoot (Split-Path -Parent $PSScriptRoot)))
$v | Format-List
$jobs = @($map.modules | ForEach-Object { [pscustomobject]@{Module=$_.id; Project=$_.project; Exists=(Test-Path -LiteralPath (Join-Path $root $_.project) -PathType Leaf); Artifact=$_.artifact} })
$jobs | Format-Table -AutoSize
if (@($jobs | Where-Object {!$_.Exists}).Count) {throw 'Source module missing'}
if ($Action -eq 'Plan') {
    & (Join-Path $PSScriptRoot 'Toolchain.ps1') | Format-List
    "DEV candidate: $($v.NextVersion) [$($v.Tag)]"
    'This plan is read-only; build lanes commit the shared version after successful compilation.'
}




