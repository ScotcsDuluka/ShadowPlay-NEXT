
#requires -Version 5.1
[CmdletBinding()]
param()
$ErrorActionPreference='Stop'
$root=[IO.Path]::GetFullPath((Split-Path -Parent $PSScriptRoot)).TrimEnd('\')
$relative='Build/Build-DEV/Config-Build/Build-DEV/build-paths.json'
$manifest=Join-Path $root $relative
$c=Get-Content -LiteralPath $manifest -Raw -Encoding UTF8 | ConvertFrom-Json
if($c.profile -cne 'CBT1' -or $c.schemaVersion -ne 1){throw 'Unexpected manifest version or profile'}
function Resolve($path) {
 if([string]::IsNullOrWhiteSpace($path) -or [IO.Path]::IsPathRooted($path) -or $path -match '(^|[\\/])\.\.([\\/]|$)'){throw "Unsafe relative path: $path"}
 $f=[IO.Path]::GetFullPath((Join-Path $root $path))
 if(-not $f.StartsWith($root+'\',[StringComparison]::OrdinalIgnoreCase)){throw "Path escapes repository: $path"}
 return $f
}
$items=@{}
foreach($k in $c.paths.PSObject.Properties) {
 $f=Resolve $k.Value
 if(-not (Test-Path -LiteralPath $f)){throw "Missing $($k.Name): $($k.Value)"}
 if((Get-Item -LiteralPath $f -Force).Attributes -band [IO.FileAttributes]::ReparsePoint){throw "Redirect detected: $($k.Name)"}
 $items[$k.Name]=$f
}
if((Split-Path -Parent $manifest) -ine $items.configurationRoot){throw 'Manifest directory must be its own configurationRoot'}
foreach($a in 'devOutput','testRoot','productOutput'){
 foreach($b in 'configurationRoot','layoutPreview','devOutput','testRoot','productOutput'){
  if($a -eq $b){continue}
  if($items[$a] -ieq $items[$b] -or $items[$a].StartsWith($items[$b]+'\',[StringComparison]::OrdinalIgnoreCase) -or $items[$b].StartsWith($items[$a]+'\',[StringComparison]::OrdinalIgnoreCase)){throw "Overlapping roles: $a / $b"}
 }
}
$l=Get-Content -LiteralPath $items.layoutDefinition -Raw -Encoding UTF8|ConvertFrom-Json
if((Resolve $l.outputRoot) -ine $items.devOutput -or (Resolve $l.sourceRoot) -ine $items.sourceRoot){throw 'dev-layout.json disagrees about source or DEV output'}
$v=Get-Content -LiteralPath $items.versionTemplate -Raw -Encoding UTF8|ConvertFrom-Json
$resolved=([string]$v.version).Replace('$build',([string]$c.version.buildNumber))
if($resolved -cne $c.version.expectedCBT1Version -or (Split-Path -Leaf $items.versionMarker) -cne ($resolved+'.Build') -or @(Get-ChildItem -LiteralPath $items.configurationRoot -File -Filter '*.Build').Count -ne 1){throw 'Version template/marker mismatch'}
foreach($k in @('build','restore','deploy','restart','stage','modifySource')){if($c.executionPolicy.$k){throw "Read-only contract denies $k"}}
if(Test-Path -LiteralPath (Join-Path $root 'Build/Config-Build/Build-DEV')){throw 'Duplicate legacy Config-Build root requires explicit review'}
"LAYOUT_OK roles=$($items.Count) version=$resolved buildExecuted=false"
