#requires -Version 5.1
function Get-SpnCompilerPolicy {
    param([ValidateSet('Fast','Economy')][string]$Mode='Economy')
    if ($Mode -eq 'Fast') {
        return [pscustomobject]@{Mode=$Mode; MSBuildArgs=@('/nr:true','/p:UseSharedCompilation=true'); DotNetServer='true'; ReuseNodes=$true}
    }
    return [pscustomobject]@{Mode=$Mode; MSBuildArgs=@('/nr:false','/p:UseSharedCompilation=false'); DotNetServer='false'; ReuseNodes=$false}
}
# Apply only to a manager-owned invocation; restore the caller's environment.
function Invoke-SpnMSBuild {
    param([Parameter(Mandatory)][string]$MSBuild,[Parameter(Mandatory)][string[]]$Arguments,[ValidateSet('Fast','Economy')][string]$Mode='Economy')
    $policy=Get-SpnCompilerPolicy $Mode
    $oldServer=$env:DOTNET_CLI_USE_MSBUILD_SERVER
    $oldReuse=$env:MSBUILDDISABLENODEREUSE
    try {
        $env:DOTNET_CLI_USE_MSBUILD_SERVER=$policy.DotNetServer
        if($Mode -eq 'Economy'){$env:MSBUILDDISABLENODEREUSE='1'} else {Remove-Item Env:MSBUILDDISABLENODEREUSE -ErrorAction SilentlyContinue}
        & $MSBuild @Arguments @($policy.MSBuildArgs)
        if($LASTEXITCODE -ne 0){throw "MSBuild failed with exit code $LASTEXITCODE"}
    } finally {
        $env:DOTNET_CLI_USE_MSBUILD_SERVER=$oldServer
        $env:MSBUILDDISABLENODEREUSE=$oldReuse
    }
}

