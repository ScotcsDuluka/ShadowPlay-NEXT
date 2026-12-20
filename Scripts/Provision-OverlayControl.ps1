[CmdletBinding()]
param([string]$Root,[switch]$RequireCurrentClient)
# Idempotent provisioning of the overlay control pipe: the interactive user's
# SID for the pipe ACL (Control.AllowedClientSid) and the shared token the
# service forwards to NodeAPI (OverlayControl.token). Existing valid values are
# kept. Both files live in the shared data folder (ProgramData), where the
# service (LOCAL SERVICE) and the desktop user both reach them; the default ACLs
# there let the service read what this script writes. The NEXT Container service
# reads both once at start; this script never restarts or stops it.
$ErrorActionPreference = 'Stop'
$repo = Split-Path -Parent $PSScriptRoot
if ([string]::IsNullOrWhiteSpace($Root)) { $Root = Join-Path $repo 'Build\Build-DEV' }
if (-not (Test-Path -LiteralPath $Root -PathType Container)) { throw "Root folder missing: $Root" }

# The data folder is named after the tree that is provisioned, by the rule every
# module follows (NEXT Container core/paths.rs, launcher_util.cpp, OscDataPaths.h,
# shims/data-paths.js): Product layouts use the plain folder, a ...-TEST tree gets
# " TEST", every other tree " DEV". SHADOWPLAY_NEXT_DATA sandboxes the root.
function Get-DataFolder([string]$Tree) {
    $name = Split-Path -Leaf $Tree
    $product = $name -ieq 'ShadowPlay NEXT'
    $space = $name.IndexOf(' ')
    if (-not $product -and $space -gt 0) {
        $version = $name.Substring(0, $space); $tag = $name.Substring($space + 1)
        $parts = $version.Split('.')
        $numbers = $parts.Count -eq 4 -and @($parts | Where-Object { $_ -notmatch '^\d+$' }).Count -eq 0
        $product = $numbers -and $tag.Length -gt 2 -and $tag.StartsWith('[') -and $tag.EndsWith(']')
    }
    if ($product) { return 'ShadowPlay NEXT' }
    if ($name.EndsWith('-TEST')) { return 'ShadowPlay NEXT TEST' }
    return 'ShadowPlay NEXT DEV'
}
$programData = if ($env:SHADOWPLAY_NEXT_DATA) { Join-Path $env:SHADOWPLAY_NEXT_DATA 'ProgramData' } else { $env:ProgramData }
$configDir = Join-Path $programData (Get-DataFolder $Root)
$configPath = Join-Path $configDir 'Container.config.json'
$tokenPath = Join-Path $configDir 'OverlayControl.token'
$service = 'NEXT Container'

$sid = [Security.Principal.WindowsIdentity]::GetCurrent().User.Value
# The pipe grants access to one explicit local account: S-1-5-21 plus four sub-authorities.
if ($sid -notmatch '^S-1-5-21-(\d+-){3}\d+$') { throw "Current account is not a local profile SID the pipe can grant: $sid" }

$changed = $false
$report = @()
if (-not (Test-Path -LiteralPath $configDir)) { New-Item -ItemType Directory -Path $configDir | Out-Null }
if (Test-Path -LiteralPath $configPath) {
    try { $config = [IO.File]::ReadAllText($configPath) | ConvertFrom-Json }
    catch { throw "Container.config.json is not valid JSON: $configPath" }
} else { $config = [pscustomobject]@{} }

$current = $null
if ($config.PSObject.Properties['Control'] -and $config.Control) {
    $property = $config.Control.PSObject.Properties['AllowedClientSid']
    if ($property) { $current = [string]$property.Value }
}
if ([string]::IsNullOrEmpty($current)) {
    if (-not $config.PSObject.Properties['Control'] -or -not $config.Control) {
        $config | Add-Member -NotePropertyName Control -NotePropertyValue ([pscustomobject]@{})
    }
    $config.Control | Add-Member -NotePropertyName AllowedClientSid -NotePropertyValue $sid -Force
    Copy-Item -LiteralPath $configPath -Destination ($configPath + '.provision-backup') -Force -ErrorAction SilentlyContinue
    [IO.File]::WriteAllText($configPath + '.tmp', ($config | ConvertTo-Json -Depth 10), [Text.UTF8Encoding]::new($false))
    Move-Item -LiteralPath ($configPath + '.tmp') -Destination $configPath -Force
    $changed = $true
    $report += "SID: set $sid"
} elseif ($current -eq $sid) {
    $report += "SID: kept $sid"
} else {
    if ($RequireCurrentClient) { throw "Overlay control is already assigned to another account. Nothing was replaced." }
    # Another account is already granted; replacing it is an owner decision.
    $report += "SID: kept $current (differs from the current account $sid; not replaced)"
}

$valid = $false
if (Test-Path -LiteralPath $tokenPath -PathType Leaf) {
    try { $valid = ([IO.File]::ReadAllText($tokenPath)).Trim() -match '^[0-9a-f]{64}$' } catch { $valid = $false }
}
if (-not $valid) {
    $bytes = New-Object byte[] 32
    $rng = [Security.Cryptography.RandomNumberGenerator]::Create()
    try { $rng.GetBytes($bytes) } finally { $rng.Dispose() }
    # ASCII, no BOM, no line end: the service and NodeAPI compare the exact 64 characters.
    [IO.File]::WriteAllText($tokenPath, (-join ($bytes | ForEach-Object { $_.ToString('x2') })), [Text.Encoding]::ASCII)
    $changed = $true
    $report += 'token: generated'
} else { $report += 'token: kept' }

$report | ForEach-Object { Write-Output $_ }
Write-Output "folder: $configDir"
if (-not $changed) {
    Write-Output 'UNCHANGED: already provisioned.'
} elseif ((Get-Service -Name $service -ErrorAction SilentlyContinue).Status -eq 'Running') {
    Write-Output "CHANGED: restart the '$service' service to apply (not done by this script)."
} else {
    Write-Output "CHANGED: applies at the next '$service' service start."
}
