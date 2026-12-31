param(
 [Parameter(Mandatory)][string]$LauncherArchive,
 [Parameter(Mandatory)][string]$BuildArchive,
 [Parameter(Mandatory)][string]$FullArchive,
 [Parameter(Mandatory)][string]$OutputDirectory,
 [ValidateSet('CBTTEST','CBT1')][string]$Channel='CBTTEST',
 [ValidatePattern('^\d+\.\d+\.\d+\.\d+$')][string]$LauncherVersion='4.10.1001.1',
 [ValidatePattern('^\d+\.\d+\.\d+\.\d+$')][string]$BuildVersion='4.10.1001.1',
 [ValidatePattern('^\d+\.\d+\.\d+\.\d+$')][string]$SetupVersion='4.10.1001.1'
)
$ErrorActionPreference='Stop'
$files=@($LauncherArchive,$BuildArchive,$FullArchive)|ForEach-Object {Get-Item -LiteralPath $_ -ErrorAction Stop}
foreach($f in $files){if($f.PSIsContainer -or $f.Extension -ne '.7z' -or $f.Attributes -band [IO.FileAttributes]::ReparsePoint){throw "Expected exact regular .7z: $($f.FullName)"}}
$base=$files[0];$build=$files[1];$full=$files[2]
$hashbase=(Get-FileHash -LiteralPath $base.FullName).Hash;$hashbuild=(Get-FileHash -LiteralPath $build.FullName).Hash;$hashfull=(Get-FileHash -LiteralPath $full.FullName).Hash
$out=[IO.Path]::GetFullPath($OutputDirectory);New-Item -ItemType Directory -Path $out -Force|Out-Null
$setupDir=Join-Path $out ('SetupBuild-'+[guid]::NewGuid().ToString('N'));New-Item -ItemType Directory -Path $setupDir|Out-Null
$keys=@('NEXT_SETUP_MODE','NEXT_SETUP_CHANNEL','NEXT_SETUP_VERSION','NEXT_SETUP_PIN_FILE_ID','NEXT_SETUP_PIN_SHA256','NEXT_SETUP_PIN_SIZE','NEXT_SETUP_BASE_VERSION','NEXT_SETUP_BASE_PIN_FILE_ID','NEXT_SETUP_BASE_PIN_SHA256','NEXT_SETUP_BASE_PIN_SIZE','NEXT_SETUP_FULL_SHA256','NEXT_SETUP_FULL_SIZE','NEXT_SETUP_FULL_FILENAME','NEXT_SETUP_FILE_VERSION','NEXT_SETUP_BASE_PAYLOAD','NEXT_SETUP_BUILD_PAYLOAD')
$old=@{};foreach($k in $keys){$old[$k]=[Environment]::GetEnvironmentVariable($k,'Process')}
try{
 foreach($k in $keys){[Environment]::SetEnvironmentVariable($k,$null,'Process')}
 $env:NEXT_SETUP_FILE_VERSION=$SetupVersion
 $env:NEXT_SETUP_MODE='launcher';$env:NEXT_SETUP_CHANNEL='GLOBAL';$env:NEXT_SETUP_VERSION=$LauncherVersion
 $env:NEXT_SETUP_PIN_FILE_ID='v2-feed';$env:NEXT_SETUP_PIN_SHA256=$hashbase;$env:NEXT_SETUP_PIN_SIZE=[string]$base.Length
 & (Join-Path $PSScriptRoot 'Build-SingleFile.ps1') -OutputDirectory $setupDir
 $env:NEXT_SETUP_MODE='package';$env:NEXT_SETUP_CHANNEL=$Channel;$env:NEXT_SETUP_VERSION=$BuildVersion
 $env:NEXT_SETUP_PIN_FILE_ID='v2-feed';$env:NEXT_SETUP_PIN_SHA256=$hashbuild;$env:NEXT_SETUP_PIN_SIZE=[string]$build.Length
 $env:NEXT_SETUP_BASE_VERSION=$LauncherVersion;$env:NEXT_SETUP_BASE_PIN_FILE_ID='v2-feed';$env:NEXT_SETUP_BASE_PIN_SHA256=$hashbase;$env:NEXT_SETUP_BASE_PIN_SIZE=[string]$base.Length
 $env:NEXT_SETUP_FULL_SHA256=$hashfull;$env:NEXT_SETUP_FULL_SIZE=[string]$full.Length;$env:NEXT_SETUP_FULL_FILENAME=$full.Name
 & (Join-Path $PSScriptRoot 'Build-SingleFile.ps1') -OutputDirectory $setupDir
 foreach($name in @('NEXT Launcher Setup.exe','NEXT Package Setup.exe')){
  $from=Join-Path $setupDir $name;$to=Join-Path $out $name
  if(Test-Path -LiteralPath $to){throw "Refusing overwrite $to"}
  Copy-Item -LiteralPath $from -Destination $to
  $exe=Start-Process -FilePath $to -ArgumentList '--verify-release-profile' -Wait -PassThru -WindowStyle Hidden
  if($exe.ExitCode -ne 0){throw "Setup profile self-check failed: $name"}
  [pscustomobject]@{Name=$name;Length=(Get-Item -LiteralPath $to).Length;Version=(Get-Item -LiteralPath $to).VersionInfo.FileVersion;SHA256=(Get-FileHash -LiteralPath $to).Hash}
 }
 if([IO.Path]::GetFullPath($full.DirectoryName).TrimEnd('\') -ieq $out.TrimEnd('\')){
  $exe=Start-Process -FilePath (Join-Path $out 'NEXT Package Setup.exe') -ArgumentList '--verify-full-package' -Wait -PassThru -WindowStyle Hidden
  if($exe.ExitCode -ne 0){throw 'Setup Package Full Offline verification failed'}
  Write-Output 'Actual outer Setup EXE verified both inner archive pins in Full Offline Package.'
 }
}finally{foreach($k in $keys){[Environment]::SetEnvironmentVariable($k,$old[$k],'Process')}}
