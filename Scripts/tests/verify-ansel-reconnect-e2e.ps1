# Two real test-owned D3D11/Ansel process lifetimes share ONE NodeAPI route.
# No production process, game, microphone or screen recording is involved.
param([int]$Frames=550,[switch]$SkipBuild)
$ErrorActionPreference='Stop'
if($Frames -lt 300 -or $Frames -gt 2500){throw 'Frames must be between 300 and 2500'}
$repo=Split-Path -Parent (Split-Path -Parent $PSScriptRoot)
$native=Join-Path $repo 'Project\NVIDIA Adapter\Ansel Adapter\ReShade Ansel'
$fixtureProject=Join-Path $native 'tests\D3D11 Ansel Live Fixture.vcxproj'
$fixture=Join-Path $native 'tests\bin\x64\Release\D3D11 Ansel Live Fixture.exe'
$ansel=Join-Path $native 'bin\x64\Release\NVIDIA Ansel Adapter.dll'
$shader=Join-Path $native 'tests\fixtures\AnselE2E.fx'
$vendor=Join-Path $repo 'Build\Dx9Validation\ReShade\ReShade64.dll'
$nodeScript=Join-Path $repo 'Scripts\tests\ansel-d3d11-reconnect.test.js'
$runtime=Join-Path $repo 'Build\NVIDIA ShadowPlay'
$critical=@(
  (Join-Path $runtime 'NVIDIA Adapter\CrossIntegrity\NVIDIA Ansel Adapter.dll'),
  (Join-Path $runtime 'NVIDIA Adapter\CrossIntegrity\NVIDIA OSC Adapter Hook.dll'),
  (Join-Path $runtime 'Overlay On-Screen Control\NVIDIA NodeAPI\index.js')
)
function Hash([string]$f){if(-not(Test-Path -LiteralPath $f -PathType Leaf)){throw "Missing file: $f"};(Get-FileHash -LiteralPath $f -Algorithm SHA256).Hash}
$before=@($critical|ForEach-Object{Hash $_})
if(-not $SkipBuild -or -not(Test-Path -LiteralPath $fixture)){
  $ms='C:\Program Files\Microsoft Visual Studio\18\Community\MSBuild\Current\Bin\MSBuild.exe'
  & $ms $fixtureProject /p:Configuration=Release /p:Platform=x64 /m:1 /nr:false /v:minimal /nologo
  if($LASTEXITCODE -ne 0){throw "D3D11 fixture build failed: $LASTEXITCODE"}
}
foreach($f in @($fixture,$ansel,$shader,$vendor,$nodeScript)){$null=Hash $f}
& node --check $nodeScript
if($LASTEXITCODE -ne 0){throw 'Node reconnect test syntax failure'}
$tag=(Get-Date -Format 'yyyyMMdd-HHmmss')+'-'+[guid]::NewGuid().ToString('N').Substring(0,8)
$dir=Join-Path $repo ('build_test\SPN_AnselD3D11_E2E\Reconnect-'+$tag)
$shaders=Join-Path $dir 'Shaders'
[IO.Directory]::CreateDirectory($shaders)|Out-Null
Copy-Item -LiteralPath $fixture -Destination (Join-Path $dir 'D3D11 Ansel Live Fixture.exe')
Copy-Item -LiteralPath $ansel -Destination (Join-Path $dir 'NVIDIA Ansel Adapter.dll')
Copy-Item -LiteralPath $vendor -Destination (Join-Path $dir 'dxgi.dll')
Copy-Item -LiteralPath $shader -Destination (Join-Path $shaders 'AnselE2E.fx')
[IO.File]::WriteAllLines((Join-Path $dir 'ReShade.ini'),@(
  '[GENERAL]','EffectSearchPaths=.\Shaders','TextureSearchPaths=.\Shaders',
  'PresetPath=.\ReShadePreset.ini','PerformanceMode=0','SkipLoadingDisabledEffects=0',
  'NoReloadOnInit=0','[OVERLAY]','TutorialProgress=4'
))
[IO.File]::WriteAllLines((Join-Path $dir 'ReShadePreset.ini'),@(
  'Techniques=FixtureTint@AnselE2E.fx','TechniqueSorting=FixtureTint@AnselE2E.fx'
))
Write-Output "RECONNECT_E2E_SANDBOX=$dir"
& node $nodeScript $dir $Frames
$nodeExit=$LASTEXITCODE
Write-Output "RECONNECT_NODE_EXIT=$nodeExit"
if($nodeExit -ne 0){throw 'Two-process NodeAPI route recovery failed'}
$after=@($critical|ForEach-Object{Hash $_})
for($i=0;$i -lt $before.Count;$i++){
  if($before[$i] -ne $after[$i]){throw "Production Runtime changed: $($critical[$i])"}
}
Write-Output 'PASS RECONNECT_PRODUCTION_RUNTIME_HASHES_UNCHANGED'
Write-Output 'PASS TWO REAL D3D11 RESHADE RUNTIMES ONE PERSISTENT NODEAPI ROUTE'
