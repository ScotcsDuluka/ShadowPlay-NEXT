# Must be run in a new PowerShell process. No signing, launch or deployment.
[CmdletBinding()]
param([string]$Version='4.10.1001.8',[string]$Label='HOLD')
$ErrorActionPreference='Stop'
if ($Version -cnotmatch '^(0|[1-9][0-9]{0,4})(\.(0|[1-9][0-9]{0,4})){3}$') {throw 'Use a four-part PE version'}
foreach($part in $Version.Split('.')){if([int]$part -gt 65535){throw 'Version component outside PE range'}}
if ($Label -notmatch '^[a-zA-Z0-9_-]+$') { throw 'Invalid candidate label' }
$project=Split-Path -Parent $PSScriptRoot
$base=Split-Path -Parent $project
if ($project -ne 'V:\ShadowPlay-NEXT-Package-Validation\Dynamic-Setup-101\Astra-Redesign\candidate') {throw 'Use the isolated CBTTEST repair source'}
$lab=$base
$bootstrap=Join-Path (Split-Path -Parent $lab) 'Ajaw-Permission-Modes\launcher-role\payload\NEXT Container\NEXT Container User Bootstrap.exe'
if(-not(Test-Path -LiteralPath $bootstrap -PathType Leaf)){throw 'Missing pinned restricted startup bootstrap'}
$env:NEXT_SETUP_USER_BOOTSTRAP_SHA256=(Get-FileHash -LiteralPath $bootstrap).Hash.ToLowerInvariant()
# This is a local lab candidate only. Never use this feature for the public
# package before a real controlled normal and admin-only install has passed.
$env:NEXT_SETUP_ENABLE_ADMIN_ONLY='1'
$env:NEXT_SETUP_ENABLE_SUPERSESSION='1'
$env:CARGO_HOME="V:\ShadowPlay-NEXT-Package-Validation\Dynamic-Setup-101\Astra-Redesign\cargo-home"
$env:TEMP="$lab\temp"
$env:TMP=$env:TEMP
$env:CARGO_TARGET_DIR="V:\ShadowPlay-NEXT-Package-Validation\Dynamic-Setup-101\Astra-Redesign\release-target"
$env:CARGO_NET_OFFLINE='true'
$env:CARGO_INCREMENTAL='0'
$env:NEXT_SETUP_FILE_VERSION=$Version
$env:NEXT_SETUP_MODE='dynamic'
$env:NEXT_SETUP_UNINSTALLER_PAYLOAD="V:\ShadowPlay-NEXT-Package-Validation\Dynamic-Setup-101\Ajaw-RC103\Maintenance\out\NEXT Uninstall.exe"
$env:NEXT_SETUP_UNINSTALLER_SHA256=(Get-FileHash -LiteralPath $env:NEXT_SETUP_UNINSTALLER_PAYLOAD).Hash.ToLowerInvariant()
foreach($k in 'NEXT_SETUP_CHANNEL','NEXT_SETUP_SPLIT_097','NEXT_SETUP_BASE_PAYLOAD','NEXT_SETUP_BUILD_PAYLOAD','NEXT_SETUP_SFX_PAYLOAD','NEXT_SETUP_INNER_SHA256'){
 [Environment]::SetEnvironmentVariable($k,$null,'Process')
}
$seven="$env:ProgramFiles\7-Zip\7z.exe"
$out="$lab\$Label"
if(Test-Path -LiteralPath $out){throw "Candidate already exists at $out"}
New-Item -ItemType Directory -Path "$out\stage" | Out-Null
Set-Location -LiteralPath $project
cargo build --locked --offline --release --bin next-rust-setup
if($LASTEXITCODE){throw 'Inner build failed'}
$inner="$out\stage\NEXT Setup Web.exe"
Copy-Item -LiteralPath "$env:CARGO_TARGET_DIR\release\next-rust-setup.exe" -Destination $inner
$env:NEXT_SETUP_SFX_PAYLOAD="$out\stage.7z"
Push-Location -LiteralPath "$out\stage"
try {
 & $seven a -t7z -m0=LZMA2 -mx=9 -md=16m -ms=on -mtm=off -mta=off -mtc=off "$out\stage.7z" 'NEXT Setup Web.exe'
 if($LASTEXITCODE){throw 'Compression failed'}
 & $seven t "$out\stage.7z"
 if($LASTEXITCODE){throw 'Inner archive test failed'}
}finally{Pop-Location}
$env:NEXT_SETUP_INNER_SHA256=(Get-FileHash -LiteralPath $inner).Hash
cargo build --locked --offline --release --bin next-setup-bootstrap
if($LASTEXITCODE){throw 'Bootstrap build failed'}
$exe="$out\NEXT Setup.exe"
Copy-Item -LiteralPath "$env:CARGO_TARGET_DIR\release\next-setup-bootstrap.exe" -Destination $exe
foreach($file in $inner,$exe){
 $i=Get-Item -LiteralPath $file
 if($i.VersionInfo.CompanyName -cne ('Duluka Studios'+[char]0x2122) -or $i.VersionInfo.FileVersion -cne $Version -or
    $i.VersionInfo.ProductVersion -cne $Version -or $i.VersionInfo.FileDescription -cne 'ShadowPlay NEXT Project' -or
    $i.VersionInfo.OriginalFilename -cne 'NEXT Setup.exe'){throw "Unexpected PE resources in $file"}
 if($i.Length -lt 3 -or $i.Length -gt 32MB){throw 'Image exceeds cache limit'}
 $i.VersionInfo | Format-List CompanyName,FileDescription,FileVersion,OriginalFilename
 Get-FileHash -LiteralPath $file | Format-List
}
$hash=(Get-FileHash -LiteralPath $exe).Hash.ToLowerInvariant()
"$hash  NEXT Setup.exe" | Set-Content -LiteralPath "$out\SHA256SUMS.txt" -Encoding ascii


