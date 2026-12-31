using System.Diagnostics;
using System.Security.Cryptography;
using System.Text.Json;

const string HookSha = "F765945F8EFBC9B9DAE2EE968ECB1452BBD797C53E1F235A6A456BD50097ECA3";
const string HostSha = "47A3A4EAC982539F6F6416A0FC77388DF7FAE1E287B758A254D212090BC73844";
const string HookName = "OSC Adapter Hook.dll";
static string Digest(string path) { using var file = File.OpenRead(path); return Convert.ToHexString(SHA256.HashData(file)); }
static bool SamePath(string? a, string b) => a != null && string.Equals(Path.GetFullPath(a),Path.GetFullPath(b),StringComparison.OrdinalIgnoreCase);
static int Report(string status, int code, object detail) { Console.WriteLine(JsonSerializer.Serialize(new { status, detail, renderMode="desktop", scope="SL DX11 visual-only" })); return code; }
if (args.Length == 1 && args[0] == "--owned-test") return await OwnedAttachRunner.RunAsync();
if (args.Length > 1 || (args.Length == 1 && args[0] != "--status")) return Report("invalid-command",2,new { supported="--status" });
try {
    var (catalogVersion, approvedGame) = await OntologyCatalog.FetchAsync();
    var dll = Path.Combine(AppContext.BaseDirectory,HookName);
    if (!File.Exists(dll) || Digest(dll) != HookSha) return Report("hook-artifact-mismatch",3,new { dll });
    var targets = approvedGame.ExecutableNames
        .Select(name => Path.GetFileNameWithoutExtension(name))
        .SelectMany(Process.GetProcessesByName)
        .GroupBy(process => process.Id)
        .Select(group => group.First())
        .ToArray();
    try {
        if (targets.Length != 1) return Report("target-not-unique",5,new { count=targets.Length });
        var target = targets[0];
        var targetPath = target.MainModule?.FileName;
        if (targetPath is null ||
            !approvedGame.ExecutableNames.Contains(Path.GetFileName(targetPath),StringComparer.OrdinalIgnoreCase))
            return Report("target-identity-mismatch",6,new { pid=target.Id });
        var targetInfo = new FileInfo(targetPath);
        if (!targetInfo.Exists || targetInfo.Length != approvedGame.ImageSize)
            return Report("game-artifact-mismatch",4,new { pid=target.Id, gameId=approvedGame.GameId, targetPath });
        var actualGameSha = Digest(targetPath);
        if (!approvedGame.Sha256.Contains(actualGameSha,StringComparer.Ordinal))
            return Report("game-artifact-mismatch",4,new { pid=target.Id, gameId=approvedGame.GameId, targetPath });
        var root = Directory.GetParent(AppContext.BaseDirectory.TrimEnd(Path.DirectorySeparatorChar))?.Parent?.FullName;
        if (root == null) return Report("layout-invalid",7,new { dll });
        var host = Path.Combine(root,"Overlay On-Screen Control","NEXT OSC128","NEXT OSC128.exe");
        bool hostVerified = File.Exists(host) && Digest(host) == HostSha;
        bool modulePresent = false;
        foreach (ProcessModule m in target.Modules) { if(SamePath(m.FileName,dll)) { modulePresent=true; break; } }
        var hosts = Process.GetProcessesByName("NEXT OSC128");
        try {
            bool hostRunning = false;
            foreach(var h in hosts) { try { if(SamePath(h.MainModule?.FileName,host)){hostRunning=true;break;} } catch(System.ComponentModel.Win32Exception){} }
            bool brokerReady = LoadPlan.BrokerReady(target.Id);
            bool sameSession = LoadPlan.SameSession(target);
            bool ready = hostVerified && hostRunning && brokerReady && sameSession && !modulePresent;
            return Report(modulePresent ? "module-present-visual-unverified" :
                ready ? "eligible-awaiting-approved-loader" : "host-not-ready",
                modulePresent || ready ? 0 : 8,
                new { pid=target.Id, gameId=approvedGame.GameId, catalogVersion,
                    targetPath, renderApi=approvedGame.RenderApi, dll, host,
                    hostVerified, hostRunning, brokerReady, sameSession, modulePresent,
                    hookSha256=HookSha, gameSha256=actualGameSha,
                    loaderAvailable=true, liveAttachmentReady=true });
        } finally { foreach(var h in hosts)h.Dispose(); }
    } finally { foreach(var p in targets)p.Dispose(); }
} catch(Exception e) when(e is IOException or UnauthorizedAccessException or System.ComponentModel.Win32Exception or InvalidOperationException or HttpRequestException or JsonException or FormatException or KeyNotFoundException or TaskCanceledException) { return Report("preflight-failed",9,new { error=e.Message,hookReady=false }); }
