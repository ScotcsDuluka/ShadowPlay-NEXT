# Task 000020 — DRY-RUN-ONLY verification of the UNAPPLIED P3+P4 patches
# against an isolated %TEMP% copy of src/osc_main.cpp. The real source file,
# the Git index and the working tree are NEVER modified: the script only
# reads, hashes, copies, and applies patches inside its own temp directory.
# Exit codes: 0 pass | 2 environment | 3 source/artifact mismatch | 4 patch failure
$ErrorActionPreference = 'Stop'
$oscDir = Split-Path -Parent $PSScriptRoot
$srcPath = Join-Path $oscDir 'src\osc_main.cpp'
$manifestPath = Join-Path $PSScriptRoot 'p3p4-pack.manifest.json'
$manifest = Get-Content -LiteralPath $manifestPath -Raw | ConvertFrom-Json
function Get-Sha256([string]$Path) {
  (Get-FileHash -LiteralPath $Path -Algorithm SHA256).Hash
}
try { $git = (Get-Command git -ErrorAction Stop).Source } catch {
  Write-Output 'ENV-FAIL: git not found (needed only for the isolated dry-run)'; exit 2
}

# 1. Baseline + artifact integrity (flags ANY drift before integration).
$srcSha = Get-Sha256 $srcPath
if ($srcSha -ne $manifest.baselineSource.sha256) {
  Write-Output "SOURCE-MISMATCH: src/osc_main.cpp sha256 $srcSha != baseline $($manifest.baselineSource.sha256)"
  Write-Output 'Do NOT integrate on this machine; report the sha to Main (task 000020 step 3).'
  exit 3
}
$patchPaths = @()
foreach ($artifact in $manifest.artifacts) {
  $p = Join-Path $oscDir ($artifact.file -replace '^tests/', 'tests\')
  $sha = Get-Sha256 $p
  if ($sha -ne $artifact.sha256) {
    Write-Output "ARTIFACT-MISMATCH: $($artifact.file) sha256 $sha != $($artifact.sha256)"; exit 3
  }
  $patchPaths += $p
}
Write-Output 'INTEGRITY: baseline source + both patches match the manifest.'

# 2. Isolated dry-run: same source snapshot, P3 then P4, temp copy only.
$temp = Join-Path $env:TEMP ('P3P4Verify-' + $PID + '-' + (Get-Random))
New-Item -ItemType Directory -Force -Path (Join-Path $temp 'src') | Out-Null
Copy-Item -LiteralPath $srcPath (Join-Path $temp 'src\osc_main.cpp')
try {
  foreach ($p in $patchPaths) {
    $name = Split-Path -Leaf $p
    Copy-Item -LiteralPath $p (Join-Path $temp $name)
    Push-Location $temp
    try {
      # git writes progress to stderr; relax EAP locally so normal progress
      # lines are not escalated into terminating errors.
      $prevEap = $ErrorActionPreference; $ErrorActionPreference = 'Continue'
      & $git apply --check --verbose $name 2>&1 | ForEach-Object { Write-Output "check[$name]: $_" }
      $checkExit = $LASTEXITCODE
      & $git apply $name 2>&1 | ForEach-Object { Write-Output "apply[$name]: $_" }
      $applyExit = $LASTEXITCODE
      $ErrorActionPreference = $prevEap
      if ($checkExit -ne 0) { Write-Output "PATCH-FAIL: --check $name"; exit 4 }
      if ($applyExit -ne 0) { Write-Output "PATCH-FAIL: apply $name"; exit 4 }
    } finally { Pop-Location }
  }
  $patchedSha = Get-Sha256 (Join-Path $temp 'src\osc_main.cpp')
  if ($patchedSha -ne $manifest.expectedPostBoth.sha256) {
    Write-Output "PATCH-FAIL: combined result sha256 $patchedSha != expected $($manifest.expectedPostBoth.sha256)"; exit 4
  }
  $patched = Get-Content -LiteralPath (Join-Path $temp 'src\osc_main.cpp') -Raw
  $clears = ([regex]::Matches($patched, [regex]::Escape('g_ui_rects.clear()'))).Count
  if ($clears -ne $manifest.expectedPostBoth.g_ui_rects_clear_sites) {
    Write-Output "PATCH-FAIL: clear sites $clears != $($manifest.expectedPostBoth.g_ui_rects_clear_sites)"; exit 4
  }
  Write-Output "DRY-RUN PASS: P3+P4 applied in sequence; final sha256 matches; clear sites = $clears"
} finally {
  Remove-Item -LiteralPath $temp -Recurse -Force -ErrorAction SilentlyContinue
}

# 3. Prove the real source was never touched.
if ((Get-Sha256 $srcPath) -ne $manifest.baselineSource.sha256) {
  Write-Output 'FATAL: real src changed during dry-run (should be impossible)'; exit 4
}
Write-Output 'REAL-SOURCE-UNTOUCHED: verified by hash.'
exit 0
