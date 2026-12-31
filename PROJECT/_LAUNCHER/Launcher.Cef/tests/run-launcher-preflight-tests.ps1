# Compiles/runs ONLY the offline pre-flight test: the REAL src/launcher_util.cpp
# (no CEF headers) plus preflight_test.cpp against a fixture tree inside
# %TEMP%. Does not open the Launcher, enumerate/stop user processes, call APIs,
# or touch live config.
$ErrorActionPreference = 'Stop'
$vswhere = Join-Path ${env:ProgramFiles(x86)} 'Microsoft Visual Studio\Installer\vswhere.exe'
if (-not (Test-Path -LiteralPath $vswhere)) { throw 'Visual Studio vswhere not found' }
$vs = & $vswhere -latest -products * -requires Microsoft.VisualStudio.Component.VC.Tools.x86.x64 -property installationPath
if (-not $vs) { throw 'Visual Studio C++ workload not found' }
$vcvars = Join-Path $vs 'VC\Auxiliary\Build\vcvars64.bat'
if (-not (Test-Path -LiteralPath $vcvars)) { throw "vcvars64.bat not found: $vcvars" }
$srcDir = Join-Path $PSScriptRoot '..\src'
$testSource = Join-Path $PSScriptRoot 'preflight_test.cpp'
$tempDir = Join-Path $env:TEMP ('ShadowPlayLauncherPreflightTests-' + $PID)
New-Item -ItemType Directory -Force -Path $tempDir | Out-Null
$exe = Join-Path $tempDir 'preflight_test.exe'
$oldLocation = Get-Location
try {
    Set-Location $tempDir
    $command = 'call "' + $vcvars + '" >nul && cl.exe /nologo /EHsc /std:c++17 /W4 /WX /Fe:"' + $exe + '" /I"' + $srcDir + '" "' + $testSource + '" "' + (Join-Path $srcDir 'launcher_util.cpp') + '" && "' + $exe + '"'
    & cmd.exe /d /s /c $command
    if ($LASTEXITCODE -ne 0) { throw "Launcher preflight regression failed: exit $LASTEXITCODE" }
} finally {
    Set-Location $oldLocation
}
