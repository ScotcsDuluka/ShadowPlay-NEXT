# Build a disposable test-only Gallery provider beside a verified Backend test exe.
# The original OSC DLL, ABI, and pinned SHA verification are unchanged.
[CmdletBinding()]
param(
 [Parameter(Mandatory)][string]$BackendTestExe,
 [Parameter(Mandatory)][string]$OutputDir
)
$ErrorActionPreference='Stop'
$backend=(Resolve-Path -LiteralPath $BackendTestExe).Path
$out=$ExecutionContext.SessionState.Path.GetUnresolvedProviderPathFromPSPath($OutputDir)
if(Test-Path -LiteralPath $out){throw 'Choose a new TEST-only fixture directory'}
$project=(Resolve-Path -LiteralPath "$PSScriptRoot/../../../..").Path
$source=Join-Path $project 'Overlay On-Screen Control/OSC/NEXT Overlay/Backend/NEXT Backend/GalleryProvider/Program.cs'
$text=[IO.File]::ReadAllText($source)
$old='string root=Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.LocalApplicationData),"Duluka Studios","ShadowPlay NEXT","OSC-GalleryProvider-11.0.5.420");'
$new='if(Environment.GetEnvironmentVariable("NEXT_CAPTURE_GALLERY_TEST")!="1") throw new InvalidOperationException("TEST only"); string sandbox=Environment.GetEnvironmentVariable("SHADOWPLAY_NEXT_DATA"); if(String.IsNullOrEmpty(sandbox)||!Path.IsPathRooted(sandbox)) throw new InvalidOperationException("TEST data root required"); string root=Path.Combine(sandbox,"GalleryProviderFixture");'
if(([regex]::Matches($text,[regex]::Escape($old))).Count -ne 1){throw 'Gallery provider staging contract changed'}
$provider=Join-Path $out 'GalleryProvider'
New-Item -ItemType Directory -Path $provider -Force|Out-Null
$copy=Join-Path $out 'NEXT-Backend-test.exe'
Copy-Item -LiteralPath $backend -Destination $copy
if((Get-FileHash -LiteralPath $backend).Hash -ne (Get-FileHash -LiteralPath $copy).Hash){throw 'Backend copy mismatch'}
$cs=Join-Path $out 'GalleryProviderFixture.cs'
[IO.File]::WriteAllText($cs,$text.Replace($old,$new),[Text.UTF8Encoding]::new($false))
$csc=Join-Path $env:WINDIR 'Microsoft.NET\Framework64\v4.0.30319\csc.exe'
$exe=Join-Path $provider 'NEXT Gallery Provider.exe'
& $csc /nologo /target:exe /platform:x64 /optimize+ /r:System.Web.Extensions.dll "/out:$exe" $cs
if($LASTEXITCODE -ne 0){throw 'Gallery fixture build failed'}
Get-FileHash -LiteralPath $exe|Out-Host
$copy
