# DEV-LAB-ONLY postbuild inventory finalizer.
# Not the Product ro.build format, no Loader integration, no persistent key or entitlement grant.
function Invoke-SpnDevLabFinalizer {
    param([Parameter(Mandatory)][string]$SyntheticBuildRoot)
    $ErrorActionPreference = 'Stop'
    $worktree = [IO.Path]::GetFullPath((Join-Path $PSScriptRoot '..\..'))
    $root = [IO.Path]::GetFullPath($SyntheticBuildRoot)
    if ($worktree -ne 'A:\ShadowPlay-NEXT\Local-Only\DEV-Signing-LAB-20270102' -or
        !$root.StartsWith($worktree + '\postbuild-fixture-', [StringComparison]::OrdinalIgnoreCase)) { throw 'LAB synthetic root required' }
    $r = Get-Item -LiteralPath $root -Force
    if ($r.Attributes -band [IO.FileAttributes]::ReparsePoint) { throw 'Unexpected reparse point' }
    $payload = Join-Path $root 'synthetic-output'
    $out = Get-Item -LiteralPath $payload -Force
    if ($out.Attributes -band [IO.FileAttributes]::ReparsePoint) { throw 'Unexpected reparse point' }
    $files = @(Get-ChildItem -LiteralPath $payload -Force)
    if ($files.Count -ne 758 -or @($files | Where-Object { $_.PSIsContainer -or $_.Name -notmatch '^synthetic-\d{4}\.txt$' -or ($_.Attributes -band [IO.FileAttributes]::ReparsePoint) }).Count) { throw 'Only complete synthetic inventory permitted' }
    $records = @($files | Sort-Object Name | ForEach-Object {
        [ordered]@{ name = $_.Name; bytes = $_.Length; sha256 = (Get-FileHash -LiteralPath $_.FullName -Algorithm SHA256).Hash }
    })
    $manifest = [ordered]@{ schema='DEV-LAB-ONLY'; files=$records }
    $bytes=[Text.Encoding]::UTF8.GetBytes(($manifest|ConvertTo-Json -Depth 4 -Compress))
    $key=[Security.Cryptography.ECDsa]::Create()
    try {
        $key.GenerateKey([Security.Cryptography.ECCurve+NamedCurves]::nistP256)
        $alg=[Security.Cryptography.HashAlgorithmName]::SHA256
        $signature=$key.SignData($bytes,$alg)
        if (!$key.VerifyData($bytes,$signature,$alg)) { throw 'LAB signature verification failed' }
        foreach($record in $records) {
            $file=Join-Path $payload $record.name
            if ((Get-FileHash -LiteralPath $file -Algorithm SHA256).Hash -ne $record.sha256) { throw 'Changed during LAB finalization' }
        }
        [pscustomobject]@{ Profile='DEV-LAB-ONLY'; Files=$records.Count; Verified=$true }
    } finally { $key.Dispose() }
}