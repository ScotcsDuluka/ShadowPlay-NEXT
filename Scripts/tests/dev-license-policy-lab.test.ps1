# Synthetic contract test only. No actual developer access is granted.
# All keys and identities exist only in memory; no live service or ro.build accessed.
$ErrorActionPreference='Stop'
$worktree=[IO.Path]::GetFullPath((Join-Path $PSScriptRoot '..\..'))
if ($worktree -ne 'A:\ShadowPlay-NEXT\Local-Only\DEV-Signing-LAB-20270102') { throw 'Fixture LAB only' }
$alg=[Security.Cryptography.HashAlgorithmName]::SHA256
function New-LabKey {
    $k=[Security.Cryptography.ECDsa]::Create()
    $k.GenerateKey([Security.Cryptography.ECCurve+NamedCurves]::nistP256)
    return $k
}
function New-LabEnvelope($key,$record) {
    $bytes=[Text.Encoding]::UTF8.GetBytes(($record|ConvertTo-Json -Depth 5 -Compress))
    return [pscustomobject]@{ Bytes=$bytes; Sig=$key.SignData($bytes,$alg) }
}
function Read-LabEnvelope($key,$envelope) {
    if (!$envelope -or !$key.VerifyData([byte[]]$envelope.Bytes,[byte[]]$envelope.Sig,$alg)) { return $null }
    return ([Text.Encoding]::UTF8.GetString($envelope.Bytes)|ConvertFrom-Json)
}
$rootKey=New-LabKey
$issuer1=New-LabKey
$issuer2=New-LabKey
$attacker=New-LabKey
$now=1000
$script:pass=0
function New-LabCatalog($issuer,[int]$rev,[bool]$enabled,[int]$expires=1100) {
    New-LabEnvelope $rootKey ([ordered]@{ kind='DEV-LAB-CATALOG'; rev=$rev; enabled=$enabled; expires=$expires; public=[Convert]::ToBase64String($issuer.ExportSubjectPublicKeyInfo()) })
}
function New-LabLicense($issuer,[string]$account='fixture-tester',[string]$device='fixture-device',[int]$expires=1080) {
    New-LabEnvelope $issuer ([ordered]@{ kind='DEV-LAB-LICENSE'; scope='custom-test'; account=$account; device=$device; expires=$expires })
}
function Test-LabDecision($catalog,$license,[bool]$marker=$true,[bool]$online=$true,[bool]$buildVerified=$true,[string]$environment='DEV-LAB',[int]$minRevision=1,[int]$clock=1000) {
    # Fixed synthetic identities; result is only a test boolean, never a real access token.
    if (!$marker -or !$online -or !$buildVerified -or $environment -ne 'DEV-LAB') { return $false }
    try {
        $c=Read-LabEnvelope $rootKey $catalog
        if (!$c -or $c.kind -ne 'DEV-LAB-CATALOG' -or !$c.enabled -or $c.rev -lt $minRevision -or $c.expires -le $clock) { return $false }
        $verifier=[Security.Cryptography.ECDsa]::Create()
        try {
            $bytesRead=0
            $pub=[Convert]::FromBase64String($c.public)
            $verifier.ImportSubjectPublicKeyInfo($pub,[ref]$bytesRead)
            if ($bytesRead -ne $pub.Length) { return $false }
            $l=Read-LabEnvelope $verifier $license
            return [bool]($l -and $l.kind -eq 'DEV-LAB-LICENSE' -and $l.scope -eq 'custom-test' -and $l.account -eq 'fixture-tester' -and $l.device -eq 'fixture-device' -and $l.expires -gt $clock)
        } finally { $verifier.Dispose() }
    } catch { return $false }
}
function Assert-Lab([bool]$condition,[string]$name) { if (!$condition) {throw "FAIL $name"}; $script:pass++; Write-Output "PASS $name" }
try {
    $c1=New-LabCatalog $issuer1 1 $true
    $l1=New-LabLicense $issuer1
    Assert-Lab (Test-LabDecision $c1 $l1) 'valid signed fixture license accepted in LAB'
    Assert-Lab (!(Test-LabDecision $c1 $null)) 'marker alone rejected'
    Assert-Lab (!(Test-LabDecision $c1 $l1 -marker $false)) 'no request rejected'
    Assert-Lab (!(Test-LabDecision $c1 $l1 -environment 'PRODUCT')) 'DEV license rejected in Product'
    Assert-Lab (!(Test-LabDecision $c1 $l1 -buildVerified $false)) 'build integrity failure still rejected'
    Assert-Lab (!(Test-LabDecision $c1 (New-LabLicense $issuer1 'other-fixture'))) 'wrong account rejected'
    Assert-Lab (!(Test-LabDecision $c1 (New-LabLicense $issuer1 'fixture-tester' 'other-device'))) 'wrong device rejected'
    Assert-Lab (!(Test-LabDecision $c1 $l1 -clock 1081)) 'expired license rejected'
    Assert-Lab (!(Test-LabDecision $c1 $l1 -online $false)) 'offline DEV rejected, normal Product policy untouched'
    $disabled=New-LabCatalog $issuer1 2 $false
    Assert-Lab (!(Test-LabDecision $disabled $l1 -minRevision 2)) 'owner disable revokes LAB privilege'
    Assert-Lab (!(Test-LabDecision $c1 $l1 -minRevision 2)) 'older catalog rollback rejected'
    $rotated=New-LabCatalog $issuer2 3 $true
    Assert-Lab (!(Test-LabDecision $rotated $l1 -minRevision 3)) 'rotated key rejects prior license'
    $l2=New-LabLicense $issuer2
    Assert-Lab (Test-LabDecision $rotated $l2 -minRevision 3) 'root-signed public-key rotation accepted'
    $forged=New-LabEnvelope $attacker ([ordered]@{kind='DEV-LAB-CATALOG';rev=4;enabled=$true;expires=1100;public=[Convert]::ToBase64String($attacker.ExportSubjectPublicKeyInfo())})
    Assert-Lab (!(Test-LabDecision $forged (New-LabLicense $attacker) -minRevision 3)) 'untrusted key replacement rejected'
    Assert-Lab (Test-LabDecision $rotated $l2 -minRevision 3 -clock 1040) 'license reusable for another independently verified test build'
    Write-Output "DEV LICENSE POLICY LAB $script:pass/15 PASS. Synthetic only; no live authorizer or real keys."
} finally { $rootKey.Dispose();$issuer1.Dispose();$issuer2.Dispose();$attacker.Dispose() }