#requires -Version 5.1
[CmdletBinding()]
param(
 [Parameter(Mandatory=$true)][ValidateSet('Capture','Container','Graphics','SPHelper','Backend','Helper','WBHelper','Account','DulukaCapture','All')][string]$Project,
 [string]$TargetDir,
 [switch]$Plan
)
$ErrorActionPreference='Stop'
. (Join-Path $PSScriptRoot 'Version.ps1')
$b=Split-Path -Parent $PSScriptRoot
$r=Split-Path -Parent $b
$projects=[ordered]@{
 Capture=@{Path='NEXT Capture';Bins=@('NEXT-Capture','NEXT-Capture-CLI')}
 Container=@{Path='NEXT Container';Bins=@('NEXT-Container','NEXT-Container-User')}
 Graphics=@{Path='NEXT Graphics';Bins=@('NEXT-Graphics')}
 SPHelper=@{Path='NEXT SPHelper';Bins=@('NEXT-SPHelper')}
 Backend=@{Path='Overlay On-Screen Control\OSC\NEXT Overlay\Backend\NEXT Backend';Bins=@('NEXT-Backend')}
 Helper=@{Path='Overlay On-Screen Control\OSC\NEXT Overlay\NEXT Helper';Bins=@('NEXT-Helper')}
 WBHelper=@{Path='Overlay On-Screen Control\OSC\NEXT ShadowPlay\NEXT WBHelper';Bins=@('NEXT-WBHelper')}
 Account=@{Path='NEXT Account';Bins=@()}
 DulukaCapture=@{Path='Duluka Capture';Bins=@()}
}
$chosen=if($Project -eq 'All'){@('Capture','Container','Graphics','SPHelper','Backend','Helper','WBHelper')}else{@($Project)}
$sourceRoot=Join-Path $r 'PROJECT\_BUILD'
foreach($id in $chosen){
 $manifest=Join-Path (Join-Path $sourceRoot $projects[$id].Path) 'Cargo.toml'
 if(!(Test-Path -LiteralPath $manifest -PathType Leaf)){throw "Missing project: $id"}
}
if($Plan){$v=Get-SpnVersion $b;foreach($id in $chosen){[pscustomobject]@{Project=$id;Candidate=$v.NextVersion;Manifest=(Join-Path (Join-Path $sourceRoot $projects[$id].Path) 'Cargo.toml')}};return}
if(!$TargetDir){$TargetDir=Join-Path $b 'Build-Validation\RustTarget'}
$TargetDir=[IO.Path]::GetFullPath($TargetDir)
$oldTarget=$env:CARGO_TARGET_DIR;$oldCargo=$env:CARGO_HOME;$oldRustup=$env:RUSTUP_HOME;$oldRc=$env:SPN_RC;$oldPath=$env:Path
try{
 $env:CARGO_TARGET_DIR=$TargetDir
 $env:CARGO_HOME='D:\Development\Rust\cargo';$env:RUSTUP_HOME='D:\Development\Rust\rustup'
 $env:Path="$env:CARGO_HOME\bin;$env:Path"
 $env:SPN_RC='C:\Program Files (x86)\Windows Kits\10\bin\10.0.26100.0\x64\rc.exe'
 if(!(Test-Path -LiteralPath $env:SPN_RC -PathType Leaf)){throw 'Windows SDK resource compiler missing'}
 Invoke-SpnVersionedBuild $b {
  $version=(Get-SpnBuildVersion $b).Version
  foreach($id in $chosen){
   $item=$projects[$id];$manifest=Join-Path (Join-Path $sourceRoot $item.Path) 'Cargo.toml'
   $args=@('build','--release','--locked','--offline','--manifest-path',$manifest)
   foreach($bin in $item.Bins){$args+=@('--bin',$bin)}
   & cargo @args
   if($LASTEXITCODE -ne 0){throw "Rust build failed: $id"}
   foreach($bin in $item.Bins){
    $exe=Join-Path (Join-Path $TargetDir 'release') "$bin.exe"
    if(!(Test-Path -LiteralPath $exe -PathType Leaf)){throw "Missing artifact: $bin"}
    if($bin -ne 'NEXT-Capture-CLI' -and (Get-Item -LiteralPath $exe).VersionInfo.FileVersion -ne $version){throw "Version mismatch: $bin"}
    "VERIFIED $bin $version"
   }
  }
 }
}finally{$env:CARGO_TARGET_DIR=$oldTarget;$env:CARGO_HOME=$oldCargo;$env:RUSTUP_HOME=$oldRustup;$env:SPN_RC=$oldRc;$env:Path=$oldPath}