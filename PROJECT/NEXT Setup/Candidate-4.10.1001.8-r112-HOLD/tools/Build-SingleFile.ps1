param([Parameter(Mandatory)][string]$OutputDirectory,[string]$SevenZip="$env:ProgramFiles\7-Zip\7z.exe",[switch]$SealedIdentity)
$ErrorActionPreference='Stop'
$project=Split-Path -Parent $PSScriptRoot
if(!(Test-Path -LiteralPath $SevenZip)){throw '7-Zip required on the BUILD machine only'}
$OutDir=[IO.Path]::GetFullPath($OutputDirectory)
New-Item -ItemType Directory $OutDir -Force|Out-Null
$target=if($env:CARGO_TARGET_DIR){$env:CARGO_TARGET_DIR}else{Join-Path $project target}
$oldP=$env:NEXT_SETUP_SFX_PAYLOAD;$oldH=$env:NEXT_SETUP_INNER_SHA256; $featureArgs=@();if($SealedIdentity){$featureArgs=@("--features","sealed-build-identity");foreach($n in @("NEXT_RELEASE_DESCRIPTOR_PUBLIC_KEY_XY","NEXT_SETUP_RELEASE_DESCRIPTOR_B64","NEXT_SETUP_RELEASE_SIGNATURE_B64")){if(-not [Environment]::GetEnvironmentVariable($n,"Process")){throw "Missing signed release input $n"}};if($env:NEXT_SETUP_MODE-eq"package"){foreach($n in @("NEXT_SETUP_BASE_DESCRIPTOR_B64","NEXT_SETUP_BASE_SIGNATURE_B64")){if(-not [Environment]::GetEnvironmentVariable($n,"Process")){throw "Missing signed base input $n"}}}}
try{
 $env:NEXT_SETUP_SFX_PAYLOAD=$null;$env:NEXT_SETUP_INNER_SHA256=$null
 cargo build --manifest-path "$project\Cargo.toml" --release --locked --offline @featureArgs --bin next-rust-setup
 if($LASTEXITCODE){throw 'inner Setup build failed'}
 $stage=Join-Path $OutDir ('sfx-build-'+[guid]::NewGuid().ToString('N'))
 New-Item -ItemType Directory "$stage\inner" -Force|Out-Null
 $inner="$stage\inner\NEXT Setup Web.exe";Copy-Item -LiteralPath "$target\release\next-rust-setup.exe" -Destination $inner
 $archive="$stage\setup-inner.7z"
 Push-Location "$stage\inner"
 try {& $SevenZip a -t7z -m0=LZMA2 -mx=9 -md=16m -ms=on $archive 'NEXT Setup Web.exe';if($LASTEXITCODE){throw '7z packaging failed'}}finally{Pop-Location}
 $env:NEXT_SETUP_SFX_PAYLOAD=$archive;$env:NEXT_SETUP_INNER_SHA256=(Get-FileHash -LiteralPath $inner).Hash
 cargo build --manifest-path "$project\Cargo.toml" --release --locked --offline @featureArgs --bin next-setup-bootstrap
 if($LASTEXITCODE){throw 'outer Setup build failed'}
 $name=switch($env:NEXT_SETUP_MODE){'launcher'{'NEXT Launcher Setup.exe'} 'package'{'NEXT Package Setup.exe'} default{'NEXT Setup.exe'}};$destination=Join-Path $OutDir $name
 if(Test-Path -LiteralPath $destination){throw "refusing overwrite: $destination"}
 Copy-Item -LiteralPath "$target\release\next-setup-bootstrap.exe" -Destination $destination
 if($SealedIdentity){$verified=Start-Process -FilePath $destination -ArgumentList "--verify-release-profile" -PassThru -Wait -WindowStyle Hidden;if($verified.ExitCode-ne0){throw "Signed Setup release profile verification failed"}}
 Get-FileHash -LiteralPath $destination
}finally{$env:NEXT_SETUP_SFX_PAYLOAD=$oldP;$env:NEXT_SETUP_INNER_SHA256=$oldH}
