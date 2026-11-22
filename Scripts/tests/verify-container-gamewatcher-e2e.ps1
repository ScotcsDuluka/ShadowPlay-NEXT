# Real Container GameWatcher/strict SHA/Host/OSC Hook/Ansel E2E, but the
# ONLY target is a test-owned D3D11 fixture inside build_test.
# No Production catalog edit, no real game target, no screen/recording.
param([switch]$SkipBuild)
$ErrorActionPreference='Stop'
$repo=Split-Path -Parent (Split-Path -Parent $PSScriptRoot)
$ansel=Join-Path $repo 'Project\NVIDIA Adapter\Ansel Adapter\ReShade Ansel'
$oscRoot=Join-Path $repo 'Project\NVIDIA Adapter\OSC Adapter'
$tests=Join-Path $repo 'Project\NVIDIA Container\Tests'
$sourceExe=Join-Path $ansel 'tests\bin\x64\Release\D3D11 Ansel Live Fixture.exe'
$shader=Join-Path $ansel 'tests\fixtures\AnselE2E.fx'
$anselDll=Join-Path $ansel 'bin\x64\Release\NVIDIA Ansel Adapter.dll'
$hook=Join-Path $oscRoot 'Duluka Hook\bin\x64\Release\NVIDIA OSC Adapter Hook.dll'
$vendor=Join-Path $repo 'Build\Dx9Validation\ReShade\ReShade64.dll'
$hostDir=Join-Path $oscRoot 'bin\x64\Release\net10.0-windows10.0.26100.0\win-x64'
$nodeCommand=Get-Command node -ErrorAction Stop
$nodeExe=$nodeCommand.Source
$nodeTest=Join-Path $repo 'Scripts\tests\ansel-d3d11-live-http.test.js'
$project=Join-Path $tests 'GameWatcherFixtureE2E.Tests.csproj'
if(-not $SkipBuild) {
    $ms='C:\Program Files\Microsoft Visual Studio\18\Community\MSBuild\Current\Bin\MSBuild.exe'
    foreach($file in @(
        (Join-Path $ansel 'NVIDIA Ansel Adapter.vcxproj'),
        (Join-Path $oscRoot 'Duluka Hook\NVIDIA OSC Adapter.vcxproj'),
        (Join-Path $oscRoot 'NVIDIA OSC Adapter Host.csproj'),
        (Join-Path $ansel 'tests\D3D11 Ansel Live Fixture.vcxproj')
    )) {
        & $ms $file /p:Configuration=Release /p:Platform=x64 /m:1 /nr:false /v:minimal /nologo
        if($LASTEXITCODE -ne 0){throw "Fixture dependency build failed: $file"}
    }
}
$hostNames=@('NVIDIA OSC Adapter.exe','NVIDIA OSC Adapter.dll',
    'NVIDIA OSC Adapter.deps.json','NVIDIA OSC Adapter.runtimeconfig.json')
foreach($path in @($sourceExe,$shader,$anselDll,$hook,$vendor,$nodeExe,$nodeTest,$project)) {
    if(-not(Test-Path -LiteralPath $path -PathType Leaf)){throw "Missing fixture dependency: $path"}
}
$active=@(
    (Join-Path $repo 'Build\NVIDIA ShadowPlay\NVIDIA Adapter\CrossIntegrity\NVIDIA Ansel Adapter.dll'),
    (Join-Path $repo 'Build\NVIDIA ShadowPlay\NVIDIA Adapter\CrossIntegrity\NVIDIA OSC Adapter Hook.dll'),
    (Join-Path $repo 'Build\NVIDIA ShadowPlay\Overlay On-Screen Control\NVIDIA NodeAPI\index.js')
)
$old=@($active|ForEach-Object{(Get-FileHash -LiteralPath $_ -Algorithm SHA256).Hash})
$stamp=(Get-Date -Format 'yyyyMMdd-HHmmss')+'-'+[guid]::NewGuid().ToString('N').Substring(0,8)
$dir=Join-Path $repo ('build_test\SPN_AnselD3D11_E2E\Watcher-'+$stamp)
$shaders=Join-Path $dir 'Shaders'
[IO.Directory]::CreateDirectory($shaders)|Out-Null
Copy-Item -LiteralPath $sourceExe -Destination (Join-Path $dir 'SPN-TestOwned-D3D11.exe')
Copy-Item -LiteralPath $anselDll -Destination (Join-Path $dir 'NVIDIA Ansel Adapter.dll')
Copy-Item -LiteralPath $hook -Destination (Join-Path $dir 'NVIDIA OSC Adapter Hook.dll')
Copy-Item -LiteralPath $vendor -Destination (Join-Path $dir 'dxgi.dll')
Copy-Item -LiteralPath $shader -Destination (Join-Path $shaders 'AnselE2E.fx')
foreach($name in $hostNames) {
    Copy-Item -LiteralPath (Join-Path $hostDir $name) -Destination (Join-Path $dir $name)
}
[IO.File]::WriteAllLines((Join-Path $dir 'ReShade.ini'),@(
    '[GENERAL]','EffectSearchPaths=.\Shaders','TextureSearchPaths=.\Shaders',
    'PresetPath=.\ReShadePreset.ini','PerformanceMode=0','SkipLoadingDisabledEffects=0',
    'NoReloadOnInit=0','[OVERLAY]','TutorialProgress=4'
))
[IO.File]::WriteAllLines((Join-Path $dir 'ReShadePreset.ini'),@(
    'Techniques=FixtureTint@AnselE2E.fx','TechniqueSorting=FixtureTint@AnselE2E.fx'
))
Write-Output "GAMEWATCHER_E2E_SANDBOX=$dir"
& dotnet run --project $project -c Release -- $dir $nodeExe $nodeTest
$testExit=$LASTEXITCODE
Write-Output "GAMEWATCHER_E2E_TEST_EXIT=$testExit"
$after=@($active|ForEach-Object{(Get-FileHash -LiteralPath $_ -Algorithm SHA256).Hash})
for($i=0;$i -lt $old.Count;$i++){
    if($old[$i] -ne $after[$i]){throw "Production runtime hash changed: $($active[$i])"}
}
Write-Output 'PASS GAMEWATCHER_TEST_PRODUCTION_RUNTIME_HASHES_UNCHANGED'
# No injected module was attached to a real game. Wait only for our own
# finite fixture and its own Host (no Stop-Process or system-level Kill).
$deadline=[DateTime]::UtcNow.AddSeconds(30)
do {
    $owned=@(Get-CimInstance Win32_Process|Where-Object{
        $_.ExecutablePath -and $_.ExecutablePath.StartsWith($dir+[IO.Path]::DirectorySeparatorChar,[StringComparison]::OrdinalIgnoreCase)
    })
    if($owned.Count -eq 0){break}
    Start-Sleep -Milliseconds 300
}while([DateTime]::UtcNow -lt $deadline)
if($owned.Count -gt 0){throw "Test-owned fixture process still running after timeout: $($owned[0].ProcessId)"}
Write-Output 'PASS GAMEWATCHER_TEST_OWNED_PROCESSES_EXITED'
if($testExit -ne 0){throw "GameWatcher test-owned real attachment failed, exit=$testExit"}
Write-Output 'PASS REAL CONTAINER GAMEWATCHER PINNED_FIXTURE SHA256->HOST->OSC_HOOK->RESHADE_ANSEL->HTTP'
