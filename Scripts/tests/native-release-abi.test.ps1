# Static PE, export and vendor-ReShade compatibility; no runtime writes or DLL loading.
$ErrorActionPreference = 'Stop'
$repo = Split-Path -Parent (Split-Path -Parent $PSScriptRoot)
$vswhere = 'C:\Program Files (x86)\Microsoft Visual Studio\Installer\vswhere.exe'
$vs = & $vswhere -latest -products * -requires Microsoft.VisualStudio.Component.VC.Tools.x86.x64 -property installationPath
if (-not $vs) { throw 'VS C++ tooling unavailable.' }
$dumpbin = $null
foreach ($v in @(Get-ChildItem -LiteralPath (Join-Path $vs 'VC\Tools\MSVC') -Directory | Sort-Object Name -Descending)) {
    $candidate = Join-Path $v.FullName 'bin\Hostx64\x64\dumpbin.exe'
    if (Test-Path -LiteralPath $candidate) { $dumpbin = $candidate; break }
}
if (-not $dumpbin) { throw 'dumpbin.exe unavailable.' }
function PathOf([string]$relative) {
    $p = Join-Path $repo $relative
    if (-not (Test-Path -LiteralPath $p -PathType Leaf)) { throw "Binary missing: $relative" }
    return $p
}
function Machine([string]$path) {
    $stream = [IO.File]::OpenRead($path)
    $reader = [IO.BinaryReader]::new($stream)
    try {
        if ($reader.ReadUInt16() -ne 0x5A4D) { throw "Not PE: $path" }
        $stream.Position = 0x3c
        $offset = $reader.ReadInt32()
        if ($offset -lt 64 -or $offset -gt ($stream.Length - 6)) { throw "Bad PE offset: $path" }
        $stream.Position = $offset
        if ($reader.ReadUInt32() -ne 0x4550) { throw "Bad PE magic: $path" }
        $arch = $reader.ReadUInt16()
        if ($arch -eq 0x8664) { return 'x64' }
        if ($arch -eq 0x14c) { return 'x86' }
        throw "Unexpected machine: $arch in $path"
    } finally { $reader.Dispose() }
}
function Exports([string]$path) {
    $lines = @(& $dumpbin /exports $path 2>&1)
    if ($LASTEXITCODE -ne 0) { throw "dumpbin failed: $path" }
    $names = [Collections.Generic.HashSet[string]]::new([StringComparer]::Ordinal)
    foreach ($line in $lines) {
        $match = [regex]::Match([string]$line, '^\s*\d+\s+[0-9A-Fa-f]+\s+[0-9A-Fa-f]+\s+(\S+)')
        if ($match.Success) { $null = $names.Add($match.Groups[1].Value) }
    }
    if ($names.Count -eq 0) { throw "No named exports: $path" }
    return ,$names
}
function ExpectArch([string]$label, [string]$relative, [string]$expected) {
    $actual = Machine (PathOf $relative)
    if ($actual -ne $expected) { throw "BAD ARCH $label expected=$expected actual=$actual" }
    Write-Output "PASS ARCH $label $actual"
}
function RetainedExports([string]$label, [string]$src, [string]$dst, [string]$arch) {
    $sp = PathOf $src; $dp = PathOf $dst
    if ((Machine $sp) -ne $arch -or (Machine $dp) -ne $arch) { throw "Arch mismatch $label" }
    $new = Exports $sp; $old = Exports $dp
    $missing = @($old | Where-Object { -not $new.Contains($_) })
    if ($missing.Count -gt 0) { throw "Removed named exports from $label : $($missing -join ', ')" }
    Write-Output "PASS EXPORTS $label source=$($new.Count) runtime=$($old.Count) added=$($new.Count-$old.Count)"
}
$project = 'Project\NVIDIA Adapter'
$runtime = 'Build\NVIDIA ShadowPlay\NVIDIA Adapter\CrossIntegrity'
$hook = "$project\OSC Adapter\Duluka Hook\bin"
RetainedExports 'Ansel x64' "$project\Ansel Adapter\ReShade Ansel\bin\x64\Release\NVIDIA Ansel Adapter.dll" "$runtime\NVIDIA Ansel Adapter.dll" 'x64'
RetainedExports 'Hook x64' "$hook\x64\Release\NVIDIA OSC Adapter Hook.dll" "$runtime\NVIDIA OSC Adapter Hook.dll" 'x64'
RetainedExports 'Hook x86' "$hook\Win32\Release\NVIDIA OSC Adapter Hook.dll" "$runtime\x86\NVIDIA OSC Adapter Hook.dll" 'x86'
$tfm = 'net10.0-windows10.0.26100.0'
$hostBuildRoot = "$project\OSC Adapter\bin"
foreach ($arch in @('x64','x86')) {
    $rid = if ($arch -eq 'x64') { 'win-x64' } else { 'win-x86' }
    $oldFolder = if ($arch -eq 'x64') { $runtime } else { "$runtime\x86" }
    $newFolder = "$hostBuildRoot\$arch\Release\$tfm\$rid"
    foreach ($filename in @('NVIDIA OSC Adapter.exe','NVIDIA OSC Adapter.dll')) {
        ExpectArch "source $arch $filename" "$newFolder\$filename" $arch
        ExpectArch "runtime $arch $filename" "$oldFolder\$filename" $arch
    }
    $bytes = [IO.File]::ReadAllBytes((PathOf "$newFolder\NVIDIA OSC Adapter.dll"))
    if (-not ([Text.Encoding]::UTF8.GetString($bytes).Contains('--render-api'))) {
        throw "Host CLI marker absent for $arch"
    }
    Write-Output "PASS HOST_CLI $arch"
}
foreach ($data in @(@{Name='ReShade32.dll';Arch='x86'},@{Name='ReShade64.dll';Arch='x64'})) {
    $p = PathOf "Build\Dx9Validation\ReShade\$($data.Name)"
    if ((Machine $p) -ne $data.Arch) { throw "Vendor ReShade arch mismatch: $($data.Name)" }
    $names = Exports $p
    foreach ($required in @('ReShadeRegisterAddon','ReShadeGetImGuiFunctionTable','ReShadeRegisterEvent','Direct3DCreate9','Direct3DCreate9Ex')) {
        if (-not $names.Contains($required)) { throw "Vendor ReShade missing $required in $($data.Name)" }
    }
    Write-Output "PASS VENDOR RESHADE $($data.Name) addon exports"
}
Write-Output 'PASS NATIVE ABI SURFACE: named exports/PE machines/host CLI/vendor add-on gate. Live compatibility NOT certified.'
