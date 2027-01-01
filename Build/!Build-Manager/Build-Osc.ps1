#requires -Version 5.1
param([ValidateSet('Fast','Economy')][string]$Mode='Economy',[switch]$DeployDev,[ValidateSet('Osc128')][string]$OscHost='Osc128',[switch]$HostOnly,[string]$VerifiedHostBinary,[string]$VerifiedHostSha256,[switch]$CurrentVersion)
$ErrorActionPreference='Stop'
. (Join-Path $PSScriptRoot 'Version.ps1')
if($null -eq $SpnBuildTransaction -and !$VerifiedHostBinary){
    $spnScript=$PSCommandPath; $spnArgs=@{}; foreach($key in $PSBoundParameters.Keys){$spnArgs[$key]=$PSBoundParameters[$key]}
    Invoke-SpnVersionedBuild -BuildRoot (Split-Path -Parent $PSScriptRoot) -Build { & $spnScript @spnArgs }
    return
}
. (Join-Path $PSScriptRoot 'CompilerPolicy.ps1')
$tc=& (Join-Path $PSScriptRoot 'Toolchain.ps1')
$b=Split-Path -Parent $PSScriptRoot
. (Join-Path $PSScriptRoot 'DevOutput.ps1')
$dev=Get-SpnDevOutputRoot -BuildRoot $b
$root=Split-Path -Parent $b
$v=Get-SpnBuildVersion $b
$version=$v.Version
$number=($version -split '\.')[2]
$stamp=Get-Date -Format 'yyyyMMdd-HHmmss'
$dest=if($DeployDev){Join-Path $PSScriptRoot ('Staging\OSC-'+$stamp)}else{Join-Path (Join-Path $b 'Build-Validation') ('Manager-OSC-'+$stamp)}
if(Test-Path -LiteralPath $dest){throw 'Output already exists'}
[IO.Directory]::CreateDirectory($dest)|Out-Null
. (Join-Path $PSScriptRoot 'OscProfile.ps1') -OscHost $OscHost
$source=Join-Path $root ('PROJECT\_BUILD\Overlay On-Screen Control\NEXT '+$OscHost.ToUpperInvariant())
if($VerifiedHostBinary){
 if(!$DeployDev -or !$HostOnly -or $OscHost -ne 'Osc128'){throw 'Verified artifact requires OSC128 HostOnly DEV'}
 $exe=(Resolve-Path -LiteralPath $VerifiedHostBinary).ProviderPath
 $validation=(Resolve-Path -LiteralPath (Join-Path $b 'Build-Validation')).ProviderPath
 if(!$exe.StartsWith($validation+'\Manager-OSC-',[StringComparison]::OrdinalIgnoreCase) -or (Split-Path -Leaf $exe) -ne $exeName){throw 'Verified binary must be under the Build Manager validation output'}
 if($VerifiedHostSha256 -notmatch '^[0-9A-Fa-f]{64}$' -or (Get-FileHash -LiteralPath $exe).Hash -ne $VerifiedHostSha256){throw 'Verified artifact hash mismatch'}
 $current=Join-Path (Join-Path $dev $appPath) $exeName
 $version=(Get-Item -LiteralPath $current).VersionInfo.FileVersion
}else{
if(!(Test-Path -LiteralPath $wrap -PathType Leaf)){throw "Missing wrapper: $wrap"}
$out=Join-Path $dest 'bin'; $int=Join-Path $dest 'obj'
[IO.Directory]::CreateDirectory($out)|Out-Null; [IO.Directory]::CreateDirectory($int)|Out-Null
$a=@((Join-Path $source ($app+'.vcxproj')),'/t:Build','/p:Configuration=Release','/p:Platform=x64','/p:ShadowPlayBuildProfile=CBT1',('/p:SpnBuildVersion='+$version),('/p:SpnBuildNumber='+$number),('/p:CEF_ROOT='+$cef),('/p:'+$wrapperProperty+'='+$wrap),('/p:OutDir='+$out+'/'),('/p:IntDir='+$int+'/'),'/m:1','/v:minimal','/nologo')
Invoke-SpnMSBuild -MSBuild $tc.MSBuild -Arguments $a -Mode $Mode
$exe=Join-Path $out $exeName
}
if(!(Test-Path -LiteralPath $exe) -or (Get-Item -LiteralPath $exe).VersionInfo.FileVersion -ne $version){throw "Artifact invalid: $exe"}
"VERIFIED: $exe version $version"
# Mirror the selected DEV layout for the isolated smoke check.
$run=Join-Path $dest 'run'
$appDir=Join-Path $run $appPath
$runtime=Join-Path $run $runtimePath
[IO.Directory]::CreateDirectory($appDir)|Out-Null; [IO.Directory]::CreateDirectory($runtime)|Out-Null
Copy-Item -LiteralPath $exe -Destination (Join-Path $appDir $exeName)
$runtimeFiles=$payload|ForEach-Object{@{S=(Join-Path $cef ('Release\'+$_));T=(Join-Path $runtime $_)}}
$res=Join-Path $cef 'Resources'
foreach($f in Get-ChildItem -LiteralPath $res -File -Recurse){$rel=$f.FullName.Substring($res.Length).TrimStart('\');$runtimeFiles+=@{S=$f.FullName;T=(Join-Path $runtime $rel)}}
foreach($f in $runtimeFiles){[IO.Directory]::CreateDirectory((Split-Path -Parent $f.T))|Out-Null;Copy-Item -LiteralPath $f.S -Destination $f.T}
# The argument goes through verbatim: the host compares its command line exactly, and
# ShellExecute (Start-Process) appends a space, which starts the real overlay instead.
$psi=New-Object Diagnostics.ProcessStartInfo
$psi.FileName=Join-Path $appDir $exeName
$psi.Arguments='--check-cef-runtime'
$psi.UseShellExecute=$false
$psi.CreateNoWindow=$true
$p=[Diagnostics.Process]::Start($psi)
if(!$p.WaitForExit(20000)){& taskkill.exe /PID $p.Id /T /F|Out-Null;throw 'Runtime check did not exit'}
if($p.ExitCode -ne 0){throw "Runtime check failed with exit code $($p.ExitCode)"}
"PASSED: --check-cef-runtime returns 0"
if(!$DeployDev){'Test passed; no DEV deployment';return}
# physical DEV root resolved above
if(!(Test-Path -LiteralPath $dev -PathType Container)){throw 'DEV folder missing'}
$items=@(@{S=$exe;T=(Join-Path $dev (Join-Path $appPath $exeName))})
if($HostOnly){
 if($OscHost -ne 'Osc128'){throw 'Host-only deployment currently supports Osc128 only'}
 $target=$items[0].T
 $busy=@(Get-CimInstance Win32_Process -Filter "Name='NEXT OSC128.exe'"|Where-Object{!$_.ExecutablePath -or $_.ExecutablePath -eq $target})
 if($busy.Count){throw 'NEXT OSC128 is running; disable Overlay and stop its owned user chain before replacing the executable'}
}else{
# Nothing from DEV may run, and the overlay chain must be down: its Web Helper and
# host hold the files replaced here. A session 0 process hides its path, so a chain
# name without a path counts as running.
$chain=@('NEXT OSC128','NEXT Helper','NEXT Backend','NEXT-Helper','NEXT-Backend','NEXT SPHelper')
$busy=@(Get-CimInstance Win32_Process|Where-Object{($_.ExecutablePath -and $_.ExecutablePath.StartsWith($dev+'\',[StringComparison]::OrdinalIgnoreCase)) -or (!$_.ExecutablePath -and $chain -contains [IO.Path]::GetFileNameWithoutExtension($_.Name))})
if($busy.Count){throw ('DEV or overlay chain process running: '+(($busy|ForEach-Object{$_.Name+' pid '+$_.ProcessId}) -join ', '))}

# Stage only the active NEXT Overlay Rust Backend, Helper and UI assets.
$webRoot=Join-Path $root 'PROJECT\_BUILD\Overlay On-Screen Control\OSC'
$webOut=Join-Path $dev 'Overlay On-Screen Control\OSC'
function Test-WebFile($f){return ($f.Name -notin 'shadowplay-settings.json','AGENTS.md','nvnodejslauncher.exe') -and ($f.Name -notlike '*.bak*') -and ($f.Name -notlike '*.tmp') -and ($f.Name -notlike '*.log') -and ($f.Name -notlike 'NVIDIA Web Helper.*')}

$nextOverlay=Join-Path $webRoot 'NEXT Overlay'
$nextOverlayOut=Join-Path $webOut 'NEXT Overlay'
$helperManifest=Join-Path $nextOverlay 'NEXT Helper\Cargo.toml'
$backendManifest=Join-Path $nextOverlay 'Backend\NEXT Backend\Cargo.toml'
if(!(Test-Path -LiteralPath $helperManifest -PathType Leaf) -or !(Test-Path -LiteralPath $backendManifest -PathType Leaf)){throw 'NEXT Overlay Rust manifests are missing'}
$cargo=Get-Command cargo -ErrorAction Stop
$env:SPN_BUILD_VERSION=$version
$env:SPN_RC='C:\Program Files (x86)\Windows Kits\10\bin\10.0.26100.0\x64\rc.exe'
& $cargo.Source build --manifest-path $backendManifest --release
if($LASTEXITCODE -ne 0){throw "NEXT Overlay Backend build failed with exit code $LASTEXITCODE"}
& $cargo.Source build --manifest-path $helperManifest --release
if($LASTEXITCODE -ne 0){throw "NEXT Overlay Helper build failed with exit code $LASTEXITCODE"}
$items+=@(
 @{S=(Join-Path $nextOverlay 'Backend\NEXT Backend\target\release\NEXT-Backend.exe');T=(Join-Path $nextOverlayOut 'Backend\NEXT Backend\NEXT Backend.exe')},
 @{S=(Join-Path $nextOverlay 'NEXT Helper\target\release\NEXT-Helper.exe');T=(Join-Path $nextOverlayOut 'NEXT Helper\NEXT Helper.exe')}
)
# # Use only the installed signed NVIDIA OSC Gallery plugin for thumbnails.
# The isolated provider helper is built here; NVIDIA binaries are not redistributed.
$galleryProviderSource=Join-Path $nextOverlay 'Backend\NEXT Backend\GalleryProvider\Program.cs'
$galleryProviderArtifact=Join-Path $nextOverlay 'Backend\NEXT Backend\target\release\NEXT Gallery Provider.exe'
$csc=Join-Path $env:WINDIR 'Microsoft.NET\Framework64\v4.0.30319\csc.exe'
& $csc /nologo /target:exe /platform:x64 /r:System.Web.Extensions.dll "/out:$galleryProviderArtifact" $galleryProviderSource
if($LASTEXITCODE -ne 0){throw "Gallery native provider build failed: $LASTEXITCODE"}
$items+=@{S=$galleryProviderArtifact;T=(Join-Path $nextOverlayOut 'Backend\NEXT Backend\GalleryProvider\NEXT Gallery Provider.exe')}

# CEF128 lacks proprietary media codecs. Carry the existing vendor-independent
# FFmpeg runtime for the native Gallery's on-demand WebM playback fallback.
$galleryTools=Join-Path $root 'PROJECT\Close Project\FFmpeg'
foreach($name in @('ffmpeg.exe','ffprobe.exe','avcodec-62.dll','avdevice-62.dll','avfilter-11.dll','avformat-62.dll','avutil-60.dll','swresample-6.dll','swscale-9.dll','README.md')){
 $items+=@{S=(Join-Path $galleryTools $name);T=(Join-Path $nextOverlayOut ('Backend\NEXT Backend\GalleryMedia\'+$name))}
}

foreach($entry in @(
 @{S='Frontend\osc';T='Frontend\osc'},
 @{S='Backend\src\Base';T='Backend\src\Base'}
)){
 foreach($f in Get-ChildItem -LiteralPath (Join-Path $nextOverlay $entry.S) -Recurse -File -Force){if(Test-WebFile $f){$items+=@{S=$f.FullName;T=(Join-Path $nextOverlayOut (Join-Path $entry.T $f.FullName.Substring((Join-Path $nextOverlay $entry.S).Length+1)))}}}
}
}
foreach($i in $items){if(!(Test-Path -LiteralPath $i.S -PathType Leaf)){throw "Missing: $($i.S)"}}
# A differing runtime file is replaced only with a verified backup; any failure restores it.
$replaced=@($items|Where-Object{(Test-Path -LiteralPath $_.T) -and (Get-FileHash -LiteralPath $_.S).Hash -ne (Get-FileHash -LiteralPath $_.T).Hash})
$backup=$null
if($replaced.Count){
 $backup=Join-Path $PSScriptRoot ('Staging\OSC-Replace-'+$stamp)
 if(Test-Path -LiteralPath $backup){throw 'Backup folder already exists'}
 [IO.Directory]::CreateDirectory($backup)|Out-Null
 foreach($i in $replaced){$old=Join-Path $backup $i.T.Substring($dev.Length+1);[IO.Directory]::CreateDirectory((Split-Path -Parent $old))|Out-Null;Copy-Item -LiteralPath $i.T -Destination $old -ErrorAction Stop}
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
 foreach($i in $replaced){$old=Join-Path $backup $i.T.Substring($dev.Length+1);if(Test-Path -LiteralPath $old){Copy-Item -LiteralPath $old -Destination $i.T -Force -ErrorAction SilentlyContinue}}
 throw
}
# No configuration is staged into DEV: OSC.json is user data. The host writes
# its built-in default (default-OSC.json, compiled into NEXT OSC.exe) into the
# user's roaming data folder on first run.
"DEPLOYED: $($added.Count) new, $($replaced.Count) replaced of $($items.Count) checked; version $version; backup $backup; version transaction handled by Build Manager; no process started"
