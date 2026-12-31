#requires -Version 5.1
function Get-SpnVersion([string]$Directory) {
    $markers = @(Get-ChildItem -LiteralPath $Directory -File -Force | Where-Object Name -Match '^\d+\.\d+\.\d+\.\d+-\[[A-Za-z0-9][A-Za-z0-9_-]*\]$')
    if ($markers.Count -ne 1) { throw "Expected exactly one version marker; found $($markers.Count)" }
    $name = $markers[0].Name
    if ($name -notmatch '^(\d+)\.(\d+)\.(\d+)\.(\d+)-\[([A-Za-z0-9][A-Za-z0-9_-]*)\]$') { throw 'Invalid marker' }
    $v = @([int]$Matches[1],[int]$Matches[2],[int]$Matches[3],[int]$Matches[4])
    $tag = $Matches[5]
    foreach ($n in $v) { if ($n -lt 0 -or $n -gt 65535) { throw 'Version component outside Windows file version range' } }
    if ($v[2] -ge 65535) { throw 'Build component exhausted' }
    $next = @($v[0],$v[1],($v[2]+1),$v[3])
    [pscustomobject]@{ Marker=$name; Version=($v -join '.'); Tag=$tag; NextVersion=($next -join '.'); NextMarker=('{0}-[{1}]' -f ($next -join '.'),$tag); ProductFolder=('{0} [{1}]' -f ($v -join '.'),$tag) }
}

