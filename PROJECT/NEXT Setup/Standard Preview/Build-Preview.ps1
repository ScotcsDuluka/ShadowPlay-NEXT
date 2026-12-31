$ErrorActionPreference='Stop'
$root=[IO.Path]::GetFullPath((Join-Path $PSScriptRoot '..\..\..'))
$out=Join-Path $root 'Build\Build-Validation\NEXT-Setup-Standard-Preview'
[IO.Directory]::CreateDirectory($out)|Out-Null
$vswhere='C:\Program Files (x86)\Microsoft Visual Studio\Installer\vswhere.exe'
$vs=& $vswhere -latest -products '*' -requires Microsoft.VisualStudio.Component.VC.Tools.x86.x64 -property installationPath
if(!$vs){throw 'MSVC x64 compiler unavailable'}
$vc=Join-Path $vs.Trim() 'VC\Auxiliary\Build\vcvars64.bat'
$brand=Join-Path $root 'PROJECT\_LAUNCHER\Launcher.Cef\ui\assets\next-welcome-brand.jpg'
$icon=[IO.Path]::GetFullPath((Join-Path $PSScriptRoot '..\setup.ico'))
$manifest=Join-Path $PSScriptRoot 'SetupStandardPreview.manifest'
$cpp=Join-Path $PSScriptRoot 'SetupStandardPreview.cpp'
$rc=Join-Path $out 'SetupStandardPreview.rc';$res=Join-Path $out 'SetupStandardPreview.res';$obj=Join-Path $out 'SetupStandardPreview.obj';$exe=Join-Path $out 'NEXT Setup Standard Preview.exe'
$esc={param($v)$v.Replace('\','\\')}
$lines=@('101 ICON "'+(& $esc $icon)+'"','201 RCDATA "'+(& $esc $brand)+'"','1 24 "'+(& $esc $manifest)+'"')
[IO.File]::WriteAllLines($rc,$lines,[Text.Encoding]::ASCII)
$cmd='call "'+$vc+'" >nul && rc.exe /nologo /fo "'+$res+'" "'+$rc+'" && cl.exe /nologo /std:c++17 /EHsc /MT /O2 /DUNICODE /D_UNICODE /Fo"'+$obj+'" "'+$cpp+'" "'+$res+'" /link /SUBSYSTEM:WINDOWS /MACHINE:X64 /MANIFEST:NO /OUT:"'+$exe+'" && dumpbin.exe /dependents "'+$exe+'"'
& cmd.exe /d /s /c $cmd
if($LASTEXITCODE -ne 0){throw "Native Setup preview compiler exit $LASTEXITCODE"}
"Built: $exe"