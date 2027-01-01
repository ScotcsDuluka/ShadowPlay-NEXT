#requires -Version 5.1
# Build-Catalog.ps1 - Build Manager lane for the NEXT Catalog admin tool
# (CEF 128, internal; catalog operator panel for the Ontology repository).
# The tool's source is its own repository outside the Production tree
# (../Production - Private/ShadowPlay-NEXT-Catalog) and keeps its own build
# script; this lane only forwards the compiler mode and the Production root.
# Like the other *Test lanes it deploys nothing: the output stays in the
# tool's own Build-Validation folder. Unlike the DEV-chain lanes it does NOT
# open a version transaction (Invoke-SpnVersionedBuild): an internal tool
# build must neither advance the shared marker nor run the Ro.Build finalizer,
# so the marker is read only and the build carries the current candidate.
param([ValidateSet('Fast','Economy')][string]$Mode='Economy')
$ErrorActionPreference='Stop'
$root=Split-Path -Parent (Split-Path -Parent $PSScriptRoot)
$script=Join-Path (Join-Path $root '..\Production - Private\ShadowPlay-NEXT-Catalog') 'Build-Catalog.ps1'
if(!(Test-Path -LiteralPath $script -PathType Leaf)){throw "NEXT Catalog build script missing: $script"}
& $script -Mode $Mode -ProductionRoot $root
