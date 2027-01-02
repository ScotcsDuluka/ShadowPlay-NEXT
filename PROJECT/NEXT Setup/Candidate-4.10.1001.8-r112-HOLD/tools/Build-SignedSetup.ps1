 param([Parameter(Mandatory)][string]$OutputDirectory,[Parameter(Mandatory)][string]$ReleaseDescriptor,
 [Parameter(Mandatory)][string]$ReleaseSignature,[string]$BaseDescriptor,[string]$BaseSignature)
 $ErrorActionPreference='Stop'
 $approved='4d988fdb5a632bdcbe1a9b112dfaefa0a9fdba7d0f18e617414b41dcf2f5abc266de177eb56a443973f2b18d29547ae3ee090b04da0429415fbe5939136100fb'
 function Checked([string]$file){$i=Get-Item -LiteralPath $file -Force;if($i.PSIsContainer -or $i.Attributes-band[IO.FileAttributes]::ReparsePoint -or -not $i.FullName.StartsWith('V:\',[StringComparison]::OrdinalIgnoreCase)){throw 'Only authorized isolated V: detached fixture/release inputs allowed'};return $i.FullName}
 function Encode([byte[]]$b){[Convert]::ToBase64String($b).TrimEnd('=').Replace('+','-').Replace('/','_')}
 function Signature([string]$p){$v=[IO.File]::ReadAllText((Checked $p)).Trim();if($v -notmatch '^[A-Za-z0-9_-]{86}$'){throw 'Signature must be raw-64-byte base64url without padding'};return $v}
 $names=@('NEXT_RELEASE_DESCRIPTOR_PUBLIC_KEY_XY','NEXT_SETUP_RELEASE_DESCRIPTOR_B64','NEXT_SETUP_RELEASE_SIGNATURE_B64','NEXT_SETUP_BASE_DESCRIPTOR_B64','NEXT_SETUP_BASE_SIGNATURE_B64')
 $old=@{};foreach($n in $names){$old[$n]=[Environment]::GetEnvironmentVariable($n,'Process')}
 try{
 $env:NEXT_RELEASE_DESCRIPTOR_PUBLIC_KEY_XY=$approved
 $env:NEXT_SETUP_RELEASE_DESCRIPTOR_B64=Encode ([IO.File]::ReadAllBytes((Checked $ReleaseDescriptor)))
 $env:NEXT_SETUP_RELEASE_SIGNATURE_B64=Signature $ReleaseSignature
 if($env:NEXT_SETUP_MODE -eq 'package'){if(-not $BaseDescriptor -or -not $BaseSignature){throw 'Package Setup requires signed Global base pair'};$env:NEXT_SETUP_BASE_DESCRIPTOR_B64=Encode ([IO.File]::ReadAllBytes((Checked $BaseDescriptor)));$env:NEXT_SETUP_BASE_SIGNATURE_B64=Signature $BaseSignature}
 elseif($env:NEXT_SETUP_MODE -eq 'launcher'){$env:NEXT_SETUP_BASE_DESCRIPTOR_B64=$null;$env:NEXT_SETUP_BASE_SIGNATURE_B64=$null}
 else{throw 'Explicit launcher/package mode required'}
 & (Join-Path $PSScriptRoot 'Build-SingleFile.ps1') -OutputDirectory $OutputDirectory -SealedIdentity
 }finally{foreach($n in $names){[Environment]::SetEnvironmentVariable($n,$old[$n],'Process')}}

