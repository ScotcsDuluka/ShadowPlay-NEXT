@echo off
setlocal
pushd "%~dp0"
set "OUT=%~dp0..\..\Build\Build-Validation\SDK-Viewer"
set "ARCH=x64"
set "VC=vcvars64.bat"
if /i "%~1"=="x86" (
  set "ARCH=x86"
  set "VC=vcvarsamd64_x86.bat"
  set "OUT=%OUT%\x86"
)
if not exist "%OUT%" mkdir "%OUT%"
where cl.exe >nul 2>nul
if errorlevel 1 (
  for /f "usebackq tokens=*" %%i in (`"%ProgramFiles(x86)%\Microsoft Visual Studio\Installer\vswhere.exe" -latest -products * -requires Microsoft.VisualStudio.Component.VC.Tools.x86.x64 -property installationPath`) do call "%%i\VC\Auxiliary\Build\%VC%"
)
if not "%VSCMD_ARG_TGT_ARCH%"=="%ARCH%" exit /b 1
echo 1 ICON "src\\NV.ico" > "%OUT%\viewer.rc"
rc /nologo /fo "%OUT%\viewer.res" "%OUT%\viewer.rc" || exit /b 2
cl /nologo /std:c++17 /O2 /W4 /MT /EHsc /utf-8 /DUNICODE /D_UNICODE src\main.cpp "%OUT%\viewer.res" /Fo"%OUT%\viewer.obj" /Fe"%OUT%\SDK Viewer.exe" /link /SUBSYSTEM:WINDOWS || exit /b 3
cl /nologo /std:c++17 /O2 /W4 /MT /EHsc /utf-8 tests\sample.cpp /Fo"%OUT%\sample.obj" /Fe"%OUT%\sdk-test.exe" || exit /b 4
"%OUT%\sdk-test.exe" || exit /b 5
cl /nologo /std:c++17 /O2 /W4 /MT /EHsc /utf-8 src\presentmon.cpp /Fo"%OUT%\presentmon.obj" /Fe"%OUT%\sdk-presentmon.exe" || exit /b 6
"%OUT%\sdk-presentmon.exe" --self-test || exit /b 7
cl /nologo /std:c++17 /O2 /W4 /MT /EHsc /utf-8 /LD src\next_hardware.cpp /Fo"%OUT%\hardware.obj" /Fe"%OUT%\NEXT Hardware.dll" /link /IMPLIB:"%OUT%\hardware.lib" || exit /b 8
cl /nologo /std:c++17 /O2 /W4 /MT /EHsc /utf-8 tests\hardware.cpp /Fo"%OUT%\hardware-test.obj" /Fe"%OUT%\hardware-test.exe" || exit /b 9
"%OUT%\hardware-test.exe" "%OUT%\NEXT Hardware.dll" || exit /b 10
if /i "%ARCH%"=="x64" (
  cl /nologo /std:c++17 /O2 /W4 /MT /EHsc /utf-8 /DUNICODE /D_UNICODE src\sdk_cpu_sensors.cpp /Fo"%OUT%\cpu-sensors.obj" /Fe"%OUT%\SDK CPU Sensors.exe" /link /SUBSYSTEM:WINDOWS || exit /b 11
  copy /y "third_party\PawnIO-0.2.11\IntelMSR.bin" "%OUT%\IntelMSR.bin" >nul || exit /b 12
  copy /y "third_party\PawnIO-0.2.11\COPYING" "%OUT%\PawnIO-COPYING.txt" >nul || exit /b 13
  copy /y "third_party\PawnIO-0.2.11\NOTICE.txt" "%OUT%\PawnIO-NOTICE.txt" >nul || exit /b 14
)
popd
