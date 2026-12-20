@echo off
setlocal
set "SVC=NEXT Container"
set "EXE=%~dp0NEXT Container.exe"
:menu
cls
echo ShadowPlay NEXT - Container Service
echo 1. Uninstall
echo 2. Install / Repair (configure and start automatically)
echo 3. Start
echo 4. Stop
echo 5. Status
echo 0. Exit
choice /c 123450 /n /m "Select: "
if errorlevel 6 exit /b
if errorlevel 5 goto status
if errorlevel 4 goto stop
if errorlevel 3 goto start
if errorlevel 2 goto install
goto uninstall
:install
if not exist "%EXE%" (
 echo NEXT Container.exe missing.
 goto done
)
start "" /wait "%EXE%"
goto done
:uninstall
sc.exe stop "%SVC%"
powershell.exe -NoProfile -Command "$s=Get-Service -Name '%SVC%' -ErrorAction Stop; $s.WaitForStatus('Stopped',[TimeSpan]::FromSeconds(20))"
if errorlevel 1 goto done
sc.exe delete "%SVC%"
goto done
:start
sc.exe start "%SVC%"
goto done
:stop
sc.exe stop "%SVC%"
goto done
:status
sc.exe qc "%SVC%"
sc.exe query "%SVC%"
:done
echo.
echo Administrative rights are required for changes.
pause
goto menu