#requires -Version 5.1
[CmdletBinding()]
param([ValidateSet('Osc128')][string]$OscHost='Osc128')
$ErrorActionPreference='Stop'
$root=Split-Path -Parent (Split-Path -Parent $PSScriptRoot)
& (Join-Path $root 'PROJECT\_RUNTIME\Deploy-CEF-Runtime.ps1') -OscHost $OscHost