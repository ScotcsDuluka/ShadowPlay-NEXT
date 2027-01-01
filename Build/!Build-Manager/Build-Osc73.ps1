$ErrorActionPreference='Stop'
$root=Split-Path -Parent (Split-Path -Parent $PSScriptRoot)
$build=Split-Path -Parent $PSScriptRoot
. (Join-Path $PSScriptRoot 'Version.ps1')
if($null -eq $SpnBuildTransaction){
    $spnScript=$PSCommandPath; $spnArgs=@{}; foreach($key in $PSBoundParameters.Keys){$spnArgs[$key]=$PSBoundParameters[$key]}
    Invoke-SpnVersionedBuild -BuildRoot (Split-Path -Parent $PSScriptRoot) -Build { & $spnScript @spnArgs }
    return
}
$version=(Get-SpnBuildVersion $build).Version
$tc=& (Join-Path $PSScriptRoot 'Toolchain.ps1')
$cef='D:\SDK\CEF\cef-sdk\73\cef73'
$wrap='D:\SDK\CEF\cef-sdk\73\cef73-wrapper-build\libcef_dll_wrapper\Release\libcef_dll_wrapper.lib'
$project=Join-Path $root 'PROJECT\_BUILD\Overlay On-Screen Control\NEXT OSC73\NEXT OSC.vcxproj'
$out=Join-Path $build ('Build-Validation\NEXT-OSC73-'+(Get-Date -Format 'yyyyMMdd-HHmmss'))
New-Item -ItemType Directory -Path "$out\bin","$out\obj" -ErrorAction Stop | Out-Null
& $tc.MSBuild $project /t:Build /p:Configuration=Release /p:Platform=x64 /p:ShadowPlayBuildProfile=CBT1 "/p:SpnBuildVersion=$version" "/p:CEF_ROOT=$cef" "/p:Cbt1CefWrapperLib=$wrap" "/p:OutDir=$out\bin/" "/p:IntDir=$out\obj/" /m:1 /v:minimal /nologo
if($LASTEXITCODE -ne 0){throw 'OSC73 build failed'}
$exe=Join-Path $out 'bin\NEXT OSC.exe'
if(!(Test-Path -LiteralPath $exe)){throw 'OSC73 artifact missing'}
& (Join-Path $PSScriptRoot 'Build-WBHelper.ps1')
"Verified standalone CEF73 Host and WBHelper. Output $out; no runtime started."
