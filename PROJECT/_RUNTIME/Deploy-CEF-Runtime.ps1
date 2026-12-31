#requires -Version 5.1
[CmdletBinding()]
param([ValidateSet('Osc128')][string]$OscHost='Osc128')
$ErrorActionPreference='Stop'
$root=Split-Path -Parent (Split-Path -Parent $PSScriptRoot)
$b=Join-Path $root 'Build'
$manager=Join-Path $b '!Build-Manager'
. (Join-Path $manager 'DevOutput.ps1')
$dev=Get-SpnDevOutputRoot -BuildRoot $b
# physical DEV root resolved above
. (Join-Path $manager 'OscProfile.ps1') -OscHost $OscHost
$dest=Join-Path $dev $runtimePath
$sdk=$cef
if(!(Test-Path -LiteralPath $dev -PathType Container)){throw 'DEV missing'}
if(@(Get-CimInstance Win32_Process | Where-Object {$_.ExecutablePath -and $_.ExecutablePath.StartsWith($dev+'\',[StringComparison]::OrdinalIgnoreCase)}).Count){throw 'DEV running; stop before staging'}
$files=@()
foreach($name in $payload){
 $files+=@{Source=(Join-Path $sdk ('Release\'+$name));Target=(Join-Path $dest $name)}
}
$resources=Join-Path $sdk 'Resources'
foreach($f in Get-ChildItem -LiteralPath $resources -File -Recurse){
 $rel=$f.FullName.Substring($resources.Length).TrimStart('\')
 $files+=@{Source=$f.FullName; Target=(Join-Path $dest $rel)}
}
foreach($f in $files){
 if(!(Test-Path -LiteralPath $f.Source -PathType Leaf)){throw "Missing SDK runtime: $($f.Source)"}
 if((Test-Path -LiteralPath $f.Target) -and (Get-FileHash -LiteralPath $f.Target).Hash -ne (Get-FileHash -LiteralPath $f.Source).Hash){throw "Existing runtime differs: $($f.Target)"}
}
foreach($f in $files){
 [IO.Directory]::CreateDirectory((Split-Path -Parent $f.Target))|Out-Null
 if(!(Test-Path -LiteralPath $f.Target)){Copy-Item -LiteralPath $f.Source -Destination $f.Target -ErrorAction Stop}
 if((Get-FileHash -LiteralPath $f.Source).Hash -ne (Get-FileHash -LiteralPath $f.Target).Hash){throw "Runtime hash mismatch: $($f.Target)"}
}
"CEF runtime deployed: $($files.Count) files; single shared payload at $dest"
Get-Item -LiteralPath (Join-Path $dest 'libcef.dll') | Select FullName,Length,@{n='FileVersion';e={$_.VersionInfo.FileVersion}} | Format-List

