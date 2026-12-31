# Embedded by the Container installer. No SYSTEM, credentials, or Launcher UI.
$ErrorActionPreference='Stop'
$ProgressPreference='SilentlyContinue'
$taskName='NEXT Container User'
$taskPath='\'
$worker=$env:SPN_TASK_EXE
$sid=$env:SPN_TASK_SID
$mode=$env:SPN_TASK_MODE
function Resolve-Sid([string]$value) {
 if ([string]::IsNullOrWhiteSpace($value)) { return '' }
 try { return ([Security.Principal.SecurityIdentifier]::new($value)).Value } catch {
  try { return ([Security.Principal.NTAccount]::new($value)).Translate([Security.Principal.SecurityIdentifier]).Value } catch { return '' }
 }
}
try {
 if ($sid -notmatch '^S-\d-(?:\d+-)+\d+$' -or -not [IO.Path]::IsPathRooted($worker) -or [IO.Path]::GetFileName($worker) -ine 'NEXT Container User.exe' -or -not (Test-Path -LiteralPath $worker -PathType Leaf)) { throw 'Invalid startup worker path or desktop SID.' }
 $worker=[IO.Path]::GetFullPath($worker)
 $account=([Security.Principal.SecurityIdentifier]::new($sid)).Translate([Security.Principal.NTAccount]).Value
 if ((Resolve-Sid $account) -ne $sid) {throw 'Desktop account SID could not be resolved.'}
 $previous=$env:SPN_TASK_PREVIOUS_EXE
 if ($previous) {$previous=[IO.Path]::GetFullPath($previous);if([IO.Path]::GetFileName($previous) -ine 'NEXT Container User.exe'){throw 'Invalid previous worker.'}}
 function Assert-PriorRuntimeClosed([string]$PreviousWorker,[string]$NextWorker){
 if (!$PreviousWorker -or $PreviousWorker -ieq $NextWorker){return}
 $priorRoot=[IO.Path]::GetDirectoryName([IO.Path]::GetDirectoryName($PreviousWorker))
 $priorLauncher=Join-Path $priorRoot 'Launcher.exe'
 if (@(Get-CimInstance Win32_Process -Filter "Name='Launcher.exe'" | Where-Object ExecutablePath -ieq $priorLauncher).Count){throw 'Close the previous package Launcher before switching packages. Existing service is unchanged.'}
 $capturePaths=@('NEXT Capture.exe','Duluka-Capture-Manual.exe','Duluka-Capture-Worker.exe')|ForEach-Object {Join-Path (Join-Path $priorRoot 'NEXT Capture') $_}
 $captures=@(Get-CimInstance Win32_Process -Filter "Name='NEXT Capture.exe' OR Name='Duluka-Capture-Manual.exe' OR Name='Duluka-Capture-Worker.exe'")
 foreach($capture in $captures){
  if ([string]::IsNullOrWhiteSpace($capture.ExecutablePath)){throw 'Capture process ownership is unknown. Close the previous recording owner before switching.'}
  if($capturePaths -icontains $capture.ExecutablePath){throw 'Capture from the previous build is still running. Close it safely before switching; no recording or service was stopped.'}
 }
}

 if ($mode -eq 'switch-query'){Assert-PriorRuntimeClosed $previous $worker}
$shouldStart=$env:SPN_TASK_START -ne '0'
 $old=Get-ScheduledTask -TaskPath $taskPath -ErrorAction Stop | Where-Object TaskName -ieq $taskName
 if ($old) {
  $actions=@($old.Actions)
  $owner=Resolve-Sid $old.Principal.UserId
  $actual=if($actions.Count -eq 1){[IO.Path]::GetFullPath(([string]$actions[0].Execute).Trim('"'))}else{''}
  if ($actions.Count -ne 1 -or ($actual -ine $worker -and (!$previous -or $actual -ine $previous)) -or $owner -ne $sid) { throw 'A different installation or account owns the NEXT Container User task; nothing replaced.' }
  if (![string]::IsNullOrEmpty($actions[0].Arguments) -or [string]$old.Principal.LogonType -ne 'Interactive' -or [string]$old.Principal.RunLevel -ne 'Limited') {throw 'Unexpected task action arguments or privilege policy; nothing replaced.'}
  $trigger=@($old.Triggers)
  $valid=$actual -ieq $worker -and $trigger.Count -eq 1 -and $trigger[0].CimClass.CimClassName -eq 'MSFT_TaskLogonTrigger' -and (Resolve-Sid $trigger[0].UserId) -eq $sid -and $trigger[0].Enabled -and [string]::IsNullOrEmpty($actions[0].Arguments) -and $actions[0].WorkingDirectory -ieq [IO.Path]::GetDirectoryName($worker) -and [string]$old.Principal.LogonType -eq 'Interactive' -and [string]$old.Principal.RunLevel -eq 'Limited' -and $old.Settings.Enabled -and [string]$old.Settings.MultipleInstances -eq 'IgnoreNew' -and $old.Settings.StartWhenAvailable -and -not $old.Settings.DisallowStartIfOnBatteries -and -not $old.Settings.StopIfGoingOnBatteries -and [string]$old.Settings.ExecutionTimeLimit -eq 'PT0S' -and $old.Settings.RestartCount -eq 3 -and [string]$old.Settings.RestartInterval -eq 'PT1M'
    if ($mode -eq 'recover-query') {
   # Path, SID, action count, arguments and limited interactive principal
   # were verified above. Repair outdated triggers/working directory too.
   exit 0
  }
if ($mode -eq 'remove') {
   if ($old.State -eq 'Running') { Stop-ScheduledTask -TaskName $taskName -TaskPath $taskPath }
   Unregister-ScheduledTask -TaskName $taskName -TaskPath $taskPath -Confirm:$false
   exit 0
  }
  if ($valid -and (!$previous -or $previous -ieq $worker -or $mode -eq 'query' -or $mode -eq 'switch-query')) { exit 0 }
 }
 if ($mode -eq 'remove') { exit 0 }
 if ($mode -eq 'query' -or $mode -eq 'recover-query' -or $mode -eq 'switch-query') { exit 3 }
 if ($mode -ne 'ensure') { throw 'Unknown task setup operation.' }
 # If changing packages, refuse to race a still-open prior Launcher. Only the
 # previously verified exact path and same desktop SID may be stopped.
 $oldWorker=@()
 if ($previous -and $previous -ine $worker) {
  $priorRoot=[IO.Path]::GetDirectoryName([IO.Path]::GetDirectoryName($previous))
  $priorLauncher=Join-Path $priorRoot 'Launcher.exe'
  if (@(Get-CimInstance Win32_Process -Filter "Name='Launcher.exe'" | Where-Object ExecutablePath -ieq $priorLauncher).Count) {
   throw 'Close the previous package Launcher before switching packages.'
  }
  Assert-PriorRuntimeClosed $previous $worker
  $oldWorker=@(Get-CimInstance Win32_Process -Filter "Name='NEXT Container User.exe'" | Where-Object ExecutablePath -ieq $previous)
  foreach($p in $oldWorker){if((Invoke-CimMethod -InputObject $p -MethodName GetOwnerSid).Sid -ne $sid){throw 'Previous worker has an unexpected account.'}}
 }
 $oldXml=if($old){Export-ScheduledTask -TaskName $taskName -TaskPath $taskPath}else{$null}
 $oldRunning=$old -and $old.State -eq 'Running'
 $registered=$false
 try {
  if($oldRunning -and $previous -and $previous -ine $worker){Stop-ScheduledTask -TaskName $taskName -TaskPath $taskPath}
  foreach($p in $oldWorker){
    $live=Get-CimInstance Win32_Process -Filter ("ProcessId="+$p.ProcessId) -ErrorAction SilentlyContinue
    if($live -and $live.ExecutablePath -ieq $previous -and $live.CreationDate -eq $p.CreationDate -and (Invoke-CimMethod -InputObject $live -MethodName GetOwnerSid).Sid -eq $sid) {
       $proc=Get-Process -Id $p.ProcessId -ErrorAction SilentlyContinue
       if($proc){$null=$proc.Handle;if($proc.Path -ine $previous -or [Math]::Abs(($proc.StartTime-$p.CreationDate).TotalSeconds) -gt 1){throw 'Previous process identity changed.'};$proc.Kill()}
       if($proc -and !$proc.WaitForExit(5000)){throw 'Previous Container User did not exit.'}
    }
  }
 $action=New-ScheduledTaskAction -Execute $worker -WorkingDirectory ([IO.Path]::GetDirectoryName($worker))
 $trigger=New-ScheduledTaskTrigger -AtLogOn -User $account
 $principal=New-ScheduledTaskPrincipal -UserId $account -LogonType Interactive -RunLevel Limited
 $settings=New-ScheduledTaskSettingsSet -MultipleInstances IgnoreNew -StartWhenAvailable -AllowStartIfOnBatteries -DontStopIfGoingOnBatteries -ExecutionTimeLimit ([TimeSpan]::Zero) -RestartCount 3 -RestartInterval (New-TimeSpan -Minutes 1)
 if ($old) { $registerOptions=@{Force=$true} } else { $registerOptions=@{} }
 Register-ScheduledTask -TaskName $taskName -TaskPath $taskPath -Action $action -Trigger $trigger -Principal $principal -Settings $settings -Description 'Starts the per-user NEXT Container supervisor at Windows sign-in. OSC follows its saved on/off preference.' @registerOptions | Out-Null
 $registered=$true
 # A running worker already holds its desktop-session mutex; duplicate launch exits harmlessly.
 if($shouldStart){Start-ScheduledTask -TaskName $taskName -TaskPath $taskPath}
 } catch {
  if($registered){
   if($oldXml){Register-ScheduledTask -TaskName $taskName -TaskPath $taskPath -Xml $oldXml -Force|Out-Null}
   else{Unregister-ScheduledTask -TaskName $taskName -TaskPath $taskPath -Confirm:$false}
  }
  if($oldRunning){Start-ScheduledTask -TaskName $taskName -TaskPath $taskPath}
  elseif($oldWorker.Count -and $previous){Start-Process -FilePath $previous -WorkingDirectory ([IO.Path]::GetDirectoryName($previous)) -WindowStyle Hidden}
  throw
 }
 exit 0
} catch {
 [Console]::Error.WriteLine($_.Exception.Message)
 if ($_.CategoryInfo.Category -eq 'PermissionDenied' -or $_.Exception.HResult -eq -2147024891) { exit 5 }
 exit 4
}
