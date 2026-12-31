# Resolve the physical DEV output while retaining the repo-relative compatibility path.
# Runtime binaries must be launched from the returned ordinary directory, never a junction.
function Get-SpnDevOutputRoot {
    param([Parameter(Mandatory)][string]$BuildRoot)
    $legacy=[IO.Path]::GetFullPath((Join-Path $BuildRoot 'Build-DEV'))
    if(-not (Test-Path -LiteralPath $legacy -PathType Container)){return $legacy}
    $entry=Get-Item -LiteralPath $legacy -Force
    if(-not ($entry.Attributes -band [IO.FileAttributes]::ReparsePoint)){return $entry.FullName}
    if($entry.LinkType -ne 'Junction' -or @($entry.Target).Count -ne 1){throw 'Unexpected DEV output link type'}
    $destination=[string](@($entry.Target)[0])
    if(-not [IO.Path]::IsPathRooted($destination)){throw 'DEV junction target must be absolute'}
    $destination=[IO.Path]::GetFullPath($destination)
    $real=Get-Item -LiteralPath $destination -Force
    if(-not $real.PSIsContainer -or ($real.Attributes -band [IO.FileAttributes]::ReparsePoint) -or $real.Name -ne 'Build-DEV'){throw 'DEV destination must be one ordinary Build-DEV directory'}
    return $real.FullName
}
