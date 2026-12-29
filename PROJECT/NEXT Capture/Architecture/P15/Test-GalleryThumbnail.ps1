# Only the nonuniform-first-frame synthetic fixture produced by duluka-media.
[CmdletBinding()]
param(
 [Parameter(Mandatory)][string]$FixtureProvider,
 [Parameter(Mandatory)][string]$SyntheticMp4,
 [Parameter(Mandatory)][string]$EvidenceDir
)
$ErrorActionPreference='Stop'
$exe=(Resolve-Path -LiteralPath $FixtureProvider).Path
$file=(Resolve-Path -LiteralPath $SyntheticMp4).Path
if((Split-Path -Leaf $file) -ne 'recording.mp4'){throw 'Use generated synthetic recording.mp4'}
$out=$ExecutionContext.SessionState.Path.GetUnresolvedProviderPathFromPSPath($EvidenceDir)
if(Test-Path -LiteralPath $out){throw 'Use a new evidence directory'}
New-Item -ItemType Directory -Path $out|Out-Null
$oldTest=$env:NEXT_CAPTURE_GALLERY_TEST;$oldData=$env:SHADOWPLAY_NEXT_DATA
try {
 $env:NEXT_CAPTURE_GALLERY_TEST='1'
 $env:SHADOWPLAY_NEXT_DATA=Join-Path $out 'provider-data'
 New-Item -ItemType Directory -Path $env:SHADOWPLAY_NEXT_DATA|Out-Null
 $req=@(foreach($dim in @(70,128)){@{file=$file;width=$dim;height=$dim}|ConvertTo-Json -Compress})
 $response=@($req | & $exe)
 if($LASTEXITCODE -ne 0){throw 'Native Gallery fixture failed'}
 $response|Set-Content -LiteralPath (Join-Path $out 'provider.jsonl') -Encoding utf8
 Add-Type -AssemblyName System.Drawing
 $i=0
 $results=@($response | Where-Object {$_ -like 'NEXT_GALLERY_RESPONSE:*'} | ForEach-Object {
  $j=$_.Substring('NEXT_GALLERY_RESPONSE:'.Length)|ConvertFrom-Json
  $i++;if(!$j.ok){throw "Native Gallery error: $($j.error)"}
  $bytes=[Convert]::FromBase64String($j.thumbnail.Split(',')[1])
  $ms=[IO.MemoryStream]::new($bytes);$im=[Drawing.Bitmap]::FromStream($ms);$b=[Drawing.Bitmap]::new($im)
  try {
   $w=$b.Width;$h=$b.Height;$dim=@(70,128)[$i-1]
   if($i -gt 2 -or $w -ne $dim -or $h -ne $dim){throw 'thumbnail dimensions mismatch'}
   $colors=[System.Collections.Generic.HashSet[int]]::new()
   for($y=0;$y -lt $h;$y++){for($x=0;$x -lt $w;$x++){[void]$colors.Add($b.GetPixel($x,$y).ToArgb())}}
   $probes=@(for($bit=0;$bit -lt 8;$bit++){$b.GetPixel([int][Math]::Floor(($bit+0.5)*$w/8),[int][Math]::Floor($h/2)).R})
   $pattern=0;$expected=0
   # Provider crops the actual 640x360 synthetic 0x55 bars to 360x360.
   for($bit=0;$bit -lt 8;$bit++){
    if($probes[$bit] -gt 128){$pattern=$pattern -bor (1 -shl $bit)}
    $src=140+($bit+0.5)*360/8;$origBit=[int][Math]::Floor($src*8/640)
    if((0x55 -band (1 -shl $origBit)) -ne 0){$expected=$expected -bor (1 -shl $bit)}
   }
   if($pattern -ne $expected -or $colors.Count -lt 2){throw 'native center crop does not match first frame'}
   [IO.File]::WriteAllBytes((Join-Path $out "thumbnail-$w.png"),$bytes)
   [pscustomobject]@{width=$w;height=$h;colors=$colors.Count;expected=('0x'+$expected.ToString('X2'));observed=('0x'+$pattern.ToString('X2'));probes=$probes}
  }finally{$b.Dispose();$im.Dispose();$ms.Dispose()}
 })
 if($results.Count -ne 2){throw 'missing provider responses'}
 $results|ConvertTo-Json -Depth 4|Set-Content -LiteralPath (Join-Path $out 'proof.json') -Encoding utf8
 $results
}finally{
 $env:NEXT_CAPTURE_GALLERY_TEST=$oldTest;$env:SHADOWPLAY_NEXT_DATA=$oldData
}
