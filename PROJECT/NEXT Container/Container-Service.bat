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
set "SPN_TASK_EXE=%~dp0NEXT Container User.exe"
set "SPN_TASK_MODE=remove"
set "SPN_TASK_SCRIPT=%~dp0user_startup.ps1"
if not exist "%~dp0user_startup.ps1" (
 echo user_startup.ps1 missing. Nothing uninstalled.
 goto done
)
powershell.exe -NoProfile -NonInteractive -Command "$s=Get-CimInstance Win32_Service | Where-Object Name -eq 'NEXT Container'; $expected=[char]34+[IO.Path]::GetFullPath($env:EXE)+[char]34+' --service'; if($s -and ($s.PathName -ine $expected -or $s.StartName -ine 'NT AUTHORITY\LocalService')){Write-Error 'A different build or account owns NEXT Container. Nothing removed.'; exit 4}; $env:SPN_TASK_SID=[Security.Principal.WindowsIdentity]::GetCurrent().User.Value; & $env:SPN_TASK_SCRIPT; exit $LASTEXITCODE"
if errorlevel 1 (
 echo Container User startup cleanup failed. Service was not removed.
 goto done
)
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