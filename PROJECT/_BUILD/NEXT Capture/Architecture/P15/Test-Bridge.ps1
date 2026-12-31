# Windows only. Supply the existing P13/P14 synthetic TEST package, never a live build.
[CmdletBinding()]
param(
    [Parameter(Mandatory)][string] $Package,
    [Parameter(Mandatory)][string] $EvidenceDir
)
$ErrorActionPreference = 'Stop'
$project = (Resolve-Path -LiteralPath "$PSScriptRoot/../../../..").Path
$overlay = Join-Path $project 'Overlay On-Screen Control/OSC/NEXT Overlay'
$packageRoot = (Resolve-Path -LiteralPath $Package).Path
if ((Split-Path -Leaf $packageRoot) -cnotlike '*-TEST') { throw 'Use a synthetic package ending in -TEST' }
foreach ($name in 'NEXT Capture.exe','Duluka-Capture-Worker.exe') {
    if (-not (Test-Path -LiteralPath "$packageRoot/NEXT Capture/$name" -PathType Leaf)) {
        throw "Missing TEST executable $name"
    }
}
if (-not $env:SPN_RC) {
    $rc = Get-ChildItem -Path 'C:\Program Files (x86)\Windows Kits\10\bin\*\x64\rc.exe' |
        Sort-Object FullName -Descending | Select-Object -First 1
    if (-not $rc) { throw 'Set SPN_RC to the Windows SDK resource compiler' }
    $env:SPN_RC = $rc.FullName
}
function Build-BridgeHost([string]$Module, [string[]]$Selection) {
    $manifest = Join-Path $Module 'Cargo.toml'
    $options = @('test','--manifest-path',$manifest,'--release','--offline','--locked',
                 '-j','1','--no-run','--message-format=json-render-diagnostics') + $Selection
    $executables = @( & cargo @options | ForEach-Object {
        $message = ConvertFrom-Json -InputObject $_
        if ($message.reason -eq 'compiler-artifact' -and $message.profile.test -and $message.executable) {
            (Get-Item -LiteralPath $message.executable).FullName
        }
    })
    if ($LASTEXITCODE -ne 0 -or $executables.Count -ne 1) { throw "Could not build $Module" }
    return $executables[0]
}
$gateway = Build-BridgeHost "$project/_BUILD/NEXT Container" @('--lib')
$backend = Build-BridgeHost "$overlay/Backend/NEXT Backend" @('--bin','NEXT-Backend')
$helper = Build-BridgeHost "$overlay/NEXT Helper" @('--bin','NEXT-Helper')
$evidence = [IO.Directory]::CreateDirectory($ExecutionContext.SessionState.Path.GetUnresolvedProviderPathFromPSPath($EvidenceDir))
& node "$PSScriptRoot/../../tests/p15/bridge.cjs" $packageRoot $evidence.FullName $gateway $backend $helper
if ($LASTEXITCODE -ne 0) { throw 'P15 bridge acceptance failed' }
