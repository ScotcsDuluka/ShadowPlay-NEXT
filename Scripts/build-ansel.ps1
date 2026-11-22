param([switch]$Stage, [switch]$PlanStage, [switch]$VerifyE2E, [switch]$VerifyHostAttach, [switch]$VerifyReconnect, [switch]$VerifyContainerRoute, [switch]$VerifyGameWatcher, [switch]$IncludeHost, [switch]$RehearseStage, [switch]$VerifyAttestation, [string]$AttestationPath)
$ErrorActionPreference = 'Stop'
if ($Stage -and $PlanStage) { throw 'Select either -Stage or -PlanStage.' }
if ($IncludeHost -and -not ($Stage -or $PlanStage)) { throw '-IncludeHost requires -PlanStage or an explicitly authorized -Stage.' }
if ($RehearseStage -and (-not $PlanStage -or -not $IncludeHost)) { throw '-RehearseStage requires -PlanStage -IncludeHost and may not be combined with -Stage.' }
if ($Stage -and (-not $IncludeHost -or [string]::IsNullOrWhiteSpace($AttestationPath))) { throw '-Stage requires -IncludeHost and a fresh -AttestationPath from -PlanStage -IncludeHost -RehearseStage.' }
if ($VerifyAttestation -and ($Stage -or -not $PlanStage -or -not $IncludeHost -or [string]::IsNullOrWhiteSpace($AttestationPath))) { throw '-VerifyAttestation requires -PlanStage -IncludeHost -AttestationPath and never -Stage.' }
if (-not $Stage -and -not $VerifyAttestation -and -not [string]::IsNullOrWhiteSpace($AttestationPath)) { throw '-AttestationPath requires -VerifyAttestation or an explicitly authorized -Stage.' }
$repoRoot = Split-Path -Parent $PSScriptRoot
$releaseHead = [string](& git -C $repoRoot rev-parse HEAD)
if ($LASTEXITCODE -ne 0 -or [string]::IsNullOrWhiteSpace($releaseHead)) { throw 'Could not establish Git HEAD for release build.' }
$releaseHead = $releaseHead.Trim()
$vswhere = Join-Path ${env:ProgramFiles(x86)} 'Microsoft Visual Studio\Installer\vswhere.exe'
$installation = & $vswhere -latest -products * -requires Microsoft.VisualStudio.Component.VC.Tools.x86.x64 -property installationPath
if (-not $installation) { throw 'Visual Studio C++ tools are required.' }
$buildExe = Join-Path $installation 'MSBuild\Current\Bin\MSBuild.exe'
$anselAdapterRoot = Join-Path $repoRoot 'Project\NVIDIA Adapter\Ansel Adapter'
$anselEngineRoot = Join-Path $anselAdapterRoot 'ReShade Ansel'
$hookRoot = Join-Path $repoRoot 'Project\NVIDIA Adapter\OSC Adapter\Duluka Hook'
$oscHostRoot = Split-Path -Parent $hookRoot
foreach ($projectFile in @((Join-Path $anselEngineRoot 'NVIDIA Ansel Adapter.vcxproj'), (Join-Path $hookRoot 'NVIDIA OSC Adapter.vcxproj'), (Join-Path (Split-Path -Parent $hookRoot) 'NVIDIA OSC Adapter Host.csproj'), (Join-Path $anselEngineRoot 'tests\Ansel Session Tests.vcxproj'))) {
    if ([IO.Path]::GetExtension($projectFile) -eq '.csproj') {
        & $buildExe $projectFile /t:Restore /p:Configuration=Release /p:Platform=x64 /m:1 /nr:false /v:minimal /nologo
        if ($LASTEXITCODE -ne 0) { throw "Restore failed: $projectFile" }
    }
    & $buildExe $projectFile /p:Configuration=Release /p:Platform=x64 /m:1 /nr:false /v:minimal /nologo
    if ($LASTEXITCODE -ne 0) { throw "Build failed: $projectFile" }
}
& (Join-Path $anselEngineRoot 'tests\bin\x64\Release\Ansel Session Tests.exe')
if ($LASTEXITCODE -ne 0) { throw 'Native Ansel tests failed.' }
foreach ($testName in @('RenderApiPolicy.Tests.csproj', 'RemoteLoaderWaitPolicy.Tests.csproj')) {
    $testProject = Join-Path $repoRoot ('Project\NVIDIA Adapter\OSC Adapter\tests\' + $testName)
    & dotnet run --project $testProject --configuration Release
    if ($LASTEXITCODE -ne 0) { throw "OSC Adapter Host policy tests failed: $testName" }
}
& node (Join-Path $repoRoot 'Project\Overlay On-Screen Control\NVIDIA NodeAPI\tests\gameFilter.test.js')
if ($LASTEXITCODE -ne 0) { throw 'OSC Game Filter integration tests failed.' }
& node (Join-Path $repoRoot 'Project\Overlay On-Screen Control\NVIDIA NodeAPI\tests\gameFilterUi.test.js')
if ($LASTEXITCODE -ne 0) { throw 'Game Filter UI tests failed' }
& node (Join-Path $repoRoot 'Project\Overlay On-Screen Control\NVIDIA NodeAPI\tests\performanceRoute.test.js')
if ($LASTEXITCODE -ne 0) { throw 'OSC Game Filter UI contract tests failed.' }
# Guard future Stage edits with a rollback regression run in an isolated temp directory.
& powershell.exe -NoProfile -ExecutionPolicy Bypass -File (Join-Path $repoRoot 'Scripts\tests\ansel-stage-transaction.test.ps1')
if ($LASTEXITCODE -ne 0) { throw 'Ansel staging rollback regression tests failed.' }
& powershell.exe -NoProfile -ExecutionPolicy Bypass -File (Join-Path $repoRoot 'Scripts\tests\ansel-release-attestation.test.ps1')
if ($LASTEXITCODE -ne 0) { throw 'Ansel release-tool hash and attestation regressions failed.' }
& powershell.exe -NoProfile -ExecutionPolicy Bypass -File (Join-Path $repoRoot 'Scripts\tests\ansel-stage-dependency.test.ps1')
if ($LASTEXITCODE -ne 0) { throw 'NodeAPI staging dependency closure failed.' }
& powershell.exe -NoProfile -ExecutionPolicy Bypass -File (Join-Path $repoRoot 'Scripts\tests\build-dev-stage-guard.test.ps1')
if ($LASTEXITCODE -ne 0) { throw 'General developer build Production-stage safety gate failed.' }
& powershell.exe -NoProfile -ExecutionPolicy Bypass -File (Join-Path $repoRoot 'Scripts\tests\nvcontainer-stage-guard.test.ps1')
if ($LASTEXITCODE -ne 0) { throw 'NvContainer direct deployment/installer safety gate failed.' }
& powershell.exe -NoProfile -ExecutionPolicy Bypass -File (Join-Path $repoRoot 'Scripts\tests\capture-unified-stage-guard.test.ps1')
if ($LASTEXITCODE -ne 0) { throw 'CaptureUnified Production staging safety gate failed.' }
if ($VerifyE2E) {
    # Opt-in real vendor ReShade verification in a test-owned D3D11 fixture.
    # Build the fixture as needed; do not assume a previous checkout contains it.
    & powershell.exe -NoProfile -ExecutionPolicy Bypass -File (Join-Path $repoRoot 'Scripts\tests\verify-ansel-d3d11-e2e.ps1') -TestPreset
    if ($LASTEXITCODE -ne 0) { throw 'Real D3D11 ReShade/Ansel/GameFilter E2E regression failed.' }
}
if ($VerifyHostAttach) {
    # Host's remote loader targets only the test-owned fixture created here.
    & powershell.exe -NoProfile -ExecutionPolicy Bypass -File (Join-Path $repoRoot 'Scripts\tests\verify-ansel-host-attach-e2e.ps1') -SkipBuild -TestPreset
    if ($LASTEXITCODE -ne 0) { throw 'Host-mediated Ansel attachment E2E regression failed.' }
}
if ($VerifyContainerRoute) {
    # The Container's actual D3D11 Host CLI loads the OSC Hook first; the
    # native Hook then registers the sibling Ansel add-on. Fixture-owned only.
    & powershell.exe -NoProfile -ExecutionPolicy Bypass -File (Join-Path $repoRoot 'Scripts\tests\verify-ansel-host-attach-e2e.ps1') -SkipBuild -UseContainerRoute -TestPreset
    if ($LASTEXITCODE -ne 0) { throw 'Container-style full OSC Hook/Ansel Host E2E regression failed.' }
}
if ($VerifyGameWatcher) {
    # The real Container GameWatcher verifies SHA256 of a TEST-OWNED fixture,
    # starts the actual Host/OSC Hook, then rejects identical-name wrong SHA.
    # This uses a synthetic sandbox catalog only, never a real-game identity.
    & powershell.exe -NoProfile -ExecutionPolicy Bypass -File (Join-Path $repoRoot 'Scripts\tests\verify-container-gamewatcher-e2e.ps1') -SkipBuild
    if ($LASTEXITCODE -ne 0) { throw 'Container strict-identity GameWatcher E2E regression failed.' }
}
if ($VerifyReconnect) {
    # Keep the same NodeAPI route across two finite test-owned D3D11 runtimes.
    & powershell.exe -NoProfile -ExecutionPolicy Bypass -File (Join-Path $repoRoot 'Scripts\tests\verify-ansel-reconnect-e2e.ps1') -SkipBuild
    if ($LASTEXITCODE -ne 0) { throw 'Ansel persistent-NodeAPI reconnect regression failed.' }
}
if ($IncludeHost) {
    # A coherent Host release requires matching x64/x86 Host and x86 native Hook.
    # The regular build above already produced the x64 Host and x64 Hook.
    $x86Hook = Join-Path $hookRoot 'NVIDIA OSC Adapter.vcxproj'
    & $buildExe $x86Hook /p:Configuration=Release /p:Platform=Win32 /m:1 /nr:false /v:minimal /nologo
    if ($LASTEXITCODE -ne 0) { throw 'Native x86 OSC Hook build failed.' }
    $x86Host = Join-Path $oscHostRoot 'NVIDIA OSC Adapter Host.csproj'
    & $buildExe $x86Host /t:Restore /p:Configuration=Release /p:Platform=x86 /m:1 /nr:false /v:minimal /nologo
    if ($LASTEXITCODE -ne 0) { throw 'Managed x86 OSC Host restore failed.' }
    & $buildExe $x86Host /p:Configuration=Release /p:Platform=x86 /m:1 /nr:false /v:minimal /nologo
    if ($LASTEXITCODE -ne 0) { throw 'Managed x86 OSC Host build failed.' }
    & powershell.exe -NoProfile -ExecutionPolicy Bypass -File (Join-Path $repoRoot 'Scripts\tests\native-release-abi.test.ps1')
    if ($LASTEXITCODE -ne 0) { throw 'x64/x86 Native Release ABI Gate failed.' }
}
if ($Stage -or $PlanStage) {
    $runtimeRoot = Join-Path $repoRoot 'Build\NVIDIA ShadowPlay'
    $runtimeConfig = Get-Content -LiteralPath (Join-Path $runtimeRoot 'NVIDIA Config\nvcontainer.json') -Raw | ConvertFrom-Json
    $configuredHost = [IO.Path]::GetFullPath((Join-Path $runtimeRoot $runtimeConfig.oscAdapter.executable))
    $runtimeBoundary = [IO.Path]::GetFullPath($runtimeRoot).TrimEnd('\') + '\'
    if (-not $configuredHost.StartsWith($runtimeBoundary,[StringComparison]::OrdinalIgnoreCase)) { throw 'Configured adapter host escapes runtime root.' }
    $activeFolder = Split-Path -Parent $configuredHost
    $activeAdapterRelative = if ($activeFolder.TrimEnd('\') -eq $runtimeBoundary.TrimEnd('\')) { '.' } else { $activeFolder.Substring($runtimeBoundary.Length) }
    $backupRoot = Join-Path $repoRoot ('Build\DeploymentBackups\ansel-' + (Get-Date -Format 'yyyyMMdd-HHmmss'))
    $files = @(
        @{ Source = (Join-Path $anselEngineRoot 'bin\x64\Release\NVIDIA Ansel Adapter.dll'); Relative = 'NVIDIA Adapter\NVIDIA Ansel Adapter.dll' },
        @{ Source = (Join-Path $hookRoot 'bin\x64\Release\NVIDIA OSC Adapter Hook.dll'); Relative = 'NVIDIA Adapter\NVIDIA OSC Adapter Hook.dll' }
    )
    if ($activeAdapterRelative -ne 'NVIDIA Adapter') {
        $files += @{ Source = (Join-Path $anselEngineRoot 'bin\x64\Release\NVIDIA Ansel Adapter.dll'); Relative = (Join-Path $activeAdapterRelative 'NVIDIA Ansel Adapter.dll') }
        $files += @{ Source = (Join-Path $hookRoot 'bin\x64\Release\NVIDIA OSC Adapter Hook.dll'); Relative = (Join-Path $activeAdapterRelative 'NVIDIA OSC Adapter Hook.dll') }
    }
    # The Host itself has changed (D3D11-only Ansel security policy). Never
    # silently ship the new Ansel native DLL with an old managed Host.
    $hostBuildDir = Join-Path $oscHostRoot 'bin\x64\Release\net10.0-windows10.0.26100.0\win-x64'
    $hostSource = Join-Path $hostBuildDir 'NVIDIA OSC Adapter.dll'
    $hostRuntime = Join-Path $activeFolder 'NVIDIA OSC Adapter.dll'
    $hostDrift = -not (Test-Path -LiteralPath $hostRuntime -PathType Leaf) -or
        (Get-FileHash -LiteralPath $hostSource -Algorithm SHA256).Hash -ne
        (Get-FileHash -LiteralPath $hostRuntime -Algorithm SHA256).Hash
    if ($hostDrift -and -not $IncludeHost) {
        if ($Stage) {
            throw 'Active Host differs from Source. Refusing incomplete Native release; rerun a dry-run with -PlanStage -IncludeHost before any authorized -Stage -IncludeHost.'
        }
        Write-Warning 'Active managed Host DLL differs from Source but is omitted from this plan. Use -PlanStage -IncludeHost to inspect a complete Native release.'
    }
    if ($IncludeHost) {
        # A coherent host package includes the PE launcher, managed DLL, .deps,
        # runtimeconfig, and x86 Hook/Host needed by the cross-bitness router.
        $hostFiles = @('NVIDIA OSC Adapter.exe','NVIDIA OSC Adapter.dll',
            'NVIDIA OSC Adapter.deps.json','NVIDIA OSC Adapter.runtimeconfig.json')
        foreach ($arch in @('x64','x86')) {
            $rid = if ($arch -eq 'x64') { 'win-x64' } else { 'win-x86' }
            $sourceDir = Join-Path $oscHostRoot ("bin\\$arch\\Release\\net10.0-windows10.0.26100.0\\$rid")
            $destination = if ($arch -eq 'x64') { $activeAdapterRelative } else { Join-Path $activeAdapterRelative 'x86' }
            foreach ($name in $hostFiles) {
                $files += @{ Source = (Join-Path $sourceDir $name); Relative = (Join-Path $destination $name) }
            }
        }
        $files += @{ Source = (Join-Path $hookRoot 'bin\Win32\Release\NVIDIA OSC Adapter Hook.dll');
            Relative = (Join-Path (Join-Path $activeAdapterRelative 'x86') 'NVIDIA OSC Adapter Hook.dll') }
    }
    # index.js uses this extracted route after Defrag 1; include it alongside index.js.
    foreach ($name in @('ansel-client.js', 'game-filter-route.js', 'route-floor.js', 'performance-route.js', 'container-events-route.js')) {
        $files += @{ Source = (Join-Path $repoRoot ('Project\Overlay On-Screen Control\NVIDIA NodeAPI\shims\' + $name)); Relative = ('Overlay On-Screen Control\NVIDIA NodeAPI\shims\' + $name) }
    }
    $files += @{ Source = (Join-Path $repoRoot 'Project\Overlay On-Screen Control\NVIDIA NodeAPI\osc\Module\GameFilter\Ansel\ansel-game-filter.js'); Relative = 'Overlay On-Screen Control\NVIDIA NodeAPI\osc\Module\GameFilter\Ansel\ansel-game-filter.js' }
    # The generated Module manifest pins this JS SHA-256. The pair must stage
    # together or the deployed Module integrity check will reject the new JS.
    $files += @{ Source = (Join-Path $repoRoot 'Project\Overlay On-Screen Control\NVIDIA NodeAPI\osc\Module\module-manifest.json'); Relative = 'Overlay On-Screen Control\NVIDIA NodeAPI\osc\Module\module-manifest.json' }
    $files += @{ Source = (Join-Path $repoRoot 'Project\Overlay On-Screen Control\NVIDIA NodeAPI\osc\Module\Settings\GPUProfiles\gpu-profiles-route.js'); Relative = 'Overlay On-Screen Control\NVIDIA NodeAPI\osc\Module\Settings\GPUProfiles\gpu-profiles-route.js' }
    $files += @{ Source = (Join-Path $repoRoot 'Project\Overlay On-Screen Control\NVIDIA NodeAPI\index.js'); Relative = 'Overlay On-Screen Control\NVIDIA NodeAPI\index.js' }
    $files += @{ Source = (Join-Path $repoRoot 'Project\Overlay On-Screen Control\NVIDIA NodeAPI\osc\index.html'); Relative = 'Overlay On-Screen Control\NVIDIA NodeAPI\osc\index.html' }
    # Prevent publishing mixed-version Host/Native binaries when another agent
    # commits during this build. Git HEAD can change while the worktree is dirty.
    $headNow = [string](& git -C $repoRoot rev-parse HEAD)
    if ($LASTEXITCODE -ne 0 -or $headNow.Trim() -ne $releaseHead) {
        throw "Release snapshot changed during build ($releaseHead -> $headNow). Rebuild and re-audit before staging."
    }
    # This stages only after source, backup, checksum and process preflight.
    # Failed partial copies are rolled back; no live process is stopped here.
    . (Join-Path $PSScriptRoot 'ansel-stage-transaction.ps1')
    if ($PlanStage) {
        # Metadata-only readiness: renderer/identity gates are separate from
        # native binary compatibility; never imply a game can be hooked just
        # because the .dll files compile or match hashes.
        & powershell.exe -NoProfile -ExecutionPolicy Bypass -File (Join-Path $repoRoot 'Scripts\tests\inspect-osc-catalog-gates.ps1')
        if ($LASTEXITCODE -ne 0) { throw 'ApplicationOntology catalog metadata audit failed.' }
        $plan = Invoke-AnselStageTransaction -Manifest $files -RuntimeRoot $runtimeRoot -BackupRoot $backupRoot -PlanOnly
        $changes = @($plan.Files | Where-Object { $_.Changed })
        Write-Output "STAGE PLAN: $($plan.FileCount) files, $($changes.Count) changed/new, runtime processes=$(@($plan.RunningPids).Count). No Runtime changes (build artifacts may update)."
        Write-Output ("STAGE_DISK_HEADROOM requiredMiB={0:N1} availableMiB={1:N1} ready={2}" -f ($plan.DiskSpace.EstimatedMinimumBytes/1MB),($plan.DiskSpace.BackupVolumeFreeBytes/1MB),$plan.DiskSpace.Sufficient)
        $plan.Files | Format-Table Relative, Existed, Changed -AutoSize
        foreach ($item in $changes) {
            Write-Output "SHA256 $($item.Relative) before=$($item.CurrentHash) proposed=$($item.SourceHash)"
        }
        if ($VerifyAttestation) {
            # Read-only proof verification with the *same* exact guard used by Stage.
            . (Join-Path $PSScriptRoot 'ansel-release-attestation.ps1')
            $attested = Assert-AnselReleaseAttestation -Manifest $files -RuntimeRoot $runtimeRoot -AttestationPath $AttestationPath -ExpectedGitHead $releaseHead -RehearsalRoot (Join-Path $repoRoot 'build_test\AnselStageRehearsal') -ToolingRoot $PSScriptRoot
            if (-not $attested.Verified) { throw 'Release attestation did not validate.' }
        }
        if ($RehearseStage) {
            # Actual full release manifest, both simulated success and rollback,
            # test-owned build_test copy only. Production is read-only throughout.
            . (Join-Path $PSScriptRoot 'tests\ansel-package-rehearsal.ps1')
            $rehearsalDir = Join-Path $repoRoot ('build_test\AnselStageRehearsal\' + (Get-Date -Format 'yyyyMMdd-HHmmss') + '-' + [guid]::NewGuid().ToString('N').Substring(0,8))
            $rehearsal = Invoke-AnselPackageRehearsal -Manifest $files -RuntimeRoot $runtimeRoot -SandboxRoot $rehearsalDir
            if ($rehearsal.status -ne 'PASS' -or $rehearsal.manifestCount -ne $files.Count) {
                throw 'Full-package sandbox staging/rollback rehearsal failed.'
            }
            $attestationPath = Join-Path $rehearsalDir 'manifest-attestation.json'
            . (Join-Path $PSScriptRoot 'ansel-release-attestation.ps1')
            $attestation = [ordered]@{
                schemaVersion = 2
                generatedUtc = [DateTime]::UtcNow.ToString('o')
                gitHead = $releaseHead
                worktreeDirty = @(& git -C $repoRoot status --porcelain).Count -gt 0
                manifestCount = $plan.FileCount
                changedCount = $changes.Count
                rehearsalPassed = $rehearsal.status -eq 'PASS'
                runtimeProcesses = @($plan.RunningPids).Count
                diskHeadroomReady = $plan.DiskSpace.Sufficient
                toolingHashes = Get-AnselReleaseToolingHashes -ToolingRoot $PSScriptRoot
                entries = @($plan.Files | ForEach-Object {
                    [pscustomobject]@{
                        relative = $_.Relative
                        existed = $_.Existed
                        changed = $_.Changed
                        runtimeHash = $_.CurrentHash
                        proposedHash = $_.SourceHash
                    }
                })
            }
            ($attestation | ConvertTo-Json -Depth 7) | Set-Content -LiteralPath $attestationPath -Encoding UTF8
            $headAfter = [string](& git -C $repoRoot rev-parse HEAD)
            if ($LASTEXITCODE -ne 0 -or $headAfter.Trim() -ne $releaseHead) {
                throw 'Git HEAD changed during the release rehearsal; attestation is invalid.'
            }
            Write-Output "RELEASE_MANIFEST_ATTESTATION=$attestationPath git=$releaseHead dirty=$($attestation.worktreeDirty)"
        }
    } else {
        # Attestation ties the requested package to a recent, successful
        # 22-file rehearsal. Check current Git HEAD, Source+Runtime SHA256,
        # exact manifest, disk readiness and simulated rollback evidence.
        # Stage still rechecks Runtime processes, file locks, disk and hashes.
        . (Join-Path $PSScriptRoot 'ansel-release-attestation.ps1')
        $attested = Assert-AnselReleaseAttestation -Manifest $files -RuntimeRoot $runtimeRoot -AttestationPath $AttestationPath -ExpectedGitHead $releaseHead -RehearsalRoot (Join-Path $repoRoot 'build_test\AnselStageRehearsal') -ToolingRoot $PSScriptRoot
        if (-not $attested.Verified -or $attested.FileCount -ne $files.Count) {
            throw 'The release attestation did not validate this exact package.'
        }
        $headJustBeforeStage = [string](& git -C $repoRoot rev-parse HEAD)
        if ($LASTEXITCODE -ne 0 -or $headJustBeforeStage.Trim() -ne $releaseHead) {
            throw 'Git HEAD changed immediately before staging. Aborting release.'
        }
        $staged = Invoke-AnselStageTransaction -Manifest $files -RuntimeRoot $runtimeRoot -BackupRoot $backupRoot -PinnedSnapshot $attested.Entries
        Write-Output "Staged Game Filter ($($staged.AppliedCount) changed files from $($staged.FileCount) manifest entries). Backup and recovery journal: $($staged.BackupRoot)"
    }
}
