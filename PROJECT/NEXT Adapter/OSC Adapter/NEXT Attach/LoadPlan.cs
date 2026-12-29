using System.Diagnostics;
using System.IO.Pipes;
using System.Security.Cryptography;

// This is the new lifecycle gate for the single SL visual integration, not an arbitrary loader.
// The live game/Windows integration must be supplied through the specifically approved loader.
internal static class LoadPlan
{
    internal static bool BrokerReady(int pid)
    {
        try { return Directory.EnumerateFileSystemEntries(@"\\.\pipe\")
            .Any(p => p.EndsWith(@"\ShadowPlayNEXT.VisualOnly.DX11." + pid, StringComparison.OrdinalIgnoreCase)); }
        catch (IOException) { return false; }
        catch (UnauthorizedAccessException) { return false; }
    }

    internal static bool SameSession(Process target)
    {
        using var current = Process.GetCurrentProcess();
        return target.SessionId == current.SessionId;
    }
}
