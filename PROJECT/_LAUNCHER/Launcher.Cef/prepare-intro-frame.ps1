# Prepare the exact MP4's last frame for the native slide transition.
# The MP4 itself is still played directly by Windows Media Foundation.
param(
    [string]$Source = (Join-Path $PSScriptRoot 'ui\media\Loading.mp4'),
    [string]$OutputDir = (Join-Path $PSScriptRoot 'ui\media')
)
$ErrorActionPreference = 'Stop'
$repo = Split-Path -Parent (Split-Path -Parent $PSScriptRoot)
$tools = Join-Path $repo 'build\NVIDIA ShadowPlay\NVIDIA Capture\FFmpeg'
$ffmpeg = Join-Path $tools 'ffmpeg.exe'
$ffprobe = Join-Path $tools 'ffprobe.exe'
foreach ($file in @($Source, $ffmpeg, $ffprobe)) {
    if (!(Test-Path -LiteralPath $file -PathType Leaf)) { throw "Required file missing: $file" }
}
if (!(Test-Path -LiteralPath $OutputDir -PathType Container)) { throw "Output directory missing: $OutputDir" }
$sourceHash = (Get-FileHash -LiteralPath $Source -Algorithm SHA256).Hash.ToLowerInvariant()
$countText = @(& $ffprobe -v error -select_streams v:0 -count_frames -show_entries stream=nb_read_frames -of 'default=nokey=1:noprint_wrappers=1' $Source)
if ($LASTEXITCODE -ne 0 -or $countText.Count -ne 1 -or $countText[0] -notmatch '^\d+$') { throw 'Could not count video frames' }
$count = [int64]$countText[0]
if ($count -lt 1) { throw 'The MP4 has no video frames' }
$last = $count - 1
$target = Join-Path $OutputDir ("Loading-end-$sourceHash.bmp")
$temp = Join-Path $OutputDir ('.launcher-endframe-' + [guid]::NewGuid().ToString('N') + '.bmp')
try {
    $filter = "select=eq(n\,$last),scale=1920:1080:force_original_aspect_ratio=decrease:flags=lanczos"
    & $ffmpeg -hide_banner -v error -i $Source -map 0:v:0 -vf $filter -frames:v 1 -pix_fmt bgr24 -n $temp
    if ($LASTEXITCODE -ne 0 -or !(Test-Path -LiteralPath $temp -PathType Leaf) -or (Get-Item -LiteralPath $temp).Length -le 54) { throw 'Last-frame extraction failed' }
    if ((Get-FileHash -LiteralPath $Source -Algorithm SHA256).Hash.ToLowerInvariant() -ne $sourceHash) { throw 'Source changed during extraction; no frame was installed' }
    if (Test-Path -LiteralPath $target) {
        if ((Get-FileHash -LiteralPath $target -Algorithm SHA256).Hash -ne (Get-FileHash -LiteralPath $temp -Algorithm SHA256).Hash) { throw "Existing frame differs; no file was replaced: $target" }
    } else {
        Move-Item -LiteralPath $temp -Destination $target
    }
    Write-Output "INTRO_FRAME_READY: $target ($count video frames)"
} finally {
    if (Test-Path -LiteralPath $temp) { Remove-Item -LiteralPath $temp -Force }
}
