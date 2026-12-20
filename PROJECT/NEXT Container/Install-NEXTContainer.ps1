#requires -Version 5.1
[CmdletBinding()]
param([string]$ExpectedSid)
$ErrorActionPreference = 'Stop'

function Assert-ServiceOwner($Service, [string]$Executable) {
    $line = ([string]$Service.PathName).Trim()
    if ($line -notmatch '^(?:"([^"]+)"|([^"]+?\.exe))\s+--service$') {
        throw "A different NEXT Container service is already installed. Check its executable path in Status."
    }
    $registered = if ($Matches[1]) { $Matches[1] } else { $Matches[2] }
    if ([IO.Path]::GetFullPath($registered) -ine $Executable -or
        $Service.StartName -notin @('NT AUTHORITY\LocalService','LocalService','NT AUTHORITY\Local Service')) {
        throw "Existing NEXT Container belongs to a different build or account. No settings were changed."
    }
}

function Invoke-InstallFlow($Service, [string]$Executable, [bool]$OverlayEnabled,
                            [scriptblock]$Provision, [scriptblock]$Create,
                            [scriptblock]$AutoStart, [scriptblock]$Restart,
                            [scriptblock]$Start, [scriptblock]$Verify) {
    if ($Service) {
        Assert-ServiceOwner $Service $Executable
        if ($Service.State -notin @('Running','Stopped')) { throw 'Wait until NEXT Container is Running or Stopped.' }
        if ($Service.State -eq 'Running' -and $OverlayEnabled) {
            throw 'Turn OFF Overlay in Launcher before using Install / Repair on a running service.'
        }
    }
    $changed = & $Provision
    if (!$Service) { & $Create }
    elseif ($Service.StartMode -ne 'Auto') { & $AutoStart }

    if (!$Service -or $Service.State -eq 'Stopped') { & $Start }
    elseif ($changed) { & $Restart }

    & $Verify
}

function Get-ExistingService {
    Get-CimInstance Win32_Service -Filter "Name='NEXT Container'" -ErrorAction Stop
}

try {
    $identity = [Security.Principal.WindowsIdentity]::GetCurrent()
    $sid = $identity.User.Value
    if ($ExpectedSid -and $ExpectedSid -ne $sid) {
        throw 'UAC used a different Windows account. Run installation with the same account that opens Launcher.'
    }
    $principal = New-Object Security.Principal.WindowsPrincipal($identity)
    if (!$principal.IsInRole([Security.Principal.WindowsBuiltInRole]::Administrator)) {
        if ($ExpectedSid) { throw 'The installer did not receive administrator rights.' }
        $ps = Join-Path $PSHOME 'powershell.exe'
        $argsText = '-NoProfile -File "' + $PSCommandPath + '" -ExpectedSid "' + $sid + '"'
        $child = Start-Process -FilePath $ps -ArgumentList $argsText -Verb RunAs -WindowStyle Hidden -Wait -PassThru
        exit $child.ExitCode
    }

    $root = (Resolve-Path -LiteralPath (Split-Path -Parent $PSScriptRoot)).ProviderPath
    $exe = Join-Path $PSScriptRoot 'NEXT Container.exe'
    $provisionPath = Join-Path $root 'Provision-OverlayControl.ps1'
    foreach ($path in $root,$PSScriptRoot,$exe,$provisionPath) {
        $item = Get-Item -LiteralPath $path -Force
        if ($item.Attributes -band [IO.FileAttributes]::ReparsePoint) { throw "Installer does not use linked paths: $path" }
    }
    if (!(Test-Path -LiteralPath (Join-Path $root 'Launcher.exe') -PathType Leaf) -or
        !(Test-Path -LiteralPath $exe -PathType Leaf) -or
        !(Test-Path -LiteralPath $provisionPath -PathType Leaf)) { throw 'This Build DEV is missing Launcher or Container setup files.' }

    # The real SCM service must never be installed using an ephemeral data override.
    if ($env:SHADOWPLAY_NEXT_DATA) { throw 'Close the test environment and start Container-Service.bat from the Build DEV folder normally.' }

    $leaf = Split-Path -Leaf $root
    $dataName = if ($leaf -ieq 'ShadowPlay NEXT' -or $leaf -match '^\d+\.\d+\.\d+\.\d+ \[.+\]$') {'ShadowPlay NEXT'}
        elseif ($leaf.EndsWith('-TEST')) {'ShadowPlay NEXT TEST'} else {'ShadowPlay NEXT DEV'}
    $launcherConfig = Join-Path (Join-Path $env:ProgramData $dataName) 'Launcher.config.json'
    $enabled = $false
    if (Test-Path -LiteralPath $launcherConfig -PathType Leaf) {
        $enabled = (Get-Content -LiteralPath $launcherConfig -Raw | ConvertFrom-Json).OSC.Enabled -eq $true
    }
    $name = 'NEXT Container'
    $existing = Get-ExistingService
    $quotedBin = '"' + $exe + '" --service'
    $provision = {
        $result = @(& $provisionPath -Root $root -RequireCurrentClient)
        # The provisioner logs no token value; keep account identifiers out of the installer output.
        return [bool]($result | Where-Object {$_ -like 'CHANGED:*'})
    }
    $create = {
        $svcClass = Get-CimClass -ClassName Win32_Service -ErrorAction Stop
        $res = Invoke-CimMethod -CimClass $svcClass -MethodName Create -Arguments @{
            Name=$name; DisplayName=$name; PathName=$quotedBin; ServiceType=[byte]16
            ErrorControl=[byte]1; StartMode='Automatic'; DesktopInteract=$false
            StartName='NT AUTHORITY\LocalService'
        } -ErrorAction Stop
        if ($res.ReturnValue -ne 0) { throw "Windows could not create NEXT Container (status $($res.ReturnValue))." }
        Assert-ServiceOwner (Get-ExistingService) $exe
    }
    $auto = { Set-Service -Name $name -StartupType Automatic -ErrorAction Stop }
    $restart = {
        Stop-Service -Name $name -ErrorAction Stop
        (Get-Service -Name $name).WaitForStatus('Stopped',[TimeSpan]::FromSeconds(15))
        Start-Service -Name $name -ErrorAction Stop
    }
    $start = { Start-Service -Name $name -ErrorAction Stop }
    $verify = {
        (Get-Service -Name $name).WaitForStatus('Running',[TimeSpan]::FromSeconds(15))
        $final = Get-ExistingService
        Assert-ServiceOwner $final $exe
        if ($final.State -ne 'Running' -or $final.StartMode -ne 'Auto') { throw 'Service did not remain running with automatic startup.' }
        $pipe = [IO.Pipes.NamedPipeClientStream]::new('.', 'Duluka.ShadowPlay.Next.Control.v1',
            ([IO.Pipes.PipeAccessRights]::ReadData -bor [IO.Pipes.PipeAccessRights]::WriteData -bor [IO.Pipes.PipeAccessRights]::Synchronize),
            [IO.Pipes.PipeOptions]::Asynchronous, [Security.Principal.TokenImpersonationLevel]::Identification, [IO.HandleInheritability]::None)
        try {
            $pipe.Connect(4500)
            $req = [Text.Encoding]::UTF8.GetBytes('{"v":1,"command":"core.ping"}')
            $write = $pipe.WriteAsync($req,0,$req.Length)
            if (!$write.Wait(1500)) { throw 'Timed out verifying Overlay Control request.' }
            $buf = New-Object byte[] 256
            $read = $pipe.ReadAsync($buf,0,$buf.Length)
            if (!$read.Wait(1500) -or $read.Result -le 0) { throw 'Overlay Control did not acknowledge startup.' }
            $reply = [Text.Encoding]::UTF8.GetString($buf,0,$read.Result) | ConvertFrom-Json
            if ($reply.ok -ne $true -or $reply.result -ne 'pong') { throw 'Unexpected response from Overlay Control.' }
        } finally { $pipe.Dispose() }
    }
    Invoke-InstallFlow $existing $exe $enabled $provision $create $auto $restart $start $verify
    Write-Host 'NEXT Container: automatic startup enabled, service running, Overlay Control verified.'
    exit 0
} catch {
    Write-Error -Message $_.Exception.Message -ErrorAction Continue
    exit 1
}