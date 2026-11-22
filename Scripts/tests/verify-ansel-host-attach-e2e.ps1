# WO-SPN-RECOVERY-03: real Host-mediated Ansel attachment, TEST-OWNED D3D11 process only.
# Never targets games, deployed product processes, screen capture, or user documents.
# No staging, shutdown or process termination is performed by this script.
param([int]$Frames=900, [switch]$SkipBuild, [switch]$TestPreset, [switch]$UseContainerRoute)
$ErrorActionPreference='Stop'
if($Frames -lt 400 -or $Frames -gt 2500){throw 'Frames must be 400..2500'}
$repo=Split-Path -Parent (Split-Path -Parent $PSScriptRoot)
$anselRoot=Join-Path $repo 'Project\NVIDIA Adapter\Ansel Adapter\ReShade Ansel'
$hostRoot=Join-Path $repo 'Project\NVIDIA Adapter\OSC Adapter'
$nativeTests=Join-Path $anselRoot 'tests'
$project=Join-Path $nativeTests 'D3D11 Ansel Live Fixture.vcxproj'
$fixtureSrc=Join-Path $nativeTests 'bin\x64\Release\D3D11 Ansel Live Fixture.exe'
$anselSrc=Join-Path $anselRoot 'bin\x64\Release\NVIDIA Ansel Adapter.dll'
$hookSrc=Join-Path $hostRoot 'Duluka Hook\bin\x64\Release\NVIDIA OSC Adapter Hook.dll'
$hostOut=Join-Path $hostRoot 'bin\x64\Release\net10.0-windows10.0.26100.0\win-x64'
$shaderSrc=Join-Path $nativeTests 'fixtures\AnselE2E.fx'
$vendor=Join-Path $repo 'Build\Dx9Validation\ReShade\ReShade64.dll'
$nodeTest=Join-Path $repo 'Scripts\tests\ansel-d3d11-live-http.test.js'
$runtime=Join-Path $repo 'Build\NVIDIA ShadowPlay'
$critical=@(
  (Join-Path $runtime 'NVIDIA Adapter\CrossIntegrity\NVIDIA Ansel Adapter.dll'),
  (Join-Path $runtime 'NVIDIA Adapter\CrossIntegrity\NVIDIA OSC Adapter Hook.dll'),
  (Join-Path $runtime 'Overlay On-Screen Control\NVIDIA NodeAPI\index.js')
)
function Sha([string]$p) {
  if(-not(Test-Path -LiteralPath $p -PathType Leaf)){throw "Missing required file: $p"}
  (Get-FileHash -LiteralPath $p -Algorithm SHA256).Hash
}
$before=@($critical|ForEach-Object {Sha $_})
$vs='C:\Program Files\Microsoft Visual Studio\18\Community\MSBuild\Current\Bin\MSBuild.exe'
if(-not $SkipBuild) {
  foreach($proj in @(
      (Join-Path $anselRoot 'NVIDIA Ansel Adapter.vcxproj'),
      (Join-Path $hostRoot 'NVIDIA OSC Adapter Host.csproj'),
      $project) + $(if($UseContainerRoute){@(Join-Path $hostRoot 'Duluka Hook\NVIDIA OSC Adapter.vcxproj')}else{@()})) {
    & $vs $proj /p:Configuration=Release /p:Platform=x64 /m:1 /nr:false /v:minimal /nologo
    if($LASTEXITCODE -ne 0){throw "Build failed: $proj"}
  }
} elseif(-not(Test-Path -LiteralPath $fixtureSrc -PathType Leaf)) {
  & $vs $project /p:Configuration=Release /p:Platform=x64 /m:1 /nr:false /v:minimal /nologo
  if($LASTEXITCODE -ne 0){throw 'Test-owned D3D11 fixture build failed'}
}
& node --check $nodeTest
if($LASTEXITCODE -ne 0){throw 'HTTP integration JS syntax failure'}
$hostFiles=@('NVIDIA OSC Adapter.exe','NVIDIA OSC Adapter.dll',
             'NVIDIA OSC Adapter.deps.json','NVIDIA OSC Adapter.runtimeconfig.json')
foreach($f in $hostFiles){$null=Sha (Join-Path $hostOut $f)}
foreach($f in @($fixtureSrc,$anselSrc,$vendor,$shaderSrc)){$null=Sha $f}
if($UseContainerRoute){$null=Sha $hookSrc}
$tag=(Get-Date -Format 'yyyyMMdd-HHmmss')+'-'+[guid]::NewGuid().ToString('N').Substring(0,8)
$dir=Join-Path $repo ('build_test\SPN_AnselD3D11_E2E\HostAttach-'+$tag)
$shaders=Join-Path $dir 'Shaders'
[IO.Directory]::CreateDirectory($shaders)|Out-Null
Copy-Item -LiteralPath $fixtureSrc -Destination (Join-Path $dir 'D3D11 Ansel Live Fixture.exe')
Copy-Item -LiteralPath $anselSrc -Destination (Join-Path $dir 'NVIDIA Ansel Adapter.dll')
if($UseContainerRoute){Copy-Item -LiteralPath $hookSrc -Destination (Join-Path $dir 'NVIDIA OSC Adapter Hook.dll')}
Copy-Item -LiteralPath $vendor -Destination (Join-Path $dir 'dxgi.dll')
Copy-Item -LiteralPath $shaderSrc -Destination (Join-Path $shaders 'AnselE2E.fx')
foreach($f in $hostFiles){Copy-Item -LiteralPath (Join-Path $hostOut $f) -Destination (Join-Path $dir $f)}
[IO.File]::WriteAllLines((Join-Path $dir 'ReShade.ini'),@(
  '[GENERAL]','EffectSearchPaths=.\Shaders','TextureSearchPaths=.\Shaders',
  'PresetPath=.\ReShadePreset.ini','PerformanceMode=0','SkipLoadingDisabledEffects=0',
  'NoReloadOnInit=0','[OVERLAY]','TutorialProgress=4'
))
[IO.File]::WriteAllLines((Join-Path $dir 'ReShadePreset.ini'),@(
  'Techniques=FixtureTint@AnselE2E.fx','TechniqueSorting=FixtureTint@AnselE2E.fx'
))
$exe=Join-Path $dir 'D3D11 Ansel Live Fixture.exe'
$hostExe=Join-Path $dir 'NVIDIA OSC Adapter.exe'
$name='SPNHostFixture'+[guid]::NewGuid().ToString('N').Substring(0,8)
$fixtureStart=[Diagnostics.ProcessStartInfo]::new($exe)
$fixtureStart.Arguments='system none '+$Frames
$fixtureStart.WorkingDirectory=$dir
$fixtureStart.UseShellExecute=$false
$fixtureStart.CreateNoWindow=$false
$fixture=[Diagnostics.Process]::Start($fixtureStart)
if(-not $fixture){throw 'Test-owned fixture failed to start'}
Write-Output "HOST_E2E_SANDBOX=$dir"
Write-Output "HOST_E2E_TARGET_PID=$($fixture.Id)"
$hostProcess=$null
try {
  Start-Sleep -Milliseconds 1300
  if($fixture.HasExited){throw "Fixture exited before Host attach: $($fixture.ExitCode)"}
  $baseArgs='--game-pid '+$fixture.Id+' --game-name '+$name+
      ' --game-executable "'+$exe+'" --elevation-retry true'
  if(-not $UseContainerRoute){$baseArgs+=' --render-api d3d11 --ansel-only true'}
  $probeStart=[Diagnostics.ProcessStartInfo]::new($hostExe)
  $probeStart.UseShellExecute=$false
  $probeStart.WorkingDirectory=$dir
  $probeStart.Arguments=$baseArgs+' --probe-only true'
  $probe=[Diagnostics.Process]::Start($probeStart)
  if(-not $probe){throw 'Test-owned Host probe could not start'}
  try {
    if(-not $probe.WaitForExit(5000)){throw 'Host passive probe timed out (not terminated)'}
    if($probe.ExitCode -ne 0){throw "Host passive probe failed: $($probe.ExitCode)"}
    Write-Output 'PASS HOST_PASSIVE_PROBE_IDENTITY_AND_D3D11_MODULES'
  } finally { $probe.Dispose() }
  # Negative tests must fail before remote attachment. They target ONLY our fixture PID.
  $wrongIdentity=$baseArgs.Replace('--game-executable "'+$exe+'"','--game-executable "'+$hostExe+'"')
  $wrongApi=if($UseContainerRoute){$baseArgs+' --render-api d3d9'}else{$baseArgs.Replace('--render-api d3d11','--render-api d3d9')}
  $denied=@(
    @{Kind='WRONG_TARGET_IDENTITY'; Arguments=$wrongIdentity},
    @{Kind='WRONG_RENDER_API'; Arguments=$wrongApi}
  )
  foreach($case in $denied){
    $denyStart=[Diagnostics.ProcessStartInfo]::new($hostExe)
    $denyStart.UseShellExecute=$false
    $denyStart.WorkingDirectory=$dir
    $denyStart.Arguments=$case.Arguments
    $deniedProcess=[Diagnostics.Process]::Start($denyStart)
    if(-not $deniedProcess){throw "Could not start negative Host case: $($case.Kind)"}
    try {
      if(-not $deniedProcess.WaitForExit(6000)){throw "Denied Host case timed out: $($case.Kind)"}
      if($deniedProcess.ExitCode -ne 1){throw "Host accepted unsafe attachment $($case.Kind): exit=$($deniedProcess.ExitCode)"}
      Write-Output "PASS HOST_REFUSES_$($case.Kind)"
    }finally{$deniedProcess.Dispose()}
  }
  & node $nodeTest $fixture.Id --expect-disconnected
  if($LASTEXITCODE -ne 0){throw 'Negative Host tests unexpectedly established an Ansel pipe'}
  Write-Output 'PASS HOST_NEGATIVE_TESTS_LEFT_TARGET_UNMODIFIED'
  $attachStart=[Diagnostics.ProcessStartInfo]::new($hostExe)
  $attachStart.UseShellExecute=$false
  $attachStart.WorkingDirectory=$dir
  $attachStart.Arguments=$baseArgs
  $hostProcess=[Diagnostics.Process]::Start($attachStart)
  if(-not $hostProcess){throw 'Host attachment process could not start'}
  Write-Output "HOST_E2E_ATTACH_PID=$($hostProcess.Id)"
  $nodeArgs=@($nodeTest,[string]$fixture.Id,'--expect-filter')
  if($TestPreset){$nodeArgs+='--expect-preset'}
  & node @nodeArgs
  $nodeExit=$LASTEXITCODE
  Write-Output "HOST_NATIVE_HTTP_TEST_EXIT=$nodeExit"
  if($hostProcess.HasExited -and -not $fixture.HasExited) {
    throw "Host exited before target fixture, code=$($hostProcess.ExitCode)"
  }
  $exited=$fixture.WaitForExit(90000)
  $fixture.Refresh()
  if(-not $exited){throw "Test-owned target still running (PID $($fixture.Id)), no automatic termination"}
  Write-Output "HOST_E2E_TARGET_EXIT=$($fixture.ExitCode)"
  if($fixture.ExitCode -ne 0){throw 'Test fixture crashed'}
  $hostExited=$hostProcess.WaitForExit(8000)
  $hostProcess.Refresh()
  if(-not $hostExited){throw "Host did not detach after target exit; PID $($hostProcess.Id)"}
  Write-Output "HOST_E2E_ATTACH_EXIT=$($hostProcess.ExitCode)"
  if($hostProcess.ExitCode -ne 0){throw 'Host returned a failure code'}
  $logPath=Join-Path $env:LOCALAPPDATA 'NVIDIA\OSC Adapter\Logs\adapter-host.log'
  if(-not(Test-Path -LiteralPath $logPath -PathType Leaf)){throw 'Host diagnostic log unavailable'}
  $log=[IO.File]::ReadAllText($logPath)
  $attachMarker=if($UseContainerRoute){'DXGI adapter loaded for '}else{'Ansel filter adapter loaded for '}
  if(-not $log.Contains($attachMarker+$name+' (game PID '+$fixture.Id+').')){
    throw "Missing Host-side evidence for test-owned PID=$($fixture.Id), route=$attachMarker"
  }
  Write-Output ($(if($UseContainerRoute){'PASS CONTAINER_STYLE_HOST_LOADED_OSC_HOOK_IN_FIXTURE'}else{'PASS HOST_INJECTED_ANSEL_ADDON_IN_TEST_OWNED_FIXTURE'}))
  $reshadeLog=Join-Path $dir 'ReShade.log'
  $text=[IO.File]::ReadAllText($reshadeLog)
  if(-not $text.Contains('created NVIDIAAnsel.') -or -not $text.Contains('Successfully compiled')) {
    throw 'Missing native ReShade D3D11 add-on or shader compilation log'
  }
  if($nodeExit -ne 0){throw "NodeAPI/OSC integration failed: $nodeExit"}
  & node $nodeTest $fixture.Id --expect-disconnected
  if($LASTEXITCODE -ne 0){throw 'Host-driven fixture pipe did not disconnect cleanly'}
  Write-Output 'PASS HOST_E2E_NATIVE_PIPE_AND_HTTP_DISCONNECT'
  $after=@($critical|ForEach-Object {Sha $_})
  for($i=0;$i -lt $before.Count;$i++){
    if($before[$i] -ne $after[$i]){throw "Production Runtime changed: $($critical[$i])"}
  }
  Write-Output 'PASS PRODUCTION_RUNTIME_HASHES_UNCHANGED'
  Write-Output ($(if($UseContainerRoute){'PASS CONTAINER_STYLE_D3D11_HOST_HOOK_RE_SHADE_ANSEL_HTTP_E2E'}else{'PASS HOST-MEDIATED D3D11 ReShade/Ansel Pipe/NodeAPI/OSC SHADER E2E'}))
} finally {
  if($hostProcess){$hostProcess.Dispose()}
  $fixture.Dispose()
}
