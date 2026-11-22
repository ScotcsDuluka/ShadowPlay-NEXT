# Optional, test-owned foreground driver for DX9/ReShade validation from a remote shell.
# It targets ONLY "NVIDIA OSC Adapter D3D9 Smoke Test" fixture windows.
# No keypresses, registry changes, game DLL injection, or production process stops.
param(
    [ValidateSet('x86','x64')][string]$Architecture = 'x64',
    [int]$TimeoutSeconds = 180
)
$ErrorActionPreference = 'Stop'
$repo = Split-Path -Parent (Split-Path -Parent $PSScriptRoot)
$verify = Join-Path $repo 'Scripts\verify-dx9-reshade.ps1'
$dir = Join-Path $repo 'Build\Dx9Validation\ReShade'
[IO.Directory]::CreateDirectory($dir) | Out-Null
$tag = [guid]::NewGuid().ToString('N')
$stdout = Join-Path $dir "focus-$Architecture-$tag.out"
$stderr = Join-Path $dir "focus-$Architecture-$tag.err"
Add-Type -TypeDefinition @'
using System;
using System.Runtime.InteropServices;
public static class ReShadeFixtureFocus {
    [DllImport("user32.dll")] public static extern IntPtr GetForegroundWindow();
    [DllImport("user32.dll")] public static extern uint GetWindowThreadProcessId(IntPtr window, out uint pid);
    [DllImport("user32.dll")] public static extern bool AttachThreadInput(uint first, uint second, bool attach);
    [DllImport("user32.dll")] public static extern bool SetForegroundWindow(IntPtr window);
    [DllImport("user32.dll")] public static extern bool BringWindowToTop(IntPtr window);
    [DllImport("kernel32.dll")] public static extern uint GetCurrentThreadId();
}
'@
$args = '-NoProfile -ExecutionPolicy Bypass -File "' + $verify + '" -Architecture ' + $Architecture
# PowerShell 5.1 Start-Process -RedirectStandardOutput can discard the exit handle.
# Start via System.Diagnostics.Process so the child's exit code remains readable.
$start = [Diagnostics.ProcessStartInfo]::new('powershell.exe')
$start.Arguments = $args
$start.UseShellExecute = $false
$start.CreateNoWindow = $true
$start.RedirectStandardOutput = $true
$start.RedirectStandardError = $true
$process = [Diagnostics.Process]::Start($start)
if (-not $process) { throw 'Could not start the isolated ReShade fixture.' }
$focused = $false
$attempts = 0
$clock = [Diagnostics.Stopwatch]::StartNew()
try {
    while (-not $process.HasExited -and $clock.Elapsed.TotalSeconds -lt $TimeoutSeconds) {
        $testWindows = @(Get-Process -ErrorAction SilentlyContinue |
            Where-Object { $_.ProcessName -like '*D3D9*Smoke*' })
        foreach ($fixture in $testWindows) {
            try {
                $fixture.Refresh()
                $window = $fixture.MainWindowHandle
                if ($null -eq $window -or $window -eq [IntPtr]::Zero) { continue }
                $attempts++
                $foreground = [ReShadeFixtureFocus]::GetForegroundWindow()
                $foregroundPid = [uint32]0
                $testPid = [uint32]0
                $foregroundThread = [ReShadeFixtureFocus]::GetWindowThreadProcessId($foreground, [ref]$foregroundPid)
                $testThread = [ReShadeFixtureFocus]::GetWindowThreadProcessId($window, [ref]$testPid)
                $currentThread = [ReShadeFixtureFocus]::GetCurrentThreadId()
                $attachedForeground = $false
                $attachedTest = $false
                try {
                    if ($foregroundThread -ne 0 -and $foregroundThread -ne $currentThread) {
                        $attachedForeground = [ReShadeFixtureFocus]::AttachThreadInput($currentThread, $foregroundThread, $true)
                    }
                    if ($testThread -ne 0 -and $testThread -ne $currentThread -and $testThread -ne $foregroundThread) {
                        $attachedTest = [ReShadeFixtureFocus]::AttachThreadInput($currentThread, $testThread, $true)
                    }
                    $null = [ReShadeFixtureFocus]::BringWindowToTop($window)
                    $null = [ReShadeFixtureFocus]::SetForegroundWindow($window)
                } finally {
                    if ($attachedTest) { $null = [ReShadeFixtureFocus]::AttachThreadInput($currentThread, $testThread, $false) }
                    if ($attachedForeground) { $null = [ReShadeFixtureFocus]::AttachThreadInput($currentThread, $foregroundThread, $false) }
                }
                if ([ReShadeFixtureFocus]::GetForegroundWindow() -eq $window) {
                    if (-not $focused) { Write-Output "FIXTURE_FOCUS_GRANTED arch=$Architecture pid=$testPid" }
                    $focused = $true
                }
            } catch { Write-Warning "Nonfatal focus attempt: $($_.Exception.Message)" }
        }
        Start-Sleep -Milliseconds 30
        $process.Refresh()
    }
    if (-not $process.HasExited) {
        throw "Fixture timeout after $TimeoutSeconds seconds (child PID $($process.Id))."
    }
    $null = $process.WaitForExit(5000)
    $process.Refresh()
    $exitCode = $process.ExitCode
    $stdoutText = $process.StandardOutput.ReadToEnd()
    $stderrText = $process.StandardError.ReadToEnd()
    [IO.File]::WriteAllText($stdout, $stdoutText)
    [IO.File]::WriteAllText($stderr, $stderrText)
    Write-Output "FOCUS arch=$Architecture granted=$focused attempts=$attempts childExit=$exitCode"
    if ($stdoutText) { $stdoutText.TrimEnd() -split '\r?\n' | Select-Object -Last 35 }
    if ($stderrText) { $stderrText.TrimEnd() -split '\r?\n' | Select-Object -Last 20 }
    if ($exitCode -ne 0) { throw "Vendor ReShade fixture $Architecture returned exit $exitCode" }
    Write-Output "PASS vendor ReShade $Architecture foreground fixture (child exit 0)."
} finally {
    if (-not $process.HasExited) {
        # Kill only the PowerShell child launched for THIS isolated fixture.
        Stop-Process -Id $process.Id -Force -ErrorAction SilentlyContinue
    }
    $process.Dispose()
}
