# Run from a separate PowerShell process. This only exercises synthetic NVENC.
param(
    [Parameter(Mandatory)][string]$TargetDir,
    [Parameter(Mandatory)][string]$EvidenceDir,
    [Parameter(Mandatory)][string]$Dumpbin
)
$ErrorActionPreference = "Stop"
$root = (Resolve-Path "$PSScriptRoot/../..").Path
$target = "x86_64-pc-windows-msvc"
$env:CARGO_TARGET_DIR = [IO.Path]::GetFullPath($TargetDir)
$env:RUSTFLAGS = "-Dwarnings -C target-feature=+crt-static"
$bin = Join-Path $env:CARGO_TARGET_DIR "$target/release"
$proof = (New-Item -ItemType Directory -Force -Path $EvidenceDir).FullName
$opts = @("--target",$target,"--release","--offline","--locked")
Set-Location "$root/../Duluka Capture"
cargo build -p duluka-control --features worker @opts
if ($LASTEXITCODE) { throw "Worker build failed" }
Set-Location $root
$events = cargo test --no-run --test standalone --message-format=json @opts
if ($LASTEXITCODE) { throw "Controller build failed" }
$runner = @($events | ForEach-Object { ConvertFrom-Json $_ } | Where-Object { $_.target.name -eq "standalone" -and $_.executable })
if ($runner.Count -ne 1) { throw "Missing standalone runner" }
$imports = foreach ($name in "NEXT-Capture.exe","NEXT-Capture-CLI.exe","Duluka-Capture-Worker.exe") {
    $exe = Join-Path $bin $name
    $lines = & $Dumpbin /dependents $exe
    if ($LASTEXITCODE) { throw "Cannot inspect $name" }
    $dlls = @($lines | ForEach-Object { if ($_ -match "^\s+(\S+\.dll)\s*$") { $Matches[1] } })
    if (!$dlls.Count) { throw "No imports found" }
    [pscustomobject]@{name=$name;sha256=(Get-FileHash $exe).Hash;imports=$dlls}
}
$imports | ConvertTo-Json -Depth 4 | Set-Content "$proof/imports.json" -Encoding utf8
foreach ($dll in $imports.imports) {
    if ($dll -notmatch "^(api-ms-win-[a-z0-9-]+|kernel32|ntdll|advapi32|ole32|oleaut32|combase|user32|mfplat|mfreadwrite|dxgi|d3d11|bcryptprimitives|shell32)\.dll$") { throw "Review dependency $dll" }
}
$env:NEXT_P12_WORKER = Join-Path $bin "Duluka-Capture-Worker.exe"
$env:PATH = "$env:SystemRoot\System32;$env:SystemRoot"
$env:NEXT_P12_PROOF_DIR = $null
Set-Location $proof
& $runner[0].executable p12_ --ignored --nocapture --test-threads=1 | Tee-Object "$proof/synthetic.log"
if ($LASTEXITCODE -or !(Select-String -Path "$proof/synthetic.log" -SimpleMatch "2 passed; 0 failed")) { throw "Portable regression failed" }
