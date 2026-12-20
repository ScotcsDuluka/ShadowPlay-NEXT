@echo off
rem NEXT Overlay harness - opens the new UI in Edge as an app window.
rem Edge uses its own profile (out\profile) and resolves no external hostname,
rem because this UI sends telemetry to NVIDIA.
setlocal
set "HERE=%~dp0"
set "EDGE=%ProgramFiles(x86)%\Microsoft\Edge\Application\msedge.exe"
if not exist "%EDGE%" set "EDGE=%ProgramFiles%\Microsoft\Edge\Application\msedge.exe"
if not exist "%HERE%out" mkdir "%HERE%out"

powershell -NoProfile -Command "try{$null=Invoke-WebRequest -UseBasicParsing http://127.0.0.1:8124/__crimson/health -TimeoutSec 2; exit 0}catch{exit 1}"
if errorlevel 1 start "NEXT Overlay harness" /min "%SystemRoot%\System32\cmd.exe" /c node "%HERE%serve.cjs"
rem wait until the server answers (up to about 5 seconds)
powershell -NoProfile -Command "for($i=0;$i -lt 20;$i++){try{$null=Invoke-WebRequest -UseBasicParsing http://127.0.0.1:8124/__crimson/health -TimeoutSec 1; exit 0}catch{Start-Sleep -Milliseconds 250}}; exit 1"

start "" "%EDGE%" --app=http://127.0.0.1:8124/ --user-data-dir="%HERE%out\profile" --host-resolver-rules="MAP * ~NOTFOUND , EXCLUDE localhost, EXCLUDE 127.0.0.1" --no-first-run --no-default-browser-check --window-size=1280,800
endlocal
