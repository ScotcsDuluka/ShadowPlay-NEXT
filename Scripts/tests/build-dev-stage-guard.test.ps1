# Offline regression: build-dev must NEVER stage the real Production tree
# by default, including Capture mode and -Clean. No build or file writes occur.
$ErrorActionPreference = 'Stop'
$repo = Split-Path -Parent (Split-Path -Parent $PSScriptRoot)
$script = Join-Path $repo 'Scripts\build-dev.ps1'
$checks = @(
    (Join-Path $repo 'Build\NVIDIA ShadowPlay\NVIDIA Adapter\CrossIntegrity\NVIDIA OSC Adapter.dll'),
    (Join-Path $repo 'Build\NVIDIA ShadowPlay\NVIDIA Capture\NvCapture.dll'),
    (Join-Path $repo 'Build\NVIDIA ShadowPlay\Overlay On-Screen Control\NVIDIA NodeAPI\index.js')
)
$before = @($checks | ForEach-Object { (Get-FileHash -LiteralPath $_ -Algorithm SHA256).Hash })
$cases = @(
    @{Label='default';Args=@('-NoBuild');Expected='Refusing implicit Production stage'},
    @{Label='capture-default';Args=@('-NoBuild','-Module','Capture');Expected='Refusing implicit Production stage'},
    @{Label='clean-default';Args=@('-NoBuild','-Clean');Expected='Refusing implicit Production stage'},
    @{Label='misused-allow-flag';Args=@('-NoBuild','-Dest',(Join-Path $repo 'build_test\unused-test-destination'),'-AllowProductionStage');Expected='AllowProductionStage is only valid'},
    @{Label='nested-production-dest';Args=@('-NoBuild','-Dest',(Join-Path $repo 'Build\NVIDIA ShadowPlay\NVIDIA Container\unsafe'));Expected='Refusing implicit Production stage'}
)
foreach ($case in $cases) {
    # PowerShell 5.1 treats stderr from a deliberately failing child as a
    # terminating NativeCommandError under Stop; this is a NEGATIVE test.
    $previousPreference = $ErrorActionPreference
    try {
        $ErrorActionPreference = 'Continue'
        $output = @(& powershell.exe -NoProfile -ExecutionPolicy Bypass -File $script @($case.Args) 2>&1)
        $exitCode = $LASTEXITCODE
    } finally { $ErrorActionPreference = $previousPreference }
    if ($exitCode -eq 0 -or -not (@($output | Where-Object {
        [string]$_ -like ('*' + $case.Expected + '*')
    }).Count -gt 0)) {
        throw "Production Stage guard failed for $($case.Label): exit=$exitCode"
    }
    Write-Output "PASS BUILD_DEV_REJECTS_$($case.Label)"
}
$after = @($checks | ForEach-Object { (Get-FileHash -LiteralPath $_ -Algorithm SHA256).Hash })
for ($i=0; $i -lt $checks.Count; $i++) {
    if ($before[$i] -ne $after[$i]) { throw "Production hash changed during guard test: $($checks[$i])" }
}
Write-Output 'PASS BUILD_DEV_GUARD_PRODUCTION_HASHES_UNCHANGED'
