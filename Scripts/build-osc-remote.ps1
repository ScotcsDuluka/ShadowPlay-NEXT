$env:CEF_ROOT = 'D:\SDK\CEF\cef-sdk\cef73'
$msbuild = 'C:\Program Files\Microsoft Visual Studio\18\Community\MSBuild\Current\Bin\MSBuild.exe'
$proj = 'C:\My Project\NVIDIA-Shadowplay\Project\_BUILD\Overlay On-Screen Control\NEXT OSC\NEXT OSC.vcxproj'
& $msbuild $proj /p:Configuration=Release /p:Platform=x64 /m /v:m /nologo
exit $LASTEXITCODE
