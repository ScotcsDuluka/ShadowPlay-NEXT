
#requires -Version 5.1
# Dot-source. ONE resolver for the CBT1 build-path map; scripts must not
# hardcode Build\...\Build-DEV locations. The map location itself is the only
# literal path (Test-CBT1Layout.ps1 asserts the manifest is its own
# configurationRoot, and that no consumer still carries a stale path).
function Get-Cbt1BuildPaths([string]$Root) {
    $root = [IO.Path]::GetFullPath($Root).TrimEnd('\')
    $relative = 'Build/Build-DEV/Config-Build/Build-DEV/build-paths.json'
    $manifest = Join-Path $root ($relative.Replace('/', '\'))
    if (-not (Test-Path -LiteralPath $manifest -PathType Leaf)) {
        throw "CBT1 build-path map missing: $manifest"
    }
    $c = Get-Content -LiteralPath $manifest -Raw -Encoding UTF8 | ConvertFrom-Json
    if ($c.profile -cne 'CBT1' -or $c.schemaVersion -ne 1) { throw 'Unexpected build-path map version or profile' }
    function Resolve([string]$path) {
        if ([string]::IsNullOrWhiteSpace($path) -or [IO.Path]::IsPathRooted($path) -or $path -match '(^|[\\/])\.\.([\\/]|$)') {
            throw "Unsafe relative path: $path"
        }
        return [IO.Path]::GetFullPath((Join-Path $root $path))
    }
    $map = @{ configurationRoot = (Resolve $c.paths.configurationRoot) }
    if ((Split-Path -Parent $manifest) -ine $map.configurationRoot) {
        throw 'Build-path map directory must be its own configurationRoot'
    }
    foreach ($k in 'versionTemplate', 'msbuildStampProps', 'nativeCppTargets', 'versionMarker', 'layoutDefinition') {
        $map[$k] = Resolve $c.paths.$k
        if (-not (Test-Path -LiteralPath $map[$k] -PathType Leaf)) { throw "CBT1 build-path map target missing: $k" }
    }
    $map.manifest = $manifest
    $map.contract = $c
    return $map
}
