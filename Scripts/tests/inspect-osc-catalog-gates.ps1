# Read-only metadata audit of local ApplicationOntology against Container's
# strict renderer + SHA-256 identity release gates. No process enumeration/injection.
$ErrorActionPreference = 'Stop'
$repo = Split-Path -Parent (Split-Path -Parent $PSScriptRoot)
$runtime = Join-Path $repo 'Build\NVIDIA ShadowPlay'
$catalogPath = Join-Path $runtime 'NVIDIA Config\application-ontology-catalog.json'
$configPath = Join-Path $runtime 'NVIDIA Config\nvcontainer.json'
$catalog = Get-Content -LiteralPath $catalogPath -Raw | ConvertFrom-Json
$config = Get-Content -LiteralPath $configPath -Raw | ConvertFrom-Json
if ([string]::IsNullOrWhiteSpace($catalog.catalogVersion) -or @($catalog.entries).Count -eq 0) {
    throw 'Missing or invalid local ontology catalog.'
}
if ($null -eq $config.oscAdapter -or $config.mode -ne 'ours') {
    throw 'Not the expected owned runtime configuration.'
}
$override = $config.oscAdapter.allowUnverifiedIdentity -eq $true
$rows = @()
foreach ($entry in @($catalog.entries)) {
    $apis = @($entry.renderApis)
    $family = if ($apis.Count -eq 1 -and $apis[0] -in @('d3d11','d3d9')) {
        [string]$apis[0]
    } else { '' }
    $reason = if ($apis.Count -eq 0) { 'catalog-renderer-unconfirmed' }
        elseif ($apis.Count -gt 1) { 'catalog-multiple-renderers' }
        elseif (-not $family) { 'catalog-unsupported-renderer' }
        else { 'renderer-metadata-eligible' }
    $hasPinnedSha = @($entry.sha256).Count -gt 0
    $identity = if ($hasPinnedSha) { 'digest-pinned-but-process-unverified' }
        elseif ($override) { 'development-name-only-override' }
        else { 'no-pinned-sha256' }
    $rows += [pscustomobject]@{
        GameId = [string]$entry.gameId
        RenderApis = if ($apis.Count) { $apis -join ',' } else { '(none)' }
        CatalogRenderer = $reason
        ShaIdentity = $identity
        MetadataCandidate = [bool]($family -and ($hasPinnedSha -or $override))
    }
}
$valid = @($rows | Where-Object { $_.MetadataCandidate })
Write-Output "CATALOG_VERSION=$($catalog.catalogVersion) entries=$($rows.Count)"
Write-Output "STRICT_RELEASE_IDENTITY_SHA256=$(-not $override)"
Write-Output "RENDERER_ONLY_CANDIDATES=$(@($rows | Where-Object { $_.CatalogRenderer -eq 'renderer-metadata-eligible' }).Count)"
Write-Output "METADATA_CANDIDATES_NOT_LIVE_VERIFIED=$($valid.Count)"
$rows | Sort-Object GameId | Format-Table GameId,RenderApis,CatalogRenderer,ShaIdentity,MetadataCandidate -AutoSize
foreach ($id in @('valve.counter-strike-2','hoyoverse.genshin-impact')) {
    $match = @($rows | Where-Object { $_.GameId -eq $id })
    if ($match.Count -ne 1) { throw "Expected game catalog entry missing/duplicate: $id" }
    Write-Output "BLOCK_REASON game=$id renderer=$($match[0].CatalogRenderer) identity=$($match[0].ShaIdentity)"
}
Write-Output 'CATALOG_AUDIT_READ_ONLY=true catalog-provenance-not-a-live-renderer-measurement'
