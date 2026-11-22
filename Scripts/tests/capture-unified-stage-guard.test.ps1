# Read-only negative tests: the standalone CaptureUnified staging utility must
# reject -Dest within the active Runtime before QSV probes or source builds.
$ErrorActionPreference='Stop'
$repo=Split-Path -Parent (Split-Path -Parent $PSScriptRoot)
$script=Join-Path $repo 'Scripts\Build-CaptureUnified.ps1'
$runtime=Join-Path $repo 'Build\NVIDIA ShadowPlay'
$files=@(
    (Join-Path $runtime 'NVIDIA Capture\NvCapture.exe'),
    (Join-Path $runtime 'NVIDIA Capture\NvCapture.dll'),
    (Join-Path $runtime 'NVIDIA Config\nvcontainer.json')
)
$before=@($files|ForEach-Object{(Get-FileHash -LiteralPath $_ -Algorithm SHA256).Hash})
$cases=@(
    @{Name='exact-production';Dest=$runtime},
    @{Name='nested-production';Dest=(Join-Path $runtime 'NVIDIA Capture\unwanted-stage')},
    @{Name='normalized-parent-traversal';Dest=(Join-Path $runtime '..\NVIDIA ShadowPlay\NVIDIA Capture\unwanted-stage')}
)
foreach($c in $cases){
    $prior=$ErrorActionPreference
    try {
        $ErrorActionPreference='Continue'
        $output=@(& powershell.exe -NoProfile -ExecutionPolicy Bypass -File $script -Dest $c.Dest -NoBuild 2>&1)
        $rc=$LASTEXITCODE
    } finally { $ErrorActionPreference=$prior }
    if($rc -eq 0 -or @($output|Where-Object{
        [string]$_ -like '*CaptureUnified is an isolated staging tool*'
    }).Count -eq 0){throw "Failed to reject Capture Unified unsafe destination: $($c.Name)"}
    Write-Output "PASS CAPTURE_UNIFIED_PRODUCTION_GUARD_$($c.Name)"
}
$after=@($files|ForEach-Object{(Get-FileHash -LiteralPath $_ -Algorithm SHA256).Hash})
for($i=0;$i -lt $files.Count;$i++){
    if($before[$i] -ne $after[$i]){throw "Unexpected Production change: $($files[$i])"}
}
Write-Output 'PASS CAPTURE_UNIFIED_GUARD_PRODUCTION_HASHES_UNCHANGED'
