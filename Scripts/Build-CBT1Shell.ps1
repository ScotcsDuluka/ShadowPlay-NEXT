
#requires -Version 5.1
[CmdletBinding()]
param([Parameter(Mandatory)][string]$Dest,[string]$SourceRoot=(Split-Path -Parent $PSScriptRoot))
$ErrorActionPreference='Stop'
$src=[IO.Path]::GetFullPath($SourceRoot).TrimEnd('\')
$safe='A:\ShadowPlay-NEXT\Production\Build\Build-Validation'
$dst=[IO.Path]::GetFullPath($Dest).TrimEnd('\')
if(-not $dst.StartsWith($safe+'\',[StringComparison]::OrdinalIgnoreCase)){throw "Output must be below $safe"}
if(Test-Path -LiteralPath $dst){throw 'Output already exists; select a new folder'}
foreach($x in 'A:\','A:\ShadowPlay-NEXT',$safe,(Split-Path -Parent $dst)){
 if((Test-Path -LiteralPath $x) -and ((Get-Item -LiteralPath $x -Force).Attributes -band [IO.FileAttributes]::ReparsePoint)){throw "Reparse point refused: $x"}
}
if((Split-Path -Parent $dst) -ne $safe){throw 'Use a direct child of Build-Validation'}
if((Get-PSDrive -Name D).Free -lt 10GB){throw 'At least 10 GiB free on D: required'}
$cef=$env:CEF_ROOT;if(-not $cef){$cef='D:\SDK\CEF\cef-sdk\cef73'}
$wrap=Join-Path (Split-Path -Parent $cef) 'cef73-wrapper-build\libcef_dll_wrapper\Release\libcef_dll_wrapper.lib'
foreach($f in @((Join-Path $cef 'Release\libcef.lib'),$wrap)){if(-not (Test-Path -LiteralPath $f)){throw "Local CEF input missing: $f"}}
$vs=Join-Path ([Environment]::GetEnvironmentVariable('ProgramFiles(x86)')) 'Microsoft Visual Studio\Installer\vswhere.exe'
$vsroot=& $vs -latest -products '*' -requires Microsoft.VisualStudio.Component.VC.Tools.x86.x64 -property installationPath | Select-Object -First 1
if(-not $vsroot){throw 'Visual Studio C++ workload missing'}
$ms=Join-Path $vsroot 'MSBuild\Current\Bin\MSBuild.exe'
$copy=Join-Path $dst 'SourceSnapshot'; $log=Join-Path $dst 'Logs'; $drop=Join-Path $dst 'Artifacts'
$tmp=Join-Path $dst 'Temp'; $cache=Join-Path $dst 'NuGet';$offline=Join-Path $dst 'OfflineFeed'
foreach($dir in $copy,$log,$drop,$tmp,$cache,$offline){[IO.Directory]::CreateDirectory($dir)>$null}
$env:TEMP=$tmp;$env:TMP=$tmp;$env:DOTNET_CLI_HOME=Join-Path $dst 'DotnetHome'
$env:NUGET_PACKAGES=$cache;$env:DOTNET_CLI_TELEMETRY_OPTOUT='1';$env:DOTNET_SKIP_FIRST_TIME_EXPERIENCE='1';$env:NUGET_XMLDOC_MODE='skip'
$groups=@('PROJECT\_LAUNCHER\Launcher.Cef','PROJECT\_BUILD\Overlay On-Screen Control\NEXT OSC','PROJECT\_BUILD\Overlay On-Screen Control\NEXT ShadowPlay\NVIDIA Web Helper','PROJECT\OLD Project\NVIDIA Container','PROJECT\OLD Project\NVIDIA Graphics\NvGraphics.App','PROJECT\OLD Project\NVIDIA Graphics\NvGraphics.Contracts','Common')
foreach($rel in $groups){
 $a=Join-Path $src $rel;$b=Join-Path $copy $rel
 if(-not (Test-Path -LiteralPath $a -PathType Container)){throw "Missing source: $rel"}
 & robocopy.exe $a $b /E /XJ /R:0 /W:0 /NFL /NDL /NJH /NJS /NP /XD bin obj Logs archive node_modules .git PreviousVersions PendingUpdates /XF '*.user' '*.pfx' '*.key' '*.env' '*.bak' '*.log' 'game-filter-settings.json' 'shadowplay-settings.json' 'pairing-secret*' | Out-Null
 if($LASTEXITCODE -ge 8){throw "Snapshot copy failed: $rel"}
}
# Config comes from the build-path map, never a literal Build\...\Build-DEV path.
. (Join-Path $PSScriptRoot 'CBT1.BuildPaths.ps1')
$paths=Get-Cbt1BuildPaths $src
$shared=@(
 (Join-Path $src 'PROJECT\_BUILD\NEXT Adapter\OSC Adapter\Duluka Hook\include\osc_frame_bridge.h'),
 (Join-Path $src 'Directory.Build.props'),
 (Join-Path $src 'Directory.Build.targets'),
 $paths.manifest,$paths.msbuildStampProps,$paths.nativeCppTargets)
foreach($abs in $shared){
 $rel=$abs.Substring($src.Length+1);$b=Join-Path $copy $rel;[IO.Directory]::CreateDirectory((Split-Path -Parent $b))>$null
 Copy-Item -LiteralPath $abs -Destination $b
}
$pack=@('system.management','microsoft.windows.cswin32','microsoft.windows.sdk.win32docs','microsoft.windows.sdk.win32metadata','microsoft.windows.wdk.win32metadata','microsoft.windows.sdk.net.ref','microsoft.netcore.app.host.win-x64','microsoft.netcore.app.host.win-x86','microsoft.netcore.app.ref','microsoft.windowsdesktop.app.ref')
foreach($id in $pack){
 $folder=Join-Path "$HOME\.nuget\packages" $id
 if(Test-Path -LiteralPath $folder){Get-ChildItem -LiteralPath $folder -Recurse -File -Filter '*.nupkg'|ForEach-Object{Copy-Item -LiteralPath $_.FullName -Destination $offline}}
}
$cfg=Join-Path $dst 'NuGet.Config'
[IO.File]::WriteAllText($cfg,('<configuration><packageSources><clear/><add key="Offline" value="'+[Security.SecurityElement]::Escape($offline)+'"/></packageSources></configuration>'))
$projects=@(
 @('launcher','PROJECT\_LAUNCHER\Launcher.Cef\Launcher.vcxproj','x64','native','Launcher.dll'),
 @('bootstrap','PROJECT\_LAUNCHER\Launcher.Cef\Launcher Bootstrap.vcxproj','x64','native','Launcher.exe'),
 @('osc','PROJECT\_BUILD\Overlay On-Screen Control\NEXT OSC\NEXT OSC.vcxproj','x64','native','NEXT OSC.exe'),
 @('container','PROJECT\OLD Project\NVIDIA Container\NvContainer.csproj','AnyCPU','managed','NvContainer.dll'),
 @('web-helper','PROJECT\_BUILD\Overlay On-Screen Control\NEXT ShadowPlay\NVIDIA Web Helper\NVIDIA Web Helper.vbproj','x64','managed','NVIDIA Web Helper.dll')
)
$results=@()
foreach($job in $projects){
 $name,$rel,$plat,$type,$wanted=$job
 $f=Join-Path $copy $rel;$parent=Split-Path -Parent $f
 $arg=@($f,'/p:Configuration=Release',('/p:Platform='+$plat),'/p:ShadowPlayBuildProfile=CBT1','/m:1','/nr:false','/v:minimal','/nologo')
 if($type -eq 'managed'){$arg+=@('/restore',('/p:RestoreConfigFile='+$cfg),'/p:NuGetAudit=false')}
 else{$arg+=@(('/p:CEF_ROOT='+$cef),('/p:Cbt1CefWrapperLib='+$wrap))}
 $filelog=Join-Path $log ($name+'.log')
 $old=$ErrorActionPreference;$ErrorActionPreference='Continue'
 & $ms @arg > $filelog 2>&1
 $code=$LASTEXITCODE;$ErrorActionPreference=$old
 $artifact=$null;$ver=$null;$hash=$null
 if($code -eq 0){
  $bin=Join-Path $parent 'bin'
  if(Test-Path -LiteralPath $bin){$artifact=Get-ChildItem -LiteralPath $bin -Recurse -File -Filter $wanted|Sort-Object LastWriteTimeUtc -Descending|Select-Object -First 1}
  if($artifact){
   $to=Join-Path $drop $name;[IO.Directory]::CreateDirectory($to)>$null
   Get-ChildItem -LiteralPath $artifact.DirectoryName -File | Where-Object {$_.Extension -in '.dll','.exe','.json','.pdb'} | ForEach-Object{Copy-Item -LiteralPath $_.FullName -Destination $to}
   $ver=$artifact.VersionInfo.FileVersion;$hash=(Get-FileHash -LiteralPath $artifact.FullName).Hash
   if((Get-FileHash -LiteralPath (Join-Path $to $artifact.Name)).Hash -cne $hash){$code=4}
  }else{$code=3}
 }
 $results+=[pscustomobject]@{Module=$name;ExitCode=$code;Artifact=if($artifact){$artifact.Name}else{$null};FileVersion=$ver;SHA256=$hash;Log=$filelog}
 Write-Output "CBT1_SHELL $name exit=$code version=$ver"
 if($code -ne 0){Get-Content -LiteralPath $filelog -Tail 9}
}

# Assemble only the offline Launcher/UI payload that the selected tests validate.
# This is inside the D: snapshot, not the real Build-DEV tree.
$testsExit=$null
if(@($results|Where-Object ExitCode -ne 0).Count -eq 0){
 $stage=Join-Path $copy 'Build\Build-DEV\ShadowPlay NEXT [CBT1]'
 $cefStage=Join-Path $stage 'NEXT Launcher'
 $uiStage=Join-Path $cefStage 'Resources\launcher'
 [IO.Directory]::CreateDirectory($uiStage)>$null
 Copy-Item -LiteralPath (Join-Path $drop 'launcher\Launcher.dll') -Destination $cefStage
 Copy-Item -LiteralPath (Join-Path $drop 'bootstrap\Launcher.exe') -Destination $stage
 $sourceUI=Join-Path $copy 'PROJECT\_LAUNCHER\Launcher.Cef\ui'
 & robocopy.exe $sourceUI $uiStage /E /XJ /R:0 /W:0 /NFL /NDL /NJH /NJS /NP | Out-Null
 if($LASTEXITCODE -ge 8){throw 'Launcher offline UI staging failed'}
 $nodeCmd=Get-Command node.exe -ErrorAction SilentlyContinue
 $node=if($nodeCmd){$nodeCmd.Source}else{Join-Path $HOME '.cache\codex-runtimes\codex-primary-runtime\dependencies\node\bin\node.exe'}
 if(-not (Test-Path -LiteralPath $node -PathType Leaf)){throw 'Node is required to validate Launcher parity'}
 $here=Join-Path $copy 'PROJECT\_LAUNCHER\Launcher.Cef\tests'
 $files=@('quick-ui.test.cjs','open-overlay-readiness.test.cjs','appearance-profile.test.cjs','command-center-ui.test.cjs','launcher-callback-threading-contract.test.cjs','overlay-power-contract.test.cjs')|ForEach-Object{Join-Path $here $_}
 $trace=Join-Path $log 'launcher-offline-tests.log'
 $old=$ErrorActionPreference;$ErrorActionPreference='Continue'
 & $node --test @files > $trace 2>&1
 $testsExit=$LASTEXITCODE;$ErrorActionPreference=$old
 Get-Content -LiteralPath $trace -Tail 10
}
$record=[ordered]@{lane='CBT1-Shell';fullyRunnableProduct=$false;includesCapture=$false;installed=$false;started=$false;launcherOfflineTestsExit=$testsExit;source=$src;results=$results}
$record|ConvertTo-Json -Depth 7|Set-Content -LiteralPath (Join-Path $dst 'Shell-Build-Manifest.json') -Encoding UTF8
if(@($results|Where-Object ExitCode -ne 0).Count -or $null -eq $testsExit -or $testsExit -ne 0){exit 1}
exit 0
