# Read-only active Runtime audit. A hash match is not live-game certification.
$ErrorActionPreference = 'Stop'
$repo = Split-Path -Parent (Split-Path -Parent $PSScriptRoot)
$runtime = [IO.Path]::GetFullPath((Join-Path $repo 'Build\NVIDIA ShadowPlay')).TrimEnd('\')
$configPath = Join-Path $runtime 'NVIDIA Config\nvcontainer.json'
$config = Get-Content -LiteralPath $configPath -Raw | ConvertFrom-Json
$relativeHost = [string]$config.oscAdapter.executable
if ([string]::IsNullOrWhiteSpace($relativeHost)) { throw 'Missing oscAdapter.executable in Runtime config.' }
$activeHost = [IO.Path]::GetFullPath((Join-Path $runtime $relativeHost))
if (-not $activeHost.StartsWith($runtime + '\', [StringComparison]::OrdinalIgnoreCase)) {
    throw 'Configured adapter host escapes Runtime root.'
}
$folder = Split-Path -Parent $activeHost
if (-not (Test-Path -LiteralPath $activeHost -PathType Leaf)) { throw "Configured adapter host missing: $activeHost" }
Write-Output "ACTIVE_ADAPTER_HOST=$activeHost"
$sourceNode = Join-Path $repo 'Project\Overlay On-Screen Control\NVIDIA NodeAPI'
$runtimeNode = Join-Path $runtime 'Overlay On-Screen Control\NVIDIA NodeAPI'
$anselRoot = Join-Path $repo 'Project\NVIDIA Adapter\Ansel Adapter\ReShade Ansel'
$hookRoot = Join-Path $repo 'Project\NVIDIA Adapter\OSC Adapter\Duluka Hook'
$hostSource = Join-Path $repo 'Project\NVIDIA Adapter\OSC Adapter\bin'
$hostFramework = 'net10.0-windows10.0.26100.0'
$hostX64 = Join-Path $hostSource "x64\Release\$hostFramework\win-x64"
$hostX86 = Join-Path $hostSource "x86\Release\$hostFramework\win-x86"
$checks = @(
    @{Name='ACTIVE_ANSEL_X64';Source=(Join-Path $anselRoot 'bin\x64\Release\NVIDIA Ansel Adapter.dll');Target=(Join-Path $folder 'NVIDIA Ansel Adapter.dll')},
    @{Name='ACTIVE_HOOK_X64';Source=(Join-Path $hookRoot 'bin\x64\Release\NVIDIA OSC Adapter Hook.dll');Target=(Join-Path $folder 'NVIDIA OSC Adapter Hook.dll')},
    @{Name='ACTIVE_HOST_EXE_X64';Source=(Join-Path $hostX64 'NVIDIA OSC Adapter.exe');Target=(Join-Path $folder 'NVIDIA OSC Adapter.exe')},
    @{Name='ACTIVE_HOST_DLL_X64';Source=(Join-Path $hostX64 'NVIDIA OSC Adapter.dll');Target=(Join-Path $folder 'NVIDIA OSC Adapter.dll')},
    @{Name='ACTIVE_HOST_EXE_X86';Source=(Join-Path $hostX86 'NVIDIA OSC Adapter.exe');Target=(Join-Path $folder 'x86\NVIDIA OSC Adapter.exe')},
    @{Name='ACTIVE_HOST_DLL_X86';Source=(Join-Path $hostX86 'NVIDIA OSC Adapter.dll');Target=(Join-Path $folder 'x86\NVIDIA OSC Adapter.dll')},
    @{Name='ACTIVE_HOOK_X86';Source=(Join-Path $hookRoot 'bin\Win32\Release\NVIDIA OSC Adapter Hook.dll');Target=(Join-Path $folder 'x86\NVIDIA OSC Adapter Hook.dll')},
    @{Name='NODEAPI_INDEX';Source=(Join-Path $sourceNode 'index.js');Target=(Join-Path $runtimeNode 'index.js')},
    @{Name='NODEAPI_CONTAINER_EVENTS';Source=(Join-Path $sourceNode 'shims\container-events-route.js');Target=(Join-Path $runtimeNode 'shims\container-events-route.js')},
    @{Name='NODEAPI_GAMEFILTER_ROUTE';Source=(Join-Path $sourceNode 'shims\game-filter-route.js');Target=(Join-Path $runtimeNode 'shims\game-filter-route.js')},
    @{Name='NODEAPI_ANSEL_CLIENT';Source=(Join-Path $sourceNode 'shims\ansel-client.js');Target=(Join-Path $runtimeNode 'shims\ansel-client.js')}
)
$stale = [Collections.Generic.List[string]]::new()
foreach ($item in $checks) {
    $sourceExists = Test-Path -LiteralPath $item.Source -PathType Leaf
    $targetExists = Test-Path -LiteralPath $item.Target -PathType Leaf
    if (-not $sourceExists -or -not $targetExists) {
        $stale.Add($item.Name)
        Write-Output "$($item.Name)=MISSING source=$sourceExists runtime=$targetExists"
        continue
    }
    $current = (Get-FileHash -LiteralPath $item.Source -Algorithm SHA256).Hash
    $installed = (Get-FileHash -LiteralPath $item.Target -Algorithm SHA256).Hash
    if ($current -eq $installed) {
        Write-Output "$($item.Name)=MATCH sha=$($current.Substring(0,16))"
    } else {
        $stale.Add($item.Name)
        Write-Output "$($item.Name)=DRIFT source=$($current.Substring(0,16)) active=$($installed.Substring(0,16))"
    }
}
$running = @(Get-CimInstance Win32_Process -ErrorAction Stop | Where-Object {
    $_.ExecutablePath -and [IO.Path]::GetFullPath([string]$_.ExecutablePath).StartsWith($runtime + '\', [StringComparison]::OrdinalIgnoreCase)
})
Write-Output "ACTIVE_PRODUCT_PROCESS_COUNT=$($running.Count)"
Write-Output "ACTIVE_SOURCE_SYNC_MATCH=$($checks.Count-$stale.Count)/$($checks.Count)"
if ($stale.Count -gt 0) {
    Write-Output "ACTIVE_RUNTIME_SYNC=NO_GO stale=$($stale -join ',')"
    exit 2
}
Write-Output 'ACTIVE_RUNTIME_SYNC=MATCH_ONLY (not a real-game or Production GO certification)'
exit 0
