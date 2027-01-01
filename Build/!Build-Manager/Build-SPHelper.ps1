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
$p=Join-Path $r 'PROJECT\_BUILD\NEXT SPHelper'
$env:SPN_BUILD_VERSION=$v.Version
$env:CARGO_HOME='D:\Development\Rust\cargo'
$env:RUSTUP_HOME='D:\Development\Rust\rustup'
$env:Path="$env:CARGO_HOME\bin;$env:Path"
$env:CARGO_TARGET_DIR='D:\Development\Rust\build\sphelper-p0'
$env:SPN_RC='C:\Program Files (x86)\Windows Kits\10\bin\10.0.26100.0\x64\rc.exe'
Push-Location -LiteralPath $p
try{
 & cargo test --release --locked --offline --bin NEXT-SPHelper
 if($LASTEXITCODE -ne 0){throw 'Rust tests failed'}
 & cargo build --release --locked --offline --bin NEXT-SPHelper
 if($LASTEXITCODE -ne 0){throw 'Rust build failed'}
}finally{Pop-Location}
# cargo cannot emit names with spaces: built name -> deployed name
$final=[ordered]@{'NEXT-SPHelper.exe'='NEXT SPHelper.exe'}
$src=Join-Path $env:CARGO_TARGET_DIR 'release'
# The chain owner starts the helper from the Container folder.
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
if(!$DeployDev){return}
if(!(Test-Path -LiteralPath $dst -PathType Container)){throw 'DEV Container folder missing; deploy the Container first'}
$files=@(foreach($n in $final.Keys){@{S=(Join-Path $src $n);T=$final[$n]}})
$names=@($files|ForEach-Object{$_.T})
# The helper holds its own file while it runs, and nothing of the Container
# folder may change underneath a running service or chain owner.
$running=@(Get-CimInstance Win32_Process|Where-Object{$_.ExecutablePath -and (([IO.Path]::GetFileName($_.ExecutablePath) -eq 'NEXT SPHelper.exe') -or $_.ExecutablePath.StartsWith($dst+'\',[StringComparison]::OrdinalIgnoreCase))})
if($running.Count){throw 'DEV hotkey helper or container is running; no files replaced'}
$backup=Join-Path $PSScriptRoot ('Staging\SPHelper-Backup-'+[guid]::NewGuid().ToString('N'))
[IO.Directory]::CreateDirectory($backup)>$null
foreach($n in $names){$d=Join-Path $dst $n;if(Test-Path -LiteralPath $d){Copy-Item -LiteralPath $d -Destination $backup}}
try{
 foreach($x in $files){
  $d=Join-Path $dst $x.T
  Copy-Item -LiteralPath $x.S -Destination $d -Force
  if((Get-FileHash -LiteralPath $x.S).Hash -ne (Get-FileHash -LiteralPath $d).Hash){throw "Hash mismatch: $($x.T)"}
  "DEPLOYED $($x.T) $((Get-Item -LiteralPath $d).VersionInfo.FileVersion)"
 }
}catch{
 foreach($n in $names){$old=Join-Path $backup $n;$d=Join-Path $dst $n;if(Test-Path -LiteralPath $old){Copy-Item -LiteralPath $old -Destination $d -Force}else{Remove-Item -LiteralPath $d -ErrorAction SilentlyContinue}}
 throw
}
"BACKUP $backup ; version transaction handled by Build Manager; no process started"
