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
$p=Join-Path $r 'PROJECT\_BUILD\NEXT Graphics'
$env:SPN_BUILD_VERSION=$v.Version
$env:CARGO_HOME='D:\Development\Rust\cargo'
$env:RUSTUP_HOME='D:\Development\Rust\rustup'
$env:Path="$env:CARGO_HOME\bin;$env:Path"
$env:CARGO_TARGET_DIR='D:\Development\Rust\build\nextgraphics-p0'
$env:SPN_RC='C:\Program Files (x86)\Windows Kits\10\bin\10.0.26100.0\x64\rc.exe'
Push-Location -LiteralPath $p
try{
 & cargo test --release --locked --offline --bin NEXT-Graphics
 if($LASTEXITCODE -ne 0){throw 'NEXT Graphics tests failed'}
 & cargo build --release --locked --offline --bin NEXT-Graphics
 if($LASTEXITCODE -ne 0){throw 'NEXT Graphics build failed'}
}finally{Pop-Location}
$src=Join-Path $env:CARGO_TARGET_DIR 'release\NEXT-Graphics.exe'
$file=Get-Item -LiteralPath $src
$info=$file.VersionInfo
if($info.FileVersion -ne $v.Version -or $info.ProductVersion -ne $v.Version -or
 $info.CompanyName -ne 'Duluka Studios' -or $info.ProductName -ne 'ShadowPlay NEXT' -or
 $info.OriginalFilename -ne 'NEXT Graphics.exe'){throw 'Invalid NEXT Graphics resource metadata'}
Add-Type -AssemblyName System.Drawing
$icon=[Drawing.Icon]::ExtractAssociatedIcon($file.FullName)
if(!$icon){throw 'NEXT Graphics icon unavailable'}
$icon.Dispose()
"VERIFIED NEXT Graphics.exe $($info.FileVersion) $($file.Length) bytes"
if(!$DeployDev){return}
$dst=Join-Path $dev 'NEXT Graphics'
$target=Join-Path $dst 'NEXT Graphics.exe'
$processes=@(Get-CimInstance Win32_Process)
$running=@($processes|Where-Object{$_.ExecutablePath -and [IO.Path]::GetFullPath($_.ExecutablePath) -ieq [IO.Path]::GetFullPath($target)})
if($running.Count){throw 'NEXT Graphics is running; no files replaced'}
[IO.Directory]::CreateDirectory($dst)>$null
$backup=Join-Path $PSScriptRoot ('Staging\Graphics-Backup-'+[guid]::NewGuid().ToString('N'))
[IO.Directory]::CreateDirectory($backup)>$null
if(Test-Path -LiteralPath $target){Copy-Item -LiteralPath $target -Destination (Join-Path $backup 'NEXT Graphics.exe')}
try{
 Copy-Item -LiteralPath $src -Destination $target -Force
 if((Get-FileHash -LiteralPath $src).Hash -ne (Get-FileHash -LiteralPath $target).Hash){throw 'NEXT Graphics hash mismatch'}
 "DEPLOYED NEXT Graphics.exe $((Get-Item -LiteralPath $target).VersionInfo.FileVersion)"
}catch{
 $old=Join-Path $backup 'NEXT Graphics.exe'
 if(Test-Path -LiteralPath $old){Copy-Item -LiteralPath $old -Destination $target -Force}
 elseif(Test-Path -LiteralPath $target){Remove-Item -LiteralPath $target}
 throw
}
"BACKUP $backup ; version transaction handled by Build Manager; no process started"
