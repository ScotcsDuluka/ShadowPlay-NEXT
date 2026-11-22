// End-to-end GameWatcher -> pinned SHA identity -> OscAdapterLifecycle ->
// real OSC Host -> native Hook/ReShade/Ansel, ONLY for a test-owned executable.
// Does not update the Production game catalog, launch games, or capture frames.
using System.Diagnostics;
using System.Security.Cryptography;
using System.Text.Json;

if (args.Length != 3)
    throw new ArgumentException("Usage: GameWatcherFixtureE2E.Tests <isolated sandbox> <node.exe> <node integration test.js>");
var dir = Path.GetFullPath(args[0]).TrimEnd(Path.DirectorySeparatorChar);
var marker = Path.DirectorySeparatorChar + "build_test" + Path.DirectorySeparatorChar +
    "SPN_AnselD3D11_E2E" + Path.DirectorySeparatorChar;
if (!dir.Contains(marker, StringComparison.OrdinalIgnoreCase))
    throw new InvalidOperationException("Refusing to operate outside a test-owned build_test sandbox.");
var fixtureExe = Path.Combine(dir, "SPN-TestOwned-D3D11.exe");
var hostExe = Path.Combine(dir, "NVIDIA OSC Adapter.exe");
foreach (var path in new[] { fixtureExe, hostExe, args[1], args[2] })
    if (!File.Exists(path)) throw new FileNotFoundException("Test dependency missing.", path);

var expectedSha = Convert.ToHexString(SHA256.HashData(File.ReadAllBytes(fixtureExe)));
var catalogPath = Path.Combine(dir, "test-owned-ontology-catalog.json");
var fixtureGameId = "shadowplay-next.test-owned-d3d11-fixture";
var syntheticCatalog = new {
    catalogVersion = "test-owned-watcher-e2e-1",
    entries = new[] {
        new {
            gameId = fixtureGameId,
            displayName = "SPN Test-Owned D3D11 Fixture",
            executableNames = new[] { Path.GetFileName(fixtureExe) },
            renderApis = new[] { "d3d11" },
            sha256 = new[] { expectedSha },
            provenance = new { sourceName = "synthetic-local-test-owned-fixture", sourceReference = "offline" }
        }
    }
};
File.WriteAllText(catalogPath, JsonSerializer.Serialize(syntheticCatalog));
static JsonElement ToJson(object o) => JsonSerializer.SerializeToElement(o);
var events = new List<string>();
void Log(string message) {
    lock(events) { events.Add(message); }
    if (message.Contains("matched") || message.Contains("started PID") ||
        message.Contains("skipped") || message.Contains("error", StringComparison.OrdinalIgnoreCase))
        Console.WriteLine("FIXTURE_WATCHER_LOG " + message);
}
using var ontology = new ApplicationOntologyClient("http://127.0.0.1:9/", 2, catalogPath, Log);
var cached = ontology.LoadCachedCatalog();
if (!cached.Ready || cached.GameCount != 1)
    throw new InvalidOperationException("Synthetic pinned catalog was rejected: " + cached.Error);
Console.WriteLine("PASS TEST_OWNED_PINNED_CATALOG onlyOneGame=true sha256=" + expectedSha[..16]);

using var adapter = new OscAdapterLifecycle(
    buildRoot: dir, enabled: true,
    executableRelativePath: "NVIDIA OSC Adapter.exe",
    workingDirectoryRelativePath: "",
    stopGraceSeconds: 2, log: Log,
    allowUnverifiedIdentity: false, enableDx9AutoHook: false);
var adapterStatus = ToJson(adapter.GetStatus());
if (adapterStatus.GetProperty("requireVerifiedIdentity").GetBoolean() != true ||
    !adapterStatus.GetProperty("executableExists").GetBoolean())
    throw new InvalidOperationException("Test adapter wasn't configured as a strict enabled Host.");

using var watcher = new GameWatcher(ontology, adapter, enabled: true,
    pollIntervalSeconds: 1, catalogRefreshSeconds: 300,
    publishStatus: null!, log: Log);
var start = new ProcessStartInfo(fixtureExe) {
    UseShellExecute = false,
    WorkingDirectory = dir,
    CreateNoWindow = false,
    RedirectStandardOutput = true,
    RedirectStandardError = true
};
start.ArgumentList.Add("system");
start.ArgumentList.Add("none");
start.ArgumentList.Add("1150");
using var fixture = Process.Start(start) ?? throw new InvalidOperationException("Unable to start test-owned D3D11 fixture");
Console.WriteLine("TEST_OWNED_FIXTURE_PID=" + fixture.Id);
watcher.Start();
var matched = false;
var hostStarted = false;
var timeout = Stopwatch.StartNew();
while (timeout.Elapsed < TimeSpan.FromSeconds(16) && !fixture.HasExited) {
    var state = ToJson(watcher.GetStatus());
    var matches = state.GetProperty("matchedGames");
    foreach (var row in matches.EnumerateArray()) {
        if (row.GetProperty("processId").GetInt32() == fixture.Id &&
            row.GetProperty("gameId").GetString() == fixtureGameId) {
            if (row.GetProperty("matchMethod").GetString() != "sha256" ||
                !row.GetProperty("identityVerified").GetBoolean())
                throw new InvalidOperationException("Watcher accepted a non-cryptographic fixture identity.");
            matched = true;
        }
    }
    var a = ToJson(adapter.GetStatus());
    if (a.GetProperty("activeCount").GetInt32() > 0) hostStarted = true;
    if (matched && hostStarted) break;
    await Task.Delay(180);
}
if (!matched || !hostStarted)
    throw new InvalidOperationException($"GameWatcher failed to launch real Host for pinned local fixture: matched={matched} host={hostStarted}");
Console.WriteLine("PASS REAL_GAMEWATCHER_SHA256_MATCH_AND_HOST_LAUNCH pid=" + fixture.Id);

// Real native pipe + real ReShade Shader/Uniform/HTTP/OSC tests, without any game.
// This process can only talk to our own explicitly identified test fixture PID.
var node = new ProcessStartInfo(args[1]) {
    UseShellExecute = false,
    WorkingDirectory = dir,
    CreateNoWindow = true
};
node.ArgumentList.Add(args[2]);
node.ArgumentList.Add(fixture.Id.ToString());
node.ArgumentList.Add("--expect-filter");
node.ArgumentList.Add("--expect-preset");
using var integration = Process.Start(node) ?? throw new InvalidOperationException("Node integration test did not start.");
if (!integration.WaitForExit(30000))
    throw new TimeoutException("Node integration test didn't finish; only test-owned child launched.");
if (integration.ExitCode != 0)
    throw new InvalidOperationException("GameWatcher-initiated Host failed Native/HTTP/OSC integration: " + integration.ExitCode);
Console.WriteLine("PASS GAMEWATCHER_LAUNCHED_REAL_OSC_HOOK_ANSEL_HTTP_FILTER_PRESET");

if (!fixture.WaitForExit(60000))
    throw new TimeoutException("Finite test-owned D3D11 fixture did not finish.");
Console.WriteLine("TEST_OWNED_FIXTURE_EXIT=" + fixture.ExitCode);
if (fixture.ExitCode != 0)
    throw new InvalidOperationException("Test-owned fixture crashed: " + fixture.StandardError.ReadToEnd());
var gone = false;
for (var i=0; i<30; i++) {
    var state = ToJson(watcher.GetStatus());
    var a = ToJson(adapter.GetStatus());
    if (state.GetProperty("matchedGameCount").GetInt32() == 0 &&
        a.GetProperty("activeCount").GetInt32() == 0) { gone = true; break; }
    await Task.Delay(200);
}
if (!gone) throw new InvalidOperationException("GameWatcher didn't reap ended test-owned process.");
Console.WriteLine("PASS GAMEWATCHER_REAPED_FINISHED_FIXTURE_AND_HOST");

// Negative identity test with the EXACT same executable basename, but a
// different SHA-256. Copying/appending ONLY inside this test-owned sandbox
// simulates a changed binary without touching any game or Production file.
var mismatchDir = Path.Combine(dir, "MismatchedSha");
Directory.CreateDirectory(mismatchDir);
var mismatchExe = Path.Combine(mismatchDir, Path.GetFileName(fixtureExe));
File.Copy(fixtureExe, mismatchExe);
using (var patch = new FileStream(mismatchExe, FileMode.Append, FileAccess.Write, FileShare.None))
    patch.WriteByte(0x6A);
var mismatchSha = Convert.ToHexString(SHA256.HashData(File.ReadAllBytes(mismatchExe)));
if (mismatchSha == expectedSha) throw new InvalidOperationException("Test image did not change SHA-256.");
var mismatchStart = new ProcessStartInfo(mismatchExe) {
    UseShellExecute = false,
    WorkingDirectory = mismatchDir,
    CreateNoWindow = false,
    RedirectStandardOutput = true,
    RedirectStandardError = true
};
mismatchStart.ArgumentList.Add("system");
mismatchStart.ArgumentList.Add("none");
mismatchStart.ArgumentList.Add("480");
using var mismatch = Process.Start(mismatchStart)
    ?? throw new InvalidOperationException("Could not launch mismatched test-owned image.");
Console.WriteLine("MISMATCHED_SHA_TEST_PID=" + mismatch.Id);
await Task.Delay(2100);
if (mismatch.HasExited) throw new InvalidOperationException(
    "Mismatched binary exited before identity test: " + mismatch.ExitCode + " " + mismatch.StandardError.ReadToEnd());
var mismatchStatus = ToJson(watcher.GetStatus());
var mismatchAdapter = ToJson(adapter.GetStatus());
if (mismatchStatus.GetProperty("matchedGameCount").GetInt32() != 0 ||
    mismatchAdapter.GetProperty("activeCount").GetInt32() != 0)
    throw new InvalidOperationException("Watcher attached Host despite wrong SHA-256 for identical executable basename.");
Console.WriteLine("PASS REAL_GAMEWATCHER_REJECTS_SAME_NAME_DIFFERENT_SHA256");
if (!mismatch.WaitForExit(20000) || mismatch.ExitCode != 0)
    throw new InvalidOperationException("Mismatched test-owned fixture did not exit cleanly.");
Console.WriteLine("PASS NEGATIVE_IDENTITY_TEST_PROCESSES_EXITED");
Console.WriteLine("PASS REAL PINNED CATALOG -> GAMEWATCHER -> HOST -> D3D11 OSC HOOK -> RESHADE ANSEL -> NODEAPI/OSC (test-owned process only)");
