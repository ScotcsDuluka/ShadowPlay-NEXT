#requires -Version 5.1
param([Parameter(Mandatory)][ValidatePattern('^[A-Fa-f0-9]{64}$')][string]$ExpectedDevSha256)
$ErrorActionPreference='Stop'
$build=Split-Path -Parent $PSScriptRoot
. (Join-Path $PSScriptRoot 'DevOutput.ps1')
$dev=Get-SpnDevOutputRoot -BuildRoot $build
$root=Split-Path -Parent $build
$source=Join-Path $root 'PROJECT\_BUILD\Overlay On-Screen Control\OSC\Backend\NEXT Overlay Adapter\handlers\misc.js'
$target=Join-Path $dev 'Overlay On-Screen Control\OSC\Backend\NEXT Overlay Adapter\handlers\misc.js'
$backend=@(Get-CimInstance Win32_Process|Where-Object{$_.Name -in @('NvNode.exe','NEXT WBHelper.exe','NVIDIA Web Helper.exe')})
if($backend.Count -or (Get-NetTCPConnection -LocalPort 59011 -State Listen -ErrorAction SilentlyContinue)){throw 'Web Helper/Node is running; no files changed'}
$before=(Get-FileHash -LiteralPath $target).Hash
$after=(Get-FileHash -LiteralPath $source).Hash
if($before -eq $after){'DEV already matches; no files changed';return}
if($before -ne $ExpectedDevSha256){throw 'DEV adapter changed; stopped before replacing'}
$node='C:\Program Files\nodejs\node.exe'
& $node --check $source
if($LASTEXITCODE){throw 'Gallery source did not pass syntax check'}
$dir=Join-Path $PSScriptRoot ('Staging\GalleryAdapter-Replace-'+(Get-Date -Format 'yyyyMMdd-HHmmss'))
[IO.Directory]::CreateDirectory($dir)|Out-Null
$backup=Join-Path $dir 'misc.before.js'
Copy-Item -LiteralPath $target -Destination $backup
if((Get-FileHash -LiteralPath $backup).Hash -ne $before){throw 'Backup hash mismatch'}
try{
 Copy-Item -LiteralPath $source -Destination $target -Force
 if((Get-FileHash -LiteralPath $target).Hash -ne $after){throw 'DEV adapter hash mismatch'}
}catch{
 Copy-Item -LiteralPath $backup -Destination $target -Force
 throw
}
"DEPLOYED Gallery adapter only; SHA256=$after"