#requires -Version 5.1
param([switch]$DeployDev)
$ErrorActionPreference='Stop'
. (Join-Path $PSScriptRoot 'Version.ps1')
if($null -eq $SpnBuildTransaction){
    $spnScript=$PSCommandPath; $spnArgs=@{}; foreach($key in $PSBoundParameters.Keys){$spnArgs[$key]=$PSBoundParameters[$key]}
    Invoke-SpnVersionedBuild -BuildRoot (Split-Path -Parent $PSScriptRoot) -Build { & $spnScript @spnArgs }
    return
}
$b=Split-Path -Parent $PSScriptRoot
. (Join-Path $PSScriptRoot 'DevOutput.ps1')
$dev=Get-SpnDevOutputRoot -BuildRoot $b
$r=Split-Path -Parent $b
$v=Get-SpnBuildVersion $b
$p=Join-Path $r 'PROJECT\_BUILD\Overlay On-Screen Control\OSC\NEXT ShadowPlay\NEXT WBHelper'
$env:SPN_BUILD_VERSION=$v.Version
$env:CARGO_HOME='D:\Development\Rust\cargo'
$env:RUSTUP_HOME='D:\Development\Rust\rustup'
$env:Path="$env:CARGO_HOME\bin;$env:Path"
$env:CARGO_TARGET_DIR='D:\Development\Rust\build\next-wbhelper'
$env:SPN_RC='C:\Program Files (x86)\Windows Kits\10\bin\10.0.26100.0\x64\rc.exe'
Push-Location -LiteralPath $p
try{
 & cargo test --release --locked --offline --bin NEXT-WBHelper
 if($LASTEXITCODE -ne 0){throw 'WBHelper tests failed'}
 & cargo build --release --locked --offline --bin NEXT-WBHelper
 if($LASTEXITCODE -ne 0){throw 'Rust build failed'}
}finally{Pop-Location}
# cargo cannot emit names with spaces: built name -> deployed name
$final=[ordered]@{'NEXT-WBHelper.exe'='NEXT WBHelper.exe'}
$src=Join-Path $env:CARGO_TARGET_DIR 'release'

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
if(!$DeployDev){return}
# Built file -> deployed name and folder under Build-DEV. The Rust host of the Node
# service locates index.js and NvNode.exe under OSC\Backend; the container programs have
# their own folder.
$layout=[ordered]@{


 'NEXT-WBHelper.exe'=@('NEXT WBHelper.exe','Overlay On-Screen Control\NEXT WBHelper')
}
$files=@(foreach($n in $layout.Keys){@{S=(Join-Path $src $n);T=$layout[$n][0];D=(Join-Path $dev $layout[$n][1])}})

# Nothing of DEV may run from a file that is about to be replaced.
$processes=@(Get-CimInstance Win32_Process)
$running=@(foreach($x in $files){$target=[IO.Path]::GetFullPath((Join-Path $x.D $x.T));$processes|Where-Object{$_.ExecutablePath -and [IO.Path]::GetFullPath($_.ExecutablePath) -ieq $target}})
if($running.Count){throw 'DEV WBHelper is running; no files replaced'}
$backup=Join-Path $PSScriptRoot ('Staging\WBHelper-Backup-'+[guid]::NewGuid().ToString('N'))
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

"BACKUP $backup ; version transaction handled by Build Manager; no process started"