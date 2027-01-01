using System.Diagnostics;
using System.Security.Cryptography;
using System.Text.Json;

// Status is a preflight only. The Container selects the pilot and authorizes
// a short-lived probe. A status command must never export a live capability.
const string HookSha = "F765945F8EFBC9B9DAE2EE968ECB1452BBD797C53E1F235A6A456BD50097ECA3";
const string HostSha = "47A3A4EAC982539F6F6416A0FC77388DF7FAE1E287B758A254D212090BC73844";
const string HookName = "OSC Adapter Hook.dll";
static string Digest(string path) { using var file = File.OpenRead(path); return Convert.ToHexString(SHA256.HashData(file)); }
static bool SamePath(string? a, string b) => a != null && string.Equals(Path.GetFullPath(a),Path.GetFullPath(b),StringComparison.OrdinalIgnoreCase);
static int Report(string status, int code, object detail) { Console.WriteLine(JsonSerializer.Serialize(new { status, detail, renderMode="desktop", scope="DX11 visual-only" })); return code; }
if (args.Length == 1 && args[0] == "--owned-test") return await OwnedAttachRunner.RunAsync();
if (args.Length > 1 || (args.Length == 1 && args[0] != "--status")) return Report("invalid-command",2,new { supported="--status" });

try
{
    var review = await AttachBroker.ReviewAsync();
    if (!review.AttachEligible || review.ExecutableName is not { } name)
    {
        if (review.Reasons.Contains("build_access_denied"))
            return Report("build-access-denied", 8, new { reasons = review.Reasons });
        if (review.Reasons.Contains("container-unavailable"))
            return Report("container-unavailable", 8, new { reasons = review.Reasons });
        return Report("no-eligible-target", 5, new { reasons = review.Reasons });
    }

    var dll = Path.Combine(AppContext.BaseDirectory, HookName);
    if (!File.Exists(dll) || Digest(dll) != HookSha) return Report("hook-artifact-mismatch", 3, new { dll });
    var root = Directory.GetParent(AppContext.BaseDirectory.TrimEnd(Path.DirectorySeparatorChar))?.Parent?.FullName;
    if (root == null) return Report("layout-invalid", 7, new { dll });
    var host = Path.Combine(root, "Overlay On-Screen Control", "NEXT OSC128", "NEXT OSC128.exe");

    // Search only the name returned by the Container. Resolve the full path
    // once and require a unique match in this Windows session.
    var candidates = Process.GetProcessesByName(Path.GetFileNameWithoutExtension(name));
    try
    {
        Process? target = null;
        string? targetPath = null;
        foreach (var process in candidates)
        {
            if (process.Id == Environment.ProcessId || process.HasExited || !LoadPlan.SameSession(process)) continue;
            var path = process.MainModule?.FileName;
            if (string.IsNullOrWhiteSpace(path) || !string.Equals(Path.GetFileName(path), name, StringComparison.OrdinalIgnoreCase))
                continue;
            if (target is not null)
                return Report("target-not-unique", 5, new { firstPid = target.Id, secondPid = process.Id });
            target = process;
            targetPath = path;
        }
        if (target is null || targetPath is null)
            return Report("no-eligible-target", 5, new { gameId = review.GameId });

        using var image = File.OpenRead(targetPath);
        long size = image.Length;
        var mismatch = new { pid = target.Id, gameId = review.GameId, targetPath };
        if (size != review.PinnedSizeBytes) return Report("game-artifact-mismatch", 4, mismatch);
        string digest = Convert.ToHexString(SHA256.HashData(image));
        if (size != image.Length || !review.PinnedHashes.Contains(digest, StringComparer.Ordinal))
            return Report("game-artifact-mismatch", 4, mismatch);

        bool modulePresent = target.Modules.Cast<ProcessModule>().Any(module => SamePath(module.FileName, dll));
        bool hostVerified = File.Exists(host) && Digest(host) == HostSha;
        bool hostRunning = false;
        var hosts = Process.GetProcessesByName("NEXT OSC128");
        try
        {
            foreach (var process in hosts)
            {
                try
                {
                    if (LoadPlan.SameSession(process) && SamePath(process.MainModule?.FileName, host))
                    {
                        hostRunning = true;
                        break;
                    }
                }
                catch (Exception e) when (e is System.ComponentModel.Win32Exception or InvalidOperationException) { }
            }
        }
        finally { foreach (var process in hosts) process.Dispose(); }

        bool brokerReady = LoadPlan.BrokerReady(target.Id);
        bool sameSession = LoadPlan.SameSession(target);
        var detail = new
        {
            pid = target.Id, gameId = review.GameId, renderApi = review.RenderApi, catalogVersion = review.CatalogVersion,
            targetPath, dll, host, hostVerified, hostRunning, brokerReady, sameSession, modulePresent,
            hookSha256 = HookSha, gameSha256 = digest
        };
        if (target.HasExited) return Report("target-exited", 5, mismatch);
        if (modulePresent) return Report("module-present-visual-unverified", 0, detail);
        if (!hostVerified || !hostRunning || !brokerReady || !sameSession)
            return Report("host-not-ready", 8, detail);

        // No loader is invoked by --status. Cancel the probe immediately and
        // never write its bearer token to the report or to a log.
        var session = await AttachBroker.BeginSessionAsync(review, digest, size);
        if (!session.Authorized || session.Capability is null)
            return Report("attach-not-authorized", 8, new { pid = target.Id, gameId = review.GameId, reason = session.Reason });
        if (!await AttachBroker.EndSessionAsync(session.Capability))
            return Report("session-close-unconfirmed", 8, detail);
        if (target.HasExited) return Report("target-exited", 5, mismatch);
        return Report("eligible-awaiting-approved-loader", 0, detail);
    }
    finally { foreach (var process in candidates) process.Dispose(); }
}
catch (Exception e) when (e is IOException or UnauthorizedAccessException or System.ComponentModel.Win32Exception
    or InvalidOperationException or HttpRequestException or JsonException or FormatException or TaskCanceledException)
{
    return Report("preflight-failed", 9, new { error = e.Message, hookReady = false });
}
