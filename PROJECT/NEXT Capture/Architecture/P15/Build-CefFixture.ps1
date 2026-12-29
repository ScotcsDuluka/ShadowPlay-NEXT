# Build a standalone P15 CEF128 OSR test browser. Supply a verified SDK copy
# (`include/` and `lib/` containing libcef.lib and libcef_dll_wrapper.lib)
# and the matching CEF runtime. No installed host, registry or service changes.
[CmdletBinding()]
param(
    [Parameter(Mandatory)][string]$SdkCopy,
    [Parameter(Mandatory)][string]$Runtime,
    [Parameter(Mandatory)][string]$OutputDir
)
$ErrorActionPreference='Stop'
$sdk=(Resolve-Path -LiteralPath $SdkCopy).Path
$runtime=(Resolve-Path -LiteralPath $Runtime).Path
$output=$ExecutionContext.SessionState.Path.GetUnresolvedProviderPathFromPSPath($OutputDir)
if(Test-Path -LiteralPath $output){throw 'OutputDir must be a new disposable directory'}
$source=(Resolve-Path -LiteralPath "$PSScriptRoot/../../tests/p15/cef-fixture.cpp").Path
$header=Get-Content -LiteralPath "$sdk/include/cef_version.h" -Raw
if($header -notmatch '#define CEF_VERSION "([^"]+)"'){throw 'Invalid SDK version'}
$version=$Matches[1]
if(-not $version.StartsWith('128.')){throw 'CEF SDK must be version 128'}
if((Get-Item -LiteralPath "$runtime/libcef.dll").VersionInfo.ProductVersion -ne $version){throw 'CEF SDK/runtime mismatch'}
foreach($lib in 'libcef.lib','libcef_dll_wrapper.lib'){if(-not(Test-Path -LiteralPath "$sdk/lib/$lib" -PathType Leaf)){throw "Missing $lib"}}
$vswhere='C:\Program Files (x86)\Microsoft Visual Studio\Installer\vswhere.exe'
$vs=@(& $vswhere -latest -products '*' -requires Microsoft.VisualStudio.Component.VC.Tools.x86.x64 -property installationPath)
if($LASTEXITCODE -ne 0 -or $vs.Count -ne 1){throw 'Visual Studio C++ tools not found'}
$vc=Join-Path $vs[0] 'VC/Auxiliary/Build/vcvars64.bat'
foreach($file in @($sdk,$runtime,$output,$source,$vc)){if($file -match '[\r\n"%&|<>^]'){throw 'Unsupported shell character in build path'}}
$bin=Join-Path $output 'runtime'
New-Item -ItemType Directory -Path $bin|Out-Null
$hashes=@(foreach($f in Get-ChildItem -LiteralPath $runtime -Recurse -File){
    if($f.Attributes -band [IO.FileAttributes]::ReparsePoint){throw 'Linked runtime file'}
    $rel=$f.FullName.Substring($runtime.Length+1);$to=Join-Path $bin $rel
    New-Item -ItemType Directory -Path (Split-Path $to -Parent) -Force|Out-Null
    Copy-Item -LiteralPath $f.FullName -Destination $to
    $hash=(Get-FileHash -LiteralPath $f.FullName).Hash
    if((Get-FileHash -LiteralPath $to).Hash -ne $hash){throw "Runtime SHA mismatch $rel"}
    [pscustomobject]@{File=$rel;SHA256=$hash;Bytes=$f.Length}
})
$hashes|ConvertTo-Json -Depth 3|Set-Content -LiteralPath "$output/runtime-manifest.json" -Encoding UTF8
$cmd=@"
@echo off
call "$vc" >nul
if errorlevel 1 exit /b 1
cl /nologo /std:c++20 /EHsc /MT /utf-8 /DUNICODE /D_UNICODE /DNOMINMAX /DWIN32_LEAN_AND_MEAN /DNDEBUG /I"$sdk" /Fo"$output\cef-fixture.obj" /Fe"$bin\P15-CEF-Fixture.exe" "$source" /link /SUBSYSTEM:WINDOWS "$sdk\lib\libcef.lib" "$sdk\lib\libcef_dll_wrapper.lib" user32.lib shell32.lib gdi32.lib ole32.lib oleaut32.lib shlwapi.lib version.lib winmm.lib ws2_32.lib advapi32.lib comdlg32.lib psapi.lib dbghelp.lib
exit /b %errorlevel%
"@
[IO.File]::WriteAllText("$output/compile.cmd",$cmd,[Text.UTF8Encoding]::new($false))
& cmd.exe /d /c "$output/compile.cmd" > "$output/compile.log" 2>&1
$exitCode=$LASTEXITCODE
Get-Content -LiteralPath "$output/compile.log"
$exe=Join-Path $bin 'P15-CEF-Fixture.exe'
if($exitCode -ne 0 -or -not(Test-Path -LiteralPath $exe -PathType Leaf)){throw "CEF fixture build failed: $exitCode"}
Get-FileHash -LiteralPath $exe | ConvertTo-Json|Set-Content -LiteralPath "$output/fixture-hash.json" -Encoding UTF8
Write-Output $exe
