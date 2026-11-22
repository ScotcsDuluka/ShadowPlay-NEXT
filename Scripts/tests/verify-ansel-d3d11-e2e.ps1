# WO-SPN-RECOVERY-02 — real D3D11 ReShade/Ansel integration in a test-owned process.
# Never modifies any game, production Runtime, capture pipeline, mic or screen recording.
param([int]$Frames = 550, [switch]$SkipBuild, [switch]$TestPreset)
$ErrorActionPreference = 'Stop'
if ($Frames -lt 200 -or $Frames -gt 1800) { throw 'Frames must be between 200 and 1800.' }
$repo = Split-Path -Parent (Split-Path -Parent $PSScriptRoot)
$anselRoot = Join-Path $repo 'Project\NVIDIA Adapter\Ansel Adapter\ReShade Ansel'
$tests = Join-Path $anselRoot 'tests'
$vendor = Join-Path $repo 'Build\Dx9Validation\ReShade\ReShade64.dll'
$scriptPath = Join-Path $repo 'Scripts\tests\ansel-d3d11-live-http.test.js'
$fixtureExe = Join-Path $tests 'bin\x64\Release\D3D11 Ansel Live Fixture.exe'
$anselDll = Join-Path $anselRoot 'bin\x64\Release\NVIDIA Ansel Adapter.dll'
$shaderFile = Join-Path $tests 'fixtures\AnselE2E.fx'
$runtimeRoot = Join-Path $repo 'Build\NVIDIA ShadowPlay'
$critical = @(
    (Join-Path $runtimeRoot 'NVIDIA Adapter\CrossIntegrity\NVIDIA Ansel Adapter.dll'),
    (Join-Path $runtimeRoot 'NVIDIA Adapter\CrossIntegrity\NVIDIA OSC Adapter Hook.dll'),
    (Join-Path $runtimeRoot 'Overlay On-Screen Control\NVIDIA NodeAPI\index.js')
)
function Hash([string]$path) {
    if (-not (Test-Path -LiteralPath $path -PathType Leaf)) { throw "Required file missing: $path" }
    return (Get-FileHash -LiteralPath $path -Algorithm SHA256).Hash
}
$before = @($critical | ForEach-Object { Hash $_ })
if (-not $SkipBuild) {
    $vs = 'C:\Program Files\Microsoft Visual Studio\18\Community\MSBuild\Current\Bin\MSBuild.exe'
    foreach ($project in @((Join-Path $anselRoot 'NVIDIA Ansel Adapter.vcxproj'),
            (Join-Path $tests 'D3D11 Ansel Live Fixture.vcxproj'))) {
        & $vs $project /p:Configuration=Release /p:Platform=x64 /m:1 /nr:false /v:minimal /nologo
        if ($LASTEXITCODE -ne 0) { throw "Native fixture build failed: $project ($LASTEXITCODE)" }
    }
}
foreach ($file in @($vendor,$scriptPath,$fixtureExe,$anselDll,$shaderFile)) {
    if (-not (Test-Path -LiteralPath $file -PathType Leaf)) { throw "Required fixture file missing: $file" }
}
& node --check $scriptPath
if ($LASTEXITCODE -ne 0) { throw 'Live HTTP test syntax check failed.' }

$tag = (Get-Date -Format 'yyyyMMdd-HHmmss') + '-' + [guid]::NewGuid().ToString('N').Substring(0,8)
$dir = Join-Path $repo ('build_test\SPN_AnselD3D11_E2E\' + $tag)
$shaders = Join-Path $dir 'Shaders'
[IO.Directory]::CreateDirectory($shaders) | Out-Null
Copy-Item -LiteralPath $fixtureExe -Destination (Join-Path $dir 'D3D11 Ansel Live Fixture.exe')
Copy-Item -LiteralPath $vendor -Destination (Join-Path $dir 'dxgi.dll')
Copy-Item -LiteralPath $anselDll -Destination (Join-Path $dir 'NVIDIA Ansel Adapter.dll')
Copy-Item -LiteralPath $shaderFile -Destination (Join-Path $shaders 'AnselE2E.fx')
[IO.File]::WriteAllLines((Join-Path $dir 'ReShade.ini'), @(
    '[GENERAL]', 'EffectSearchPaths=.\Shaders', 'TextureSearchPaths=.\Shaders',
    'PresetPath=.\ReShadePreset.ini', 'PerformanceMode=0', 'SkipLoadingDisabledEffects=0',
    'NoReloadOnInit=0','[OVERLAY]','TutorialProgress=4'
))
[IO.File]::WriteAllLines((Join-Path $dir 'ReShadePreset.ini'), @(
    'Techniques=FixtureTint@AnselE2E.fx', 'TechniqueSorting=FixtureTint@AnselE2E.fx'
))
$exe = Join-Path $dir 'D3D11 Ansel Live Fixture.exe'
$ansel = Join-Path $dir 'NVIDIA Ansel Adapter.dll'
$info = [Diagnostics.ProcessStartInfo]::new($exe)
$info.Arguments = 'system "' + $ansel + '" ' + $Frames
$info.WorkingDirectory = $dir
$info.UseShellExecute = $false
$info.CreateNoWindow = $false
$info.RedirectStandardOutput = $true
$info.RedirectStandardError = $true
$process = [Diagnostics.Process]::Start($info)
if (-not $process) { throw 'Test fixture process failed to start.' }
Write-Output "E2E_TEST_DIR=$dir"
Write-Output "E2E_FIXTURE_PID=$($process.Id)"
try {
    $nodeArgs = @($scriptPath, [string]$process.Id, '--expect-filter')
    if ($TestPreset) { $nodeArgs += '--expect-preset' }
    & node @nodeArgs
    $nodeExit = $LASTEXITCODE
    Write-Output "E2E_HTTP_TEST_EXIT=$nodeExit"
    $completed = $process.WaitForExit(90000)
    $process.Refresh()
    if (-not $completed) {
        throw "Test-owned fixture did not exit in time (PID $($process.Id)); no process terminated automatically."
    }
    $stdoutText = $process.StandardOutput.ReadToEnd()
    $stderrText = $process.StandardError.ReadToEnd()
    Write-Output $stdoutText.TrimEnd()
    if ($stderrText) { Write-Output "FIXTURE_STDERR=$($stderrText.TrimEnd())" }
    Write-Output "E2E_FIXTURE_EXIT=$($process.ExitCode)"
    if ($nodeExit -ne 0) { throw "Real ReShade/Ansel/NodeAPI HTTP test failed: exit $nodeExit" }
    if ($process.ExitCode -ne 0) { throw "D3D11 fixture failed: exit $($process.ExitCode)" }
    $log = Join-Path $dir 'ReShade.log'
    if (-not (Test-Path -LiteralPath $log)) { throw 'Vendor ReShade did not write a diagnostic log.' }
    $logs = [IO.File]::ReadAllText($log)
    if (-not $logs.Contains('Successfully compiled') -or -not $logs.Contains('AnselE2E.fx') -or
        -not $logs.Contains('created NVIDIAAnsel.')) {
        throw 'Vendor ReShade missing real effect compilation or Ansel Pipe evidence.'
    }
    Write-Output 'PASS VENDOR_EFFECT_COMPILATION_AND_NATIVE_PIPE_LOG'
    & node $scriptPath $process.Id --expect-disconnected
    if ($LASTEXITCODE -ne 0) { throw 'Native pipe did not disappear after fixture exit.' }
    Write-Output 'PASS REAL_NATIVE_PIPE_DISCONNECT_AFTER_RUNTIME_EXIT'
    $after = @($critical | ForEach-Object { Hash $_ })
    for ($i=0; $i -lt $before.Count; $i++) {
        if ($before[$i] -ne $after[$i]) { throw "Production Runtime checksum changed: $($critical[$i])" }
    }
    Write-Output 'PASS PRODUCTION_RUNTIME_HASHES_UNCHANGED'
    Write-Output 'PASS REAL D3D11 ReShade + Ansel + NodeAPI + OSC + Shader Control E2E'
} finally {
    $process.Dispose()
}
