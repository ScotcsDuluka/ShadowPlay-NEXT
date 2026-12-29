# Compiles/runs ONLY the offline data-location test of the OSC host: the real
# src/OscDataPaths.h (no CEF) plus OscDataPathsTest.cpp, from a folder under
# %TEMP%. Does not start the host, read a configuration or write any file.
$ErrorActionPreference = 'Stop'
$vswhere = Join-Path ${env:ProgramFiles(x86)} 'Microsoft Visual Studio\Installer\vswhere.exe'
if (-not (Test-Path -LiteralPath $vswhere)) { throw 'Visual Studio vswhere not found' }
$vs = & $vswhere -latest -products * -requires Microsoft.VisualStudio.Component.VC.Tools.x86.x64 -property installationPath
if (-not $vs) { throw 'Visual Studio C++ workload not found' }
$vcvars = Join-Path $vs 'VC\Auxiliary\Build\vcvars64.bat'
if (-not (Test-Path -LiteralPath $vcvars)) { throw "vcvars64.bat not found: $vcvars" }
$srcDir = Join-Path $PSScriptRoot '..\src'
$testSource = Join-Path $PSScriptRoot 'OscDataPathsTest.cpp'
$tempDir = Join-Path $env:TEMP ('ShadowPlayOscDataPaths-' + $PID)
New-Item -ItemType Directory -Force -Path $tempDir | Out-Null
$exe = Join-Path $tempDir 'OscDataPathsTest.exe'
$oldLocation = Get-Location
try {
    Set-Location $tempDir
    $command = 'call "' + $vcvars + '" >nul && cl.exe /nologo /EHsc /std:c++17 /W4 /WX /DWINVER=0x0601 /D_WIN32_WINNT=0x601 /DNOMINMAX /Fe:"' + $exe + '" /I"' + $srcDir + '" "' + $testSource + '" /link shell32.lib && "' + $exe + '"'
    & cmd.exe /d /s /c $command
    if ($LASTEXITCODE -ne 0) { throw "OSC data-location test failed: exit $LASTEXITCODE" }
} finally {
    Set-Location $oldLocation
}
