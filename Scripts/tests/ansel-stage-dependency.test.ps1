# Static deployed dependency gate for the source index.js; no server is launched.
$ErrorActionPreference = 'Stop'
$repo = Split-Path -Parent (Split-Path -Parent $PSScriptRoot)
$src = Join-Path $repo 'Project\_BUILD\Overlay On-Screen Control\NEXT ShadowPlay'
$runtime = Join-Path $repo 'Build\NVIDIA ShadowPlay\Overlay On-Screen Control\NEXT ShadowPlay'
$manifest = Get-Content -LiteralPath (Join-Path $repo 'Scripts\build-ansel.ps1') -Raw
$index = Get-Content -LiteralPath (Join-Path $src 'index.js') -Raw
$pattern = [regex]'require\s*\(\s*[''"](\.[^''"]+)[''"]\s*\)'
$checked = 0
$stageNeeded = 0
foreach ($line in ($index -split '\r?\n')) {
    if ($line.TrimStart().StartsWith('//')) { continue }
    foreach ($hit in $pattern.Matches($line)) {
        $request = $hit.Groups[1].Value
        $checked++
        $sourceBase = [IO.Path]::GetFullPath((Join-Path $src $request))
        $runtimeBase = [IO.Path]::GetFullPath((Join-Path $runtime $request))
        $sourceCandidates = @($sourceBase, ($sourceBase + '.js'), ($sourceBase + '.json'), (Join-Path $sourceBase 'index.js'))
        $runtimeCandidates = @($runtimeBase, ($runtimeBase + '.js'), ($runtimeBase + '.json'), (Join-Path $runtimeBase 'index.js'))
        $sourceResolved = @($sourceCandidates | Where-Object { Test-Path -LiteralPath $_ -PathType Leaf } | Select-Object -First 1)
        $runtimeResolved = @($runtimeCandidates | Where-Object { Test-Path -LiteralPath $_ -PathType Leaf } | Select-Object -First 1)
        if ($runtimeResolved.Count -gt 0) { continue }
        if ($sourceResolved.Count -eq 0) { throw "index.js require unresolved in Source: $request" }
        $filename = [IO.Path]::GetFileName($sourceResolved[0])
        if (-not $manifest.Contains("'$filename'")) {
            throw "Staged index.js needs $request but the deploy manifest omits $filename"
        }
        $stageNeeded++
    }
}
if ($checked -lt 1) { throw 'No index.js require() calls detected.' }
Write-Output "PASS NodeAPI index.js local dependency closure: requires=$checked missingButStaged=$stageNeeded"

# A changed Ansel UI module cannot be shipped with the previous manifest's
# pinned SHA. This is a deploy dependency, not a JavaScript require() edge.
$manifestEntries = @($manifest -split '\r?\n' | Where-Object {
    $_ -match '^\s*\$files\s*\+=.*module-manifest\.json.*Relative'
})
if ($manifestEntries.Count -ne 1) {
    throw 'GameFilter UI release must stage osc/Module/module-manifest.json exactly once.'
}
$moduleManifest = Get-Content -LiteralPath (Join-Path $src 'osc\Module\module-manifest.json') -Raw | ConvertFrom-Json
$anselEntries = @($moduleManifest.assets | Where-Object {
    $_.module -eq '/Module/GameFilter/Ansel/ansel-game-filter.js'
})
if ($anselEntries.Count -ne 1) { throw 'Missing/duplicate GameFilter asset entry in module-manifest.json.' }
$actualHash = (Get-FileHash -LiteralPath (Join-Path $src 'osc\Module\GameFilter\Ansel\ansel-game-filter.js') -Algorithm SHA256).Hash
if ($actualHash -ine [string]$anselEntries[0].sha256) {
    throw 'GameFilter JS changed without regenerating module-manifest.json SHA-256.'
}
Write-Output 'PASS GameFilter JS + pinned Module manifest are one release dependency'
