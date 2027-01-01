#requires -Version 5.1
param([switch]$DeployDev,[switch]$DeployUserDev,[switch]$DeployUserArtifact)
$ErrorActionPreference='Stop'
if(($DeployDev -and ($DeployUserDev -or $DeployUserArtifact)) -or ($DeployUserDev -and $DeployUserArtifact)){throw 'Choose exactly one Container deployment mode'}
. (Join-Path $PSScriptRoot 'Version.ps1')
if($null -eq $SpnBuildTransaction -and !$DeployUserArtifact){
    $spnScript=$PSCommandPath; $spnArgs=@{}; foreach($key in $PSBoundParameters.Keys){$spnArgs[$key]=$PSBoundParameters[$key]}
    Invoke-SpnVersionedBuild -BuildRoot (Split-Path -Parent $PSScriptRoot) -Build { & $spnScript @spnArgs }
    return
}
$b=Split-Path -Parent $PSScriptRoot
. (Join-Path $PSScriptRoot 'DevOutput.ps1')
$dev=Get-SpnDevOutputRoot -BuildRoot $b
$r=Split-Path -Parent $b
$v=Get-SpnBuildVersion $b
$p=Join-Path $r 'PROJECT\_BUILD\NEXT Container'
$env:SPN_BUILD_VERSION=$v.Version
$env:CARGO_HOME='D:\Development\Rust\cargo'
$env:RUSTUP_HOME='D:\Development\Rust\rustup'
$env:Path="$env:CARGO_HOME\bin;$env:Path"
$env:CARGO_TARGET_DIR='D:\Development\Rust\build\nvcontainer-p0'
$env:SPN_RC='C:\Program Files (x86)\Windows Kits\10\bin\10.0.26100.0\x64\rc.exe'
if(!$DeployUserArtifact){
 Push-Location -LiteralPath $p
 try{
  & cargo test --release --locked --offline --lib
  if($LASTEXITCODE -ne 0){throw 'Rust tests failed'}
  & cargo build --release --locked --offline --bin NEXT-Container
  if($LASTEXITCODE -ne 0){throw 'Rust build failed'}
  $userFeatures=@()
  if($DeployDev -or $DeployUserDev){$userFeatures=@("--features","dev-manual")}
  & cargo build --release --locked --offline --bin NEXT-Container-User @userFeatures
  if($LASTEXITCODE -ne 0){throw 'Rust build failed'}
 }finally{Pop-Location}
}
# cargo cannot emit names with spaces: built name -> deployed name
$final=[ordered]@{'NEXT-Container.exe'='NEXT Container.exe';'NEXT-Container-User.exe'='NEXT Container User.exe'}
$src=Join-Path $env:CARGO_TARGET_DIR 'release'
$dst=Join-Path $dev 'NEXT Container'
Add-Type -AssemblyName System.Drawing
foreach($n in $final.Keys){
 $f=Get-Item -LiteralPath (Join-Path $src $n)
 $i=$f.VersionInfo
 $t=$final[$n]
 if($i.FileVersion -ne $v.Version -or $i.ProductVersion -ne $v.Version -or $i.CompanyName -ne 'Duluka Studios' -or $i.ProductName -ne 'ShadowPlay NEXT' -or $i.OriginalFilename -ne $t){throw "Invalid metadata: $n"}
 $icon=[Drawing.Icon]::ExtractAssociatedIcon($f.FullName)
 if(!$icon){throw "Icon unavailable: $n"}
 $icon.Dispose()
 "VERIFIED $t $($i.FileVersion) $($f.Length) bytes"
}
# Build-lease verification keys (public) come from the tracked lease-public-keys.txt.
# The service binary verifies leases with them: a build missing a key its lane
# needs can never be authorized, so it fails here instead of being deployed locked.
# DEV lanes serve the installed DEV identity (CBTTEST); a CBT1 release needs both.
$keys=@{}; foreach($line in Get-Content -LiteralPath (Join-Path $p 'lease-public-keys.txt')){ $t=$line.Trim(); if($t -and -not $t.StartsWith('#') -and $t.Contains('=')){ $k,$v2=$t.Split('=',2); $keys[$k]=$v2.Trim().ToLower() } }
$service=[IO.File]::ReadAllText((Join-Path $src 'NEXT-Container.exe'),[Text.Encoding]::GetEncoding(28591))
$required=@('CBTTEST'); if($v.Tag -eq 'CBT1' -and !$DeployDev -and !$DeployUserDev){$required+='CBT1'}
foreach($channel in $required){ $k=$keys[$channel]; if(!$k){throw "Lease verification key for $channel is not provisioned in lease-public-keys.txt"}; if(!$service.Contains($k)){throw "Built NEXT Container.exe does not embed the $channel lease verification key"} }
"VERIFIED lease keys embedded: $($required -join ', ')"
if(!$DeployDev -and !$DeployUserDev -and !$DeployUserArtifact){return}
# WBHelper has its own build and deployment lane.
$layout=[ordered]@{
 'NEXT-Container.exe'=@('NEXT Container.exe','NEXT Container')
 'NEXT-Container-User.exe'=@('NEXT Container User.exe','NEXT Container')
}
$deployNames=if($DeployDev){@($layout.Keys)}else{@('NEXT-Container-User.exe')}
$files=@(foreach($n in $deployNames){@{S=(Join-Path $src $n);T=$layout[$n][0];D=(Join-Path $dev $layout[$n][1])}})
if($DeployDev){$files+=@{S=(Join-Path $p 'Container-Service.bat');T='Container-Service.bat';D=(Join-Path $dev 'NEXT Container')};$files+=@{S=(Join-Path $p 'src\NEXT Container\core\user_startup.ps1');T='user_startup.ps1';D=(Join-Path $dev 'NEXT Container')}}
# Nothing of DEV may run from a file that is about to be replaced.
$processes=@(Get-CimInstance Win32_Process)
$running=@(foreach($x in $files){$target=[IO.Path]::GetFullPath((Join-Path $x.D $x.T));$processes|Where-Object{$_.ExecutablePath -and [IO.Path]::GetFullPath($_.ExecutablePath) -ieq $target}})
if($running.Count){throw 'DEV Container or Container User is running; no files replaced'}
$backup=Join-Path $PSScriptRoot ('Staging\Container-Backup-'+[guid]::NewGuid().ToString('N'))
[IO.Directory]::CreateDirectory($backup)>$null
foreach($x in $files){[IO.Directory]::CreateDirectory($x.D)>$null}
foreach($x in $files){$d=Join-Path $x.D $x.T;if(Test-Path -LiteralPath $d){Copy-Item -LiteralPath $d -Destination (Join-Path $backup $x.T)}}
try{
 foreach($x in $files){
  $d=Join-Path $x.D $x.T
  Copy-Item -LiteralPath $x.S -Destination $d -Force
  if((Get-FileHash -LiteralPath $x.S).Hash -ne (Get-FileHash -LiteralPath $d).Hash){throw "Hash mismatch: $($x.T)"}
  "DEPLOYED $($x.T) $((Get-Item -LiteralPath $d).VersionInfo.FileVersion)"
 }
}catch{
 foreach($x in $files){$old=Join-Path $backup $x.T;$d=Join-Path $x.D $x.T;if(Test-Path -LiteralPath $old){Copy-Item -LiteralPath $old -Destination $d -Force}else{Remove-Item -LiteralPath $d -ErrorAction SilentlyContinue}}
 throw
}

# No configuration is staged into DEV: Container.config.json lives in the shared
# data folder (%ProgramData%\ShadowPlay NEXT DEV) and NEXT Container.exe
# writes it. The service creates the folder and its Logs on start.
"BACKUP $backup ; version transaction handled by Build Manager; no process started"