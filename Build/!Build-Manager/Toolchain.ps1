#requires -Version 5.1
[CmdletBinding()]
param()
$ErrorActionPreference='Stop'
$vswhere=Join-Path ([Environment]::GetEnvironmentVariable('ProgramFiles(x86)')) 'Microsoft Visual Studio\Installer\vswhere.exe'
if(!(Test-Path -LiteralPath $vswhere -PathType Leaf)){throw 'Visual Studio locator missing'}
$msbuild= & $vswhere -latest -products '*' -requires Microsoft.VisualStudio.Component.VC.Tools.x86.x64 -find 'MSBuild\Current\Bin\MSBuild.exe' | Select-Object -First 1
if(!$msbuild -or !(Test-Path -LiteralPath $msbuild -PathType Leaf)){throw 'MSBuild with C++ tools not found'}
$dotnet=(Get-Command dotnet.exe -ErrorAction Stop).Source
$msVersion= & $msbuild -version -nologo | Select-Object -Last 1
if($LASTEXITCODE -ne 0){throw 'MSBuild failed to respond'}
$sdk= & $dotnet --list-sdks
if($LASTEXITCODE -ne 0 -or !$sdk){throw '.NET SDK not available'}
[pscustomobject]@{MSBuild=$msbuild; MSBuildVersion=$msVersion; DotNet=$dotnet; SDKs=($sdk -join '; ')}

