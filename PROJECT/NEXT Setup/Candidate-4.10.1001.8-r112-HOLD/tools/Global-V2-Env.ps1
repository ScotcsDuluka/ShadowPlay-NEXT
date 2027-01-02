# Must be run in a new PowerShell process. No signing, launch or deployment.
[CmdletBinding()]
param([string]$Version='4.10.1001.8',[string]$Label='HOLD')
$ErrorActionPreference='Stop'
if ($Version -cnotmatch '^(0|[1-9][0-9]{0,4})(\.(0|[1-9][0-9]{0,4})){3}$') {throw 'Use a four-part PE version'}
foreach($part in $Version.Split('.')){if([int]$part -gt 65535){throw 'Version component outside PE range'}}
if ($Label -notmatch '^[a-zA-Z0-9_-]+$') { throw 'Invalid candidate label' }
$project=(Get-Location).Path
$base=Split-Path -Parent $project
if ($project -ne 'V:\ShadowPlay-NEXT-Package-Validation\ASTRA-Global-r112-20270101\Installer') {throw 'Use the isolated Global V2 source'}
$lab=$base
$bootstrap='V:\ShadowPlay-NEXT-Package-Validation\ASTRA-Global-r112-20270101\base-launcher\payload\NEXT Container\NEXT Container User Bootstrap.exe'
if(-not(Test-Path -LiteralPath $bootstrap -PathType Leaf)){throw 'Missing pinned restricted startup bootstrap'}
$env:NEXT_SETUP_USER_BOOTSTRAP_SHA256=(Get-FileHash -LiteralPath $bootstrap).Hash.ToLowerInvariant()
if($env:NEXT_SETUP_USER_BOOTSTRAP_SHA256 -ne 'ca9a6727f87e0bf5628dc9ed8fab00c9a799a4163c8cb4c8ab1b02b31517bbc8'){throw 'bootstrap pin changed'}
# This is a local lab candidate only. Never use this feature for the public
# package before a real controlled normal and admin-only install has passed.
$env:NEXT_SETUP_ENABLE_ADMIN_ONLY='1'
$env:NEXT_SETUP_ENABLE_SUPERSESSION='1'
$env:CARGO_HOME="V:\ShadowPlay-NEXT-Package-Validation\ASTRA-Global-r112-20270101\cargo-home"
$env:TEMP="$lab\temp"
$env:TMP=$env:TEMP
$env:CARGO_TARGET_DIR="V:\ShadowPlay-NEXT-Package-Validation\ASTRA-Global-r112-20270101\test-target"
$env:CARGO_NET_OFFLINE='true'
$env:CARGO_INCREMENTAL='0'
$env:NEXT_SETUP_FILE_VERSION=$Version
$env:NEXT_SETUP_MODE='dynamic'
$env:NEXT_SETUP_UNINSTALLER_PAYLOAD="$lab\Maintenance\out\NEXT Uninstall.exe"
$env:ASTRA_MAINTENANCE_PRIOR="$lab\deps\prior.exe"
$env:NEXT_SETUP_UNINSTALLER_SHA256=(Get-FileHash -LiteralPath $env:NEXT_SETUP_UNINSTALLER_PAYLOAD).Hash.ToLowerInvariant()
foreach($k in 'NEXT_SETUP_CHANNEL','NEXT_SETUP_SPLIT_097','NEXT_SETUP_BASE_PAYLOAD','NEXT_SETUP_BUILD_PAYLOAD','NEXT_SETUP_SFX_PAYLOAD','NEXT_SETUP_INNER_SHA256'){
 [Environment]::SetEnvironmentVariable($k,$null,'Process')
}

$env:PATH="V:\ShadowPlay-NEXT-Package-Validation\Dynamic-Setup-101\Astra-RC107-Recovery\toolchain\bin;$env:PATH"
$env:CARGO_PROFILE_TEST_DEBUG='0'
$env:CARGO_PROFILE_DEV_DEBUG='0'
$env:CARGO_BUILD_JOBS='4'
$env:ASTRA_INPUTS="$lab\inputs"
if($env:NEXT_SETUP_UNINSTALLER_SHA256 -ne 'ccaa6177323e3f1d20bb8e72947c30ccb30627f2518740f90f86eaa33bf7ce4a'){throw 'maintenance pin changed'}
# RC103 is the only legacy migration identity. Keep the old lab HOLD outside the allowlist.
if((Get-FileHash -LiteralPath $env:ASTRA_MAINTENANCE_PRIOR).Hash -ne '5affeca43a147971de1a9a837f8ccea5ca7e90e18b02f74e430ce3bdb3437f8d'){throw 'RC103 migration pin changed'}
$env:ASTRA_P0=$lab