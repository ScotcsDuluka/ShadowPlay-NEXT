# DEV-LAB ONLY. Synthetic files and an ephemeral key; never authorizes Product or CBT1.
# No product key, installed binary, live service or actual ro.build is read or written.
$ErrorActionPreference = 'Stop'
$worktree = [IO.Path]::GetFullPath((Join-Path $PSScriptRoot '..\..'))
if ($worktree -ne 'A:\ShadowPlay-NEXT\Local-Only\DEV-Signing-LAB-20270102') { throw 'LAB worktree only' }
$fixture = Join-Path $worktree ('fixture-' + [guid]::NewGuid().ToString('N'))
[IO.Directory]::CreateDirectory($fixture) | Out-Null
$key = [Security.Cryptography.ECDsa]::Create()
$key.GenerateKey([Security.Cryptography.ECCurve+NamedCurves]::nistP256)
$sha = [Security.Cryptography.HashAlgorithmName]::SHA256
$pass = 0
function Assert-Lab([bool]$ok, [string]$name) {
    if (!$ok) { throw "FAIL $name" }
    $script:pass++
    Write-Output "PASS $name"
}
function Get-LabInventory {
    $items = @(Get-ChildItem -LiteralPath $fixture -File -Force | Sort-Object Name | ForEach-Object {
        if ($_.Attributes -band [IO.FileAttributes]::ReparsePoint) { throw 'Unexpected reparse point' }
        [ordered]@{ name = $_.Name; bytes = $_.Length; sha256 = (Get-FileHash -LiteralPath $_.FullName -Algorithm SHA256).Hash.ToLowerInvariant() }
    })
    return [Text.Encoding]::UTF8.GetBytes(([ordered]@{ profile = 'DEV-LAB-ONLY'; schema = 'synthetic-inventory-lab-v1'; files = $items } | ConvertTo-Json -Depth 4 -Compress))
}
function Test-LabState([byte[]]$manifest, [byte[]]$signature) {
    if (!$key.VerifyData($manifest, $signature, $sha)) { return $false }
    return [Convert]::ToBase64String($manifest) -eq [Convert]::ToBase64String((Get-LabInventory))
}
try {
    foreach ($i in 1..758) {
        [IO.File]::WriteAllText((Join-Path $fixture ('fixture-{0:D4}.txt' -f $i)), "synthetic fixture $i")
    }
    $manifest = Get-LabInventory
    $signature = $key.SignData($manifest, $sha)
    Assert-Lab (@((([Text.Encoding]::UTF8.GetString($manifest) | ConvertFrom-Json).files)).Count -eq 758) 'inventory covers all 758 synthetic files'
    Assert-Lab (Test-LabState $manifest $signature) 'signed full inventory accepted by LAB verifier'
    $otherKey = [Security.Cryptography.ECDsa]::Create()
    try {
        $otherKey.GenerateKey([Security.Cryptography.ECCurve+NamedCurves]::nistP256)
        Assert-Lab (!$otherKey.VerifyData($manifest, $signature, $sha)) 'separate trust root rejects LAB signature'
    } finally { $otherKey.Dispose() }
    $tamper = [byte[]]$manifest.Clone(); $tamper[0] = $tamper[0] -bxor 1
    Assert-Lab (!$key.VerifyData($tamper, $signature, $sha)) 'modified manifest signature rejected'
    $file = Join-Path $fixture 'fixture-0001.txt'
    [IO.File]::WriteAllText($file, 'changed synthetic fixture')
    Assert-Lab (!(Test-LabState $manifest $signature)) 'modified file rejected'
    [IO.File]::WriteAllText($file, 'synthetic fixture 1')
    [IO.File]::Delete($file)
    Assert-Lab (!(Test-LabState $manifest $signature)) 'missing file rejected'
    [IO.File]::WriteAllText($file, 'synthetic fixture 1')
    $extra = Join-Path $fixture 'extra.txt'; [IO.File]::WriteAllText($extra, 'test')
    Assert-Lab (!(Test-LabState $manifest $signature)) 'extra file rejected'
    [IO.File]::Delete($extra)
    [IO.File]::WriteAllText($file, 'synthetic next build')
    $next = Get-LabInventory; $nextSignature = $key.SignData($next, $sha)
    Assert-Lab (Test-LabState $next $nextSignature) 'new inventory signed after synthetic rebuild'
    Write-Output "DEV-LAB $pass/8 PASS. Not Product authentication. No actual ro.build produced."
} finally {
    if ($null -ne $key) { $key.Dispose() }
    # Remove synthetic fixtures only; never touch a live build root.
    $resolved = [IO.Path]::GetFullPath($fixture)
    if ($resolved.StartsWith($worktree + '\fixture-', [StringComparison]::OrdinalIgnoreCase) -and (Test-Path -LiteralPath $resolved)) {
        Remove-Item -LiteralPath $resolved -Recurse -Force
    }
}