using System.Net;
using System.Net.Sockets;
using System.Text;
using System.Text.Json;
using System.Text.Json.Nodes;

const string Name = "Smash_Legends.exe";
const string Hash = "7ECFB87F36A857B77DE50C15DA2FDB77D91D2DA2AB33A722364B26FC43E5DF1C";
const string Id = "5minlab.smash-legends";
const string Cap = "0123456789ABCDEF0123456789ABCDEF";
const long Size = 666624;
int checks = 0;

void Check(bool condition, string message)
{
    if (!condition) throw new InvalidOperationException(message);
    checks++;
}

// The same contract is run against HttpListener and the Rust test listener.
async Task<AttachBroker.Review> CheckContract()
{
    var review = await AttachBroker.ReviewAsync();
    Check(review.AttachEligible && review.GameId == Id && review.ExecutableName == Name, "pilot discovery");
    Check(review.PinnedHashes.SequenceEqual([Hash]) && review.PinnedSizeBytes == Size, "pinned identity");
    Check(review.RenderApi == "d3d11" && !string.IsNullOrEmpty(review.CatalogVersion), "render route and version");
    Check((await AttachBroker.ReviewAsync(Name.ToLowerInvariant())).AttachEligible, "named review");
    var unknown = await AttachBroker.ReviewAsync("missing.exe");
    Check(!unknown.AttachEligible && unknown.Reasons.Contains("not-found"), "missing pin array must preserve denial");
    var unpinned = await AttachBroker.ReviewAsync("dwrg.exe");
    Check(!unpinned.AttachEligible && unpinned.Reasons.Contains("missing-pinned-sha256"), "empty pin list");
    Check(!(await AttachBroker.BeginSessionAsync(unpinned, Hash, Size)).Authorized, "denied review");
    var badSha = await AttachBroker.BeginSessionAsync(review, "nope", Size);
    Check(!badSha.Authorized && badSha.Reason == "invalid-sha256", "bad digest format");
    var mismatch = await AttachBroker.BeginSessionAsync(review, new string('A', 64), Size);
    Check(!mismatch.Authorized && mismatch.Reason == "sha256-not-pinned", "unlisted digest");
    var wrongSize = await AttachBroker.BeginSessionAsync(review, Hash, Size + 1);
    Check(!wrongSize.Authorized && wrongSize.Reason == "size-mismatch", "file size mismatch");
    var stale = await AttachBroker.BeginSessionAsync(review with { CatalogVersion = "0.0.1" }, Hash, Size);
    Check(!stale.Authorized && stale.Reason == "catalog-changed", "stale catalog");
    var grant = await AttachBroker.BeginSessionAsync(review, Hash, Size);
    Check(grant.Authorized && grant.GameId == Id && grant.TtlSeconds == 300 && grant.Capability?.Length == 32, "session grant");
    Check(!grant.ToString().Contains(grant.Capability!), "token in logs");
    Check(await AttachBroker.EndSessionAsync(grant.Capability!), "cancel session");
    Check(!await AttachBroker.EndSessionAsync(grant.Capability!), "repeat cancellation");
    grant = await AttachBroker.BeginSessionAsync(review, Hash, Size);
    Check(grant.Authorized && await AttachBroker.ConsumeSessionAsync(grant.Capability!, Name, Hash), "consume session");
    Check(!await AttachBroker.ConsumeSessionAsync(grant.Capability!, Name, Hash), "capability replay");
    return review;
}

if (args is ["--container-port", var port])
{
    AttachBroker.Port = ushort.Parse(port);
    await CheckContract();
    Console.WriteLine($"PASS: C# AttachBroker and Rust Control API ({checks} checks).");
    return;
}
if (args.Length != 0) throw new ArgumentException("Expected no arguments or a Container test port.");

using var listener = new HttpListener();
using (var socket = new TcpListener(IPAddress.Loopback, 0))
{
    socket.Start();
    AttachBroker.Port = ((IPEndPoint)socket.LocalEndpoint).Port;
}
listener.Prefixes.Add($"http://127.0.0.1:{AttachBroker.Port}/v1/adapter/");
listener.Start();

const string Version = "1.2.10";
string reviewJson = JsonSerializer.Serialize(new
{
    schemaVersion = 1, attachEligible = true, attachmentAuthorized = false, executableName = Name,
    gameId = Id, pinnedHashes = new[] { Hash }, pinnedSizeBytes = Size,
    renderApi = "d3d11", catalogVersion = Version, reasons = Array.Empty<string>()
});
static string Grant() => JsonSerializer.Serialize(new
{
    schemaVersion = 1, authorized = true, capability = Cap, ttlSeconds = 300, gameId = Id,
    executableName = Name, renderApi = "d3d11", catalogVersion = Version,
    expiresAtEpoch = DateTimeOffset.UtcNow.ToUnixTimeSeconds() + 300
});

bool active = false;
string Stub(string endpoint, JsonElement body)
{
    static string Deny(string reason) => JsonSerializer.Serialize(new { schemaVersion = 1, authorized = false, reason });
    switch (endpoint)
    {
        case "eligibility":
            if (body.ValueKind == JsonValueKind.Undefined ||
                string.Equals(body.GetProperty("executableName").GetString(), Name, StringComparison.OrdinalIgnoreCase))
                return reviewJson;
            return body.GetProperty("executableName").GetString() == "dwrg.exe"
                ? """{"schemaVersion":1,"attachEligible":false,"pinnedHashes":[],"pinnedSizeBytes":null,"reasons":["missing-pinned-sha256"]}"""
                : """{"schemaVersion":1,"attachEligible":false,"reasons":["not-found"]}""";
        case "session/begin":
            if (body.GetProperty("executableName").GetString() != Name) return Deny("not-found");
            if (body.GetProperty("sha256").GetString() != Hash) return Deny("sha256-not-pinned");
            if (body.GetProperty("catalogVersion").GetString() != Version) return Deny("catalog-changed");
            if (body.GetProperty("sizeBytes").GetInt64() != Size) return Deny("size-mismatch");
            active = true;
            return Grant();
        case "session/end":
        case "session/consume":
            bool valid = active && body.GetProperty("capability").GetString() == Cap;
            active = false;
            if (endpoint == "session/end") return JsonSerializer.Serialize(new { schemaVersion = 1, ended = valid });
            return JsonSerializer.Serialize(new { schemaVersion = 1, consumed = valid &&
                body.GetProperty("executableName").GetString() == Name && body.GetProperty("sha256").GetString() == Hash });
        default: throw new InvalidOperationException("Unexpected request");
    }
}

var faults = new System.Collections.Concurrent.ConcurrentQueue<(int Status, string Json, bool Chunked)>();
async Task Serve()
{
    while (listener.IsListening)
    {
        HttpListenerContext context;
        try { context = await listener.GetContextAsync(); }
        catch (Exception e) when (!listener.IsListening && e is HttpListenerException or ObjectDisposedException) { break; }
        using var response = context.Response;
        var request = context.Request;
        var endpoint = request.Url!.AbsolutePath["/v1/adapter/".Length..];
        bool get = request.HttpMethod == "GET";
        if (get ? endpoint != "eligibility" : request.HttpMethod != "POST" || request.ContentType != "application/json")
            throw new InvalidOperationException("Unexpected HTTP method or Content-Type");
        using var json = get ? null : await JsonDocument.ParseAsync(request.InputStream);
        var reply = faults.TryDequeue(out var fault) ? fault : (Status: 200, Json: Stub(endpoint, json?.RootElement ?? default), Chunked: false);
        var bytes = Encoding.UTF8.GetBytes(reply.Json);
        response.StatusCode = reply.Status;
        if (reply.Status == 302) response.RedirectLocation = $"/v1/adapter/eligibility";
        response.ContentType = "application/json; charset=utf-8";
        if (reply.Chunked) response.SendChunked = true;
        else response.ContentLength64 = bytes.Length;
        await response.OutputStream.WriteAsync(bytes);
    }
}

static string Change(string text, string key, JsonNode? value)
{
    var obj = JsonNode.Parse(text)!.AsObject();
    if (value is null) obj.Remove(key); else obj[key] = value;
    return obj.ToJsonString();
}

var server = Serve();
AttachBroker.Review approved;
try
{
    approved = await CheckContract();
    foreach (var invalid in new[]
    {
        "{}", "not-json", Change(reviewJson, "schemaVersion", 2), Change(reviewJson, "attachEligible", null),
        Change(reviewJson, "pinnedHashes", new JsonArray(new string('g', 64))),
        Change(reviewJson, "pinnedSizeBytes", 0), Change(reviewJson, "attachmentAuthorized", true),
        Change(reviewJson, "executableName", @"..\wrong.exe"), Change(reviewJson, "renderApi", "d3d12"),
        reviewJson.Replace("\"attachEligible\":true", "\"attachEligible\":false,\"attachEligible\":true")
    })
    {
        faults.Enqueue((200, invalid, false));
        Check(!(await AttachBroker.ReviewAsync()).AttachEligible, "malformed success review accepted");
    }
    foreach (var invalid in new[]
    {
        Change(Grant(), "authorized", null), Change(Grant(), "gameId", "other"), Change(Grant(), "capability", null),
        Change(Grant(), "ttlSeconds", 0), Change(Grant(), "expiresAtEpoch", 1), Change(Grant(), "catalogVersion", "1.2.11"),
        Change(Grant(), "renderApi", "d3d12"), Change(Grant(), "executableName", "wrong.exe")
    })
    {
        faults.Enqueue((200, invalid, false));
        Check(!(await AttachBroker.BeginSessionAsync(approved, Hash, Size)).Authorized, "malformed grant accepted");
    }
    foreach (var status in new[] { 302, 403, 503 })
    {
        faults.Enqueue((status, reviewJson, false));
        Check(!(await AttachBroker.ReviewAsync()).AttachEligible, "non-200 accepted");
    }
    const string locked = """{"ok":false,"error":"build_access_denied"}""";
    faults.Enqueue((403, locked, false));
    var lockedReview = await AttachBroker.ReviewAsync();
    Check(!lockedReview.AttachEligible && lockedReview.Reasons.Contains("build_access_denied"), "locked review");
    faults.Enqueue((403, locked, false));
    var lockedGrant = await AttachBroker.BeginSessionAsync(approved, Hash, Size);
    Check(!lockedGrant.Authorized && lockedGrant.Reason == "build_access_denied", "locked session");
    foreach (var chunked in new[] { false, true })
    {
        faults.Enqueue((200, reviewJson + new string(' ', 16385), chunked));
        Check(!(await AttachBroker.ReviewAsync()).AttachEligible, "oversized response accepted");
    }
    faults.Enqueue((200, "{}", false));
    Check(!await AttachBroker.EndSessionAsync(Cap), "invalid end accepted");
    Check(faults.IsEmpty && !active, "unused scripted response or live session");
}
finally
{
    listener.Stop();
    await server.WaitAsync(TimeSpan.FromSeconds(3));
}

var offline = await AttachBroker.ReviewAsync(Name);
Check(!offline.AttachEligible && offline.Reasons.Contains("container-unavailable"), "offline review");
var offlineSession = await AttachBroker.BeginSessionAsync(approved, Hash, Size);
Check(!offlineSession.Authorized && offlineSession.Reason == "container-unavailable", "offline grant");
Console.WriteLine($"PASS: AttachBroker HttpListener contract, malformed replies, replay, bounds and offline ({checks} checks).");
