param(
    [string]$Upstream='D:\Development\Overlay-Hook-Research\Universal-Dear-ImGui-Hook-v2.0.0',
    [string]$Out='D:\Development\Overlay-Hook-Research\build-v2.0.0',
    [ValidateRange(1,16)][int]$Jobs=4
)
$ErrorActionPreference='Stop'
$pin='f876fcdd5bd0cdd0fff5e69ca1b1c2b7057d9cfd'
if((git -C $Upstream rev-parse HEAD).Trim() -ne $pin){throw 'Unexpected upstream revision'}
if(git -C $Upstream status --porcelain){throw 'Upstream checkout is not clean; preserve it and use a separate research checkout'}
foreach($Arch in @('x64','Win32')){
    $build=Join-Path $Out $Arch
    New-Item -ItemType Directory -Path $build -Force|Out-Null
    & cmake -S $Upstream -B $build -G 'Visual Studio 18 2026' -A $Arch -DUIH_BUILD_EXAMPLE=OFF -DUIH_BUILD_TESTS=ON -DUIH_STATIC_RUNTIME=ON
    if($LASTEXITCODE -ne 0){throw "Configure failed $Arch"}
    & cmake --build $build --config Release --target uih uih_host --parallel $Jobs
    if($LASTEXITCODE -ne 0){throw "Build failed $Arch"}
}
