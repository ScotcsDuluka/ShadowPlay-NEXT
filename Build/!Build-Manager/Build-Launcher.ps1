#requires -Version 5.1
param([ValidateSet('Fast','Economy')][string]$Mode='Economy',[switch]$DeployDev,[switch]$CurrentVersion)
$ErrorActionPreference='Stop'
. (Join-Path $PSScriptRoot 'Version.ps1')
. (Join-Path $PSScriptRoot 'CompilerPolicy.ps1')
$tc=& (Join-Path $PSScriptRoot 'Toolchain.ps1')
$b=Split-Path -Parent $PSScriptRoot
. (Join-Path $PSScriptRoot 'DevOutput.ps1')
$dev=Get-SpnDevOutputRoot -BuildRoot $b
$root=Split-Path -Parent $b
$v=Get-SpnVersion $b
$version=if($DeployDev -or $CurrentVersion){$v.Version}else{$v.NextVersion}
$number=($version -split '\.')[2]
$dest=if($DeployDev){Join-Path $PSScriptRoot ('Staging\Launcher-'+(Get-Date -Format 'yyyyMMdd-HHmmss'))}else{Join-Path (Join-Path $b 'Build-Validation') ('Manager-Launcher-'+(Get-Date -Format 'yyyyMMdd-HHmmss'))}
if(Test-Path -LiteralPath $dest){throw 'Output already exists'}
[IO.Directory]::CreateDirectory($dest)|Out-Null
# CEF SDK root; SPN_CEF_SDK overrides it when the SDK is kept elsewhere.
$sdk=if($env:SPN_CEF_SDK){$env:SPN_CEF_SDK}else{'D:\SDK\CEF\cef-sdk'}
$cef=Join-Path $sdk '128'
$wrap=Join-Path $sdk '128-wrapper-build\libcef_dll_wrapper\Release\libcef_dll_wrapper.lib'
$source=Join-Path $root 'PROJECT\_LAUNCHER\Launcher.Cef'
foreach($job in @(@('Launcher.vcxproj','Launcher.dll','launcher'),@('Launcher Bootstrap.vcxproj','Launcher.exe','bootstrap'))){
  $out=Join-Path $dest ('bin\'+$job[2]); $int=Join-Path $dest ('obj\'+$job[2])
  [IO.Directory]::CreateDirectory($out)|Out-Null; [IO.Directory]::CreateDirectory($int)|Out-Null
  $a=@((Join-Path $source $job[0]),'/t:Build','/p:Configuration=Release','/p:Platform=x64','/p:ShadowPlayBuildProfile=CBT1',('/p:SpnBuildVersion='+$version),('/p:SpnBuildNumber='+$number),('/p:CEF_ROOT='+$cef),('/p:Cbt1CefWrapperLib='+$wrap),('/p:OutDir='+$out+'/'),('/p:IntDir='+$int+'/'),'/m:1','/v:minimal','/nologo')
  Invoke-SpnMSBuild -MSBuild $tc.MSBuild -Arguments $a -Mode $Mode
  $artifact=Join-Path $out $job[1]
  if(!(Test-Path -LiteralPath $artifact) -or (Get-Item -LiteralPath $artifact).VersionInfo.FileVersion -ne $version){throw "Artifact invalid: $artifact"}
  "VERIFIED: $artifact version $version"
}
# The current native WWW UI must not be overwritten by the archived legacy ui folder.
$ui=Join-Path $dest 'desktop-ui'
$node=Get-Command node -ErrorAction Stop
& $node.Source (Join-Path $source 'package-desktop-native-review.cjs') $ui $version
if($LASTEXITCODE -ne 0){throw 'Native WWW Launcher packaging failed'}
$media=Join-Path $source 'ui\media'
if(Test-Path -LiteralPath $media -PathType Container){Copy-Item -LiteralPath $media -Destination (Join-Path $ui 'media') -Recurse -ErrorAction Stop}
if(!$DeployDev){'Test passed; no DEV deployment';return}
# physical DEV root resolved above
if(!(Test-Path -LiteralPath (Join-Path $dev 'Runtime\CEF128\libcef.dll'))){throw 'Launcher requires Runtime\CEF128'}
if(!(Test-Path -LiteralPath $dev -PathType Container)){throw 'DEV folder missing'}
if(@(Get-CimInstance Win32_Process|Where-Object{$_.ExecutablePath -and $_.ExecutablePath.StartsWith($dev+'\',[StringComparison]::OrdinalIgnoreCase)}).Count){throw 'DEV process running'}
$items=@(
@{S=(Join-Path $dest 'bin\launcher\Launcher.dll');T=(Join-Path $dev 'NEXT Launcher\Launcher.dll')},
@{S=(Join-Path $dest 'bin\bootstrap\Launcher.exe');T=(Join-Path $dev 'Launcher.exe')}
)
foreach($n in @('install-appearance-module.ps1','uninstall-appearance-module.ps1','new-appearance-package.ps1','import-background.ps1')){$items+=@{S=(Join-Path $source ('Modules\'+$n));T=(Join-Path $dev ('NEXT Launcher\Modules\'+$n))}}
foreach($f in Get-ChildItem -LiteralPath $ui -Recurse -File){$r=$f.FullName.Substring($ui.Length).TrimStart('\');$items+=@{S=$f.FullName;T=(Join-Path $dev ('NEXT Launcher\Resources\launcher\'+$r))}}

foreach($i in $items){if(!(Test-Path -LiteralPath $i.S -PathType Leaf)){throw "Missing: $($i.S)"}}
# A differing runtime file is replaced only with a verified backup; any failure restores it.
$replaced=@($items|Where-Object{(Test-Path -LiteralPath $_.T) -and (Get-FileHash -LiteralPath $_.S).Hash -ne (Get-FileHash -LiteralPath $_.T).Hash})
if($replaced.Count){
 $backup=Join-Path $PSScriptRoot ('Staging\Launcher-Replace-'+(Get-Date -Format 'yyyyMMdd-HHmmss'))
 if(Test-Path -LiteralPath $backup){throw 'Backup folder already exists'}
 [IO.Directory]::CreateDirectory($backup)|Out-Null
 foreach($i in $replaced){$b=Join-Path $backup $i.T.Substring($dev.Length+1);[IO.Directory]::CreateDirectory((Split-Path -Parent $b))|Out-Null;Copy-Item -LiteralPath $i.T -Destination $b -ErrorAction Stop}
}
$added=@()
try{
 foreach($i in $items){
  [IO.Directory]::CreateDirectory((Split-Path -Parent $i.T))|Out-Null
  if((Test-Path -LiteralPath $i.T) -and (Get-FileHash -LiteralPath $i.S).Hash -eq (Get-FileHash -LiteralPath $i.T).Hash){continue}
  if(!(Test-Path -LiteralPath $i.T)){$added+=$i}
  Copy-Item -LiteralPath $i.S -Destination $i.T -Force -ErrorAction Stop
  if((Get-FileHash -LiteralPath $i.S).Hash -ne (Get-FileHash -LiteralPath $i.T).Hash){throw "Hash mismatch: $($i.T)"}
 }
}catch{
 foreach($i in $added){Remove-Item -LiteralPath $i.T -ErrorAction SilentlyContinue}
 foreach($i in $replaced){$b=Join-Path $backup $i.T.Substring($dev.Length+1);if(Test-Path -LiteralPath $b){Copy-Item -LiteralPath $b -Destination $i.T -Force -ErrorAction SilentlyContinue}}
 throw
}
"DEPLOYED: $($items.Count) files to $dev; version $version; replaced $($replaced.Count); marker unchanged. Shared CEF128 runtime unchanged."

