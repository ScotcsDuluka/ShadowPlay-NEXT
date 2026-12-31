$ErrorActionPreference = 'Continue'
$build = 'C:\My Project\NVIDIA-Shadowplay\build\NVIDIA ShadowPlay\Overlay On-Screen Control\NEXT OSC'
$new   = 'C:\My Project\NVIDIA-Shadowplay\Project\_BUILD\Overlay On-Screen Control\NEXT OSC\bin\x64\Release'

# 1) backup current deployed exe
Copy-Item -LiteralPath (Join-Path $build 'NEXT OSC.exe') -Destination (Join-Path $build 'NEXT OSC.exe.bak-dsf-20261019') -Force
Write-Host 'BACKUP OK'

# 2) kill running instance
taskkill /IM 'NEXT OSC.exe' /F 2>$null
Start-Sleep -Milliseconds 800

# 3) deploy new exe + pdb
Copy-Item -LiteralPath (Join-Path $new 'NEXT OSC.exe') -Destination (Join-Path $build 'NEXT OSC.exe') -Force
Copy-Item -LiteralPath (Join-Path $new 'NEXT OSC.pdb') -Destination (Join-Path $build 'NEXT OSC.pdb') -Force
Write-Host 'DEPLOY OK'

# 4) restart
Start-Process -FilePath (Join-Path $build 'NEXT OSC.exe') -WorkingDirectory $build
Start-Sleep -Seconds 3
Get-Process | Where-Object { $_.Name -like '*NEXT OSC*' } | Select-Object Name, Id | Format-Table -AutoSize
Write-Host 'RESTART DONE'
