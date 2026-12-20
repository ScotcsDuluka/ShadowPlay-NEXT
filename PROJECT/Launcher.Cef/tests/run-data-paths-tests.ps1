# Compiles/runs ONLY the offline data-location test: the REAL
# src/launcher_util.cpp (no CEF headers) plus data_paths_test.cpp, from a
# folder under %TEMP%. Does not open the Launcher, read live configuration or
# write any file (SHGetFolderPathW is asked for folders that already exist).
$ErrorActionPreference = 'Stop'
$vswhere = Join-Path ${env:ProgramFiles(x86)} 'Microsoft Visual Studio\Installer\vswhere.exe'
if (-not (Test-Path -LiteralPath $vswhere)) { throw 'Visual Studio vswhere not found' }
$vs = & $vswhere -latest -products * -requires Microsoft.VisualStudio.Component.VC.Tools.x86.x64 -property installationPath
if (-not $vs) { throw 'Visual Studio C++ workload not found' }
$vcvars = Join-Path $vs 'VC\Auxiliary\Build\vcvars64.bat'
if (-not (Test-Path -LiteralPath $vcvars)) { throw "vcvars64.bat not found: $vcvars" }
$srcDir = Join-Path $PSScriptRoot '..\src'
$testSource = Join-Path $PSScriptRoot 'data_paths_test.cpp'
$tempDir = Join-Path $env:TEMP ('ShadowPlayLauncherDataPaths-' + $PID)
New-Item -ItemType Directory -Force -Path $tempDir | Out-Null
$exe = Join-Path $tempDir 'data_paths_test.exe'
$oldLocation = Get-Location
try {
    Set-Location $tempDir
    # The same Windows/CRT macros as Launcher.vcxproj, so the real source is
    # read exactly as the product build reads it (only warnings stay fatal).
    $macros = '/DWINVER=0x0601 /D_WIN32_WINNT=0x601 /DNOMINMAX /DWIN32_LEAN_AND_MEAN /D_CRT_SECURE_NO_WARNINGS'
    # Libraries of what launcher_util.cpp grew since the pre-flight test was
    # written: window shutdown, loopback HTTP, the Windows known folders.
    $libs = '/link user32.lib ws2_32.lib shell32.lib'
    $command = 'call "' + $vcvars + '" >nul && cl.exe /nologo /EHsc /std:c++17 /W4 /WX ' + $macros + ' /Fe:"' + $exe + '" /I"' + $srcDir + '" "' + $testSource + '" "' + (Join-Path $srcDir 'launcher_util.cpp') + '" ' + $libs + ' && "' + $exe + '"'
    & cmd.exe /d /s /c $command
    if ($LASTEXITCODE -ne 0) { throw "Launcher data-location test failed: exit $LASTEXITCODE" }
} finally {
    Set-Location $oldLocation
}
