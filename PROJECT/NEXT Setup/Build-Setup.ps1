param([string]$Zip,[string]$Output)
$ErrorActionPreference='Stop'
if(!$Zip){$Zip=Join-Path $PSScriptRoot '..\..\Build\Build-DEV.zip'}
if(!$Output){$Output=Join-Path $PSScriptRoot '..\..\Build\NEXTPackageCBT1.exe'}
$Zip=(Resolve-Path -LiteralPath $Zip).Path
$Output=[IO.Path]::GetFullPath($Output)
Add-Type -AssemblyName System.IO.Compression.FileSystem
$archive=[IO.Compression.ZipFile]::OpenRead($Zip)
try{$count=$archive.Entries.Count}finally{$archive.Dispose()}
$hash=(Get-FileHash -LiteralPath $Zip).Hash
$stage=Join-Path $env:TEMP ("NEXT-Setup-Build-"+[Guid]::NewGuid().ToString("N"))
New-Item -ItemType Directory -Path $stage|Out-Null
$metadata=Join-Path $stage 'Package.cs'
"internal static class Package { public const string Hash = `"$hash`"; public const int Count = $count; }" | Set-Content -LiteralPath $metadata -Encoding ASCII
$csc=Join-Path $env:WINDIR 'Microsoft.NET\Framework64\v4.0.30319\csc.exe'
& $csc /nologo /target:winexe /platform:x64 /optimize+ /reference:System.Windows.Forms.dll /reference:System.Drawing.dll /reference:System.Management.dll /reference:System.ServiceProcess.dll /reference:System.IO.Compression.dll /reference:Microsoft.CSharp.dll "/win32icon:$PSScriptRoot\setup.ico" "/resource:$Zip,payload.zip" "/out:$Output" "$PSScriptRoot\Setup.cs" $metadata
if($LASTEXITCODE -ne 0){throw "Setup compiler exit $LASTEXITCODE"}
Get-Item -LiteralPath $Output|Select FullName,Length

