$ErrorActionPreference='Stop'
$root=[IO.Path]::GetFullPath((Join-Path $PSScriptRoot '..\..\..'))
$launcher=Join-Path $root 'PROJECT\_LAUNCHER\Launcher.Cef\ui'
$css=[IO.File]::ReadAllText((Join-Path $launcher 'app.css'))
$tokens=[ordered]@{Background='bg';Panel='panel';Border='border';Green='green';GreenBright='green-bright';White='white';Muted='muted';Text='text'}
$lines=@('internal static class LauncherTheme {')
foreach($key in $tokens.Keys){$pattern='--'+[regex]::Escape($tokens[$key])+':\s*(#[0-9a-fA-F]{6})\s*;';$match=[regex]::Match($css,$pattern);if(!$match.Success){throw "Missing Launcher theme token: $key"};$lines+='    public const string '+$key+' = "'+$match.Groups[1].Value+'";'}
$markers=@(Get-ChildItem -LiteralPath (Join-Path $root 'Build') -File|Where-Object {$_.Name -match '^(\d+\.\d+\.\d+\.\d+)-\[([A-Za-z0-9]+)\]$'})
if($markers.Count -ne 1){throw 'Expected exactly one Build version marker'}
$m=[regex]::Match($markers[0].Name,'^(\d+\.\d+\.\d+\.\d+)-\[([A-Za-z0-9]+)\]$')
$lines+='    public const string Version = "'+$m.Groups[1].Value+'";';$lines+='    public const string Channel = "'+$m.Groups[2].Value+'";';$lines+='}'
$out=Join-Path $root 'Build\Build-Validation\NEXT-Setup-UI-Preview'
[IO.Directory]::CreateDirectory($out)|Out-Null
$theme=Join-Path $out 'LauncherTheme.generated.cs';[IO.File]::WriteAllLines($theme,$lines,[Text.Encoding]::ASCII)
$exe=Join-Path $out 'NEXT Setup UI Preview.exe'
$csc=Join-Path $env:WINDIR 'Microsoft.NET\Framework64\v4.0.30319\csc.exe'
& $csc /nologo /target:winexe /platform:x64 /optimize+ /reference:System.Windows.Forms.dll /reference:System.Drawing.dll ("/win32icon:"+[IO.Path]::GetFullPath((Join-Path $PSScriptRoot '..\setup.ico'))) ("/resource:"+(Join-Path $launcher 'assets\next-welcome-brand.jpg')+',launcher-brand.jpg') ("/out:"+$exe) (Join-Path $PSScriptRoot 'SetupPreview.cs') $theme
if($LASTEXITCODE -ne 0){throw "Preview compiler exit $LASTEXITCODE"}
"Preview built: $exe"