$ErrorActionPreference = 'Continue'
$build = 'C:\My Project\NVIDIA-Shadowplay\build\NVIDIA ShadowPlay\Overlay On-Screen Control\NEXT OSC'
$new   = 'C:\My Project\NVIDIA-Shadowplay\Project\_BUILD\Overlay On-Screen Control\NEXT OSC\bin\x64\Release'

# 1) preserve owner-approved genuine exe under its own backup name (once)
$genuineBak = Join-Path $build 'NEXT OSC.exe.bak-genuine-20261020'
if (-not (Test-Path $genuineBak)) {
    Copy-Item -LiteralPath (Join-Path $build 'NEXT OSC.exe') -Destination $genuineBak -Force
    Write-Host 'BACKUP OK (bak-genuine-20261020)'
} else {
    Write-Host 'genuine backup already exists — kept'
}

# 2) kill running instance
taskkill /IM 'NEXT OSC.exe' /F 2>$null
Start-Sleep -Milliseconds 800

# 3) deploy perf1 exe + pdb
Copy-Item -LiteralPath (Join-Path $new 'NEXT OSC.exe') -Destination (Join-Path $build 'NEXT OSC.exe') -Force
Copy-Item -LiteralPath (Join-Path $new 'NEXT OSC.pdb') -Destination (Join-Path $build 'NEXT OSC.pdb') -Force
Write-Host 'DEPLOY OK (perf1: 3 buffers + present retry backoff)'

# 4) restart in OWNER console session
& 'C:\My Project\NVIDIA-Shadowplay\Scripts\restart-osc-console.ps1'
