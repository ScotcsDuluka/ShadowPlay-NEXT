using System.Net;
using System.Net.Http.Headers;
using System.Text.Json;

// Container owns the catalog and policy. Only a well-formed, affirmative
// response for this request is usable, and a review alone never grants a session.
internal static class AttachBroker
{
#if BROKER_TESTS
    internal static int Port { get; set; }
#else
    private const int Port = 59012;
#endif
    private static readonly HttpClient Client = new(new SocketsHttpHandler
    {
        UseProxy = false, AllowAutoRedirect = false, UseCookies = false
    }) { Timeout = Timeout.InfiniteTimeSpan };

    internal sealed record Review(
        bool AttachEligible, string? ExecutableName, string? GameId, string? CatalogVersion,
        string[] PinnedHashes, long? PinnedSizeBytes, string? RenderApi, string[] Reasons);

    internal sealed record Session(
        bool Authorized, string Reason, string? Capability = null, int? TtlSeconds = null, string? GameId = null)
    {
        public override string ToString() => $"Session({Authorized}, {Reason})";
    }

    private static bool Hex(string? value, int length) =>
        value?.Length == length && value.All(Uri.IsHexDigit);

    private static bool BadResponse(Exception error) => error is HttpRequestException or IOException
        or OperationCanceledException or JsonException or InvalidOperationException
        or KeyNotFoundException or FormatException;

    private sealed class BuildAccessDeniedException : HttpRequestException { }

    private static string Failure(Exception error) =>
        error is BuildAccessDeniedException ? "build_access_denied" : "container-unavailable";

    private static string Required(JsonElement obj, string key)
    {
        var text = obj.GetProperty(key).GetString();
        if (string.IsNullOrWhiteSpace(text) || text.Any(char.IsControl))
            throw new JsonException("Invalid adapter response field");
        return text;
    }

    // GET returns the single pilot selected by the Container. POST supports a
    // named review without giving the client its own list of eligible games.
    internal static async Task<Review> ReviewAsync(string? executableName = null, CancellationToken cancellationToken = default)
    {
        static Review Denied(params string[] reasons) => new(false, null, null, null, [], null, null, reasons);
        try
        {
            using var json = await RequestAsync("eligibility", executableName is null ? null : new { executableName },
                                               16384, cancellationToken);
            var root = json.RootElement;
            var reasons = root.GetProperty("reasons").EnumerateArray().Select(r => r.GetString() ?? "").ToArray();
            if (!root.GetProperty("attachEligible").GetBoolean())
                return Denied(reasons.Length == 0 ? ["refused"] : reasons);

            var name = Required(root, "executableName");
            var hashes = root.GetProperty("pinnedHashes").EnumerateArray()
                .Select(e => e.GetString()?.ToUpperInvariant() ?? "").ToArray();
            var size = root.GetProperty("pinnedSizeBytes").GetInt64();
            var route = Required(root, "renderApi");
            if (reasons.Length != 0 || root.GetProperty("attachmentAuthorized").GetBoolean() ||
                name.Length is <= 4 or > 260 || !name.EndsWith(".exe", StringComparison.OrdinalIgnoreCase) ||
                name.IndexOfAny(Path.GetInvalidFileNameChars()) >= 0 ||
                (executableName is not null && !name.Equals(executableName, StringComparison.OrdinalIgnoreCase)) ||
                hashes.Length == 0 || hashes.Any(h => !Hex(h, 64)) || size <= 0 || route != "d3d11")
                return Denied("invalid-review");

            return new(true, name, Required(root, "gameId"), Required(root, "catalogVersion"), hashes, size, route, []);
        }
        catch (Exception error) when (BadResponse(error))
        {
            return Denied(Failure(error));
        }
    }

    internal static async Task<Session> BeginSessionAsync(Review review, string sha256, long sizeBytes,
                                                          CancellationToken cancellationToken = default)
    {
        if (!review.AttachEligible) return new(false, "not-attach-eligible");
        if (!Hex(sha256, 64)) return new(false, "invalid-sha256");
        try
        {
            var body = new { executableName = review.ExecutableName, sha256, sizeBytes, catalogVersion = review.CatalogVersion };
            using var json = await RequestAsync("session/begin", body, 4096, cancellationToken);
            var root = json.RootElement;
            if (!root.GetProperty("authorized").GetBoolean())
                return new(false, Required(root, "reason"));

            var cap = Required(root, "capability");
            var ttl = root.GetProperty("ttlSeconds").GetInt32();
            var expires = root.GetProperty("expiresAtEpoch").GetInt64();
            var now = DateTimeOffset.UtcNow.ToUnixTimeSeconds();
            if (!Hex(cap, 32) || ttl is <= 0 or > 300 || expires <= now || expires > now + ttl ||
                Required(root, "gameId") != review.GameId || Required(root, "renderApi") != review.RenderApi ||
                Required(root, "catalogVersion") != review.CatalogVersion ||
                !Required(root, "executableName").Equals(review.ExecutableName, StringComparison.OrdinalIgnoreCase) ||
                sizeBytes != review.PinnedSizeBytes || !review.PinnedHashes.Contains(sha256, StringComparer.OrdinalIgnoreCase))
                return new(false, "invalid-grant");
            return new(true, "authorized", cap, ttl, review.GameId);
        }
        catch (Exception error) when (BadResponse(error))
        {
            return new(false, Failure(error));
        }
    }

    internal static Task<bool> EndSessionAsync(string capability, CancellationToken token = default) =>
        FinishAsync("end", "ended", new { capability }, token);

    internal static Task<bool> ConsumeSessionAsync(string capability, string executableName, string sha256,
                                                   CancellationToken token = default) =>
        FinishAsync("consume", "consumed", new { capability, executableName, sha256 }, token);

    private static async Task<bool> FinishAsync(string action, string field, object body, CancellationToken token)
    {
        try
        {
            using var json = await RequestAsync("session/" + action, body, 4096, token);
            return json.RootElement.GetProperty(field).GetBoolean();
        }
        catch (Exception error) when (BadResponse(error))
        {
            return false;
        }
    }

    private static async Task<JsonDocument> RequestAsync(string path, object? body, int limit, CancellationToken token)
    {
        using var timeout = CancellationTokenSource.CreateLinkedTokenSource(token);
        timeout.CancelAfter(TimeSpan.FromSeconds(5));
        var url = $"http://127.0.0.1:{Port}/v1/adapter/{path}";
        using var request = new HttpRequestMessage(body is null ? HttpMethod.Get : HttpMethod.Post, url);
        if (body is not null)
        {
            request.Content = new ByteArrayContent(JsonSerializer.SerializeToUtf8Bytes(body));
            request.Content.Headers.ContentType = new MediaTypeHeaderValue("application/json");
        }
        using var response = await Client.SendAsync(request, HttpCompletionOption.ResponseHeadersRead, timeout.Token);
        if (response.StatusCode is not (HttpStatusCode.OK or HttpStatusCode.Forbidden) ||
            response.Headers.Location is not null ||
            !string.Equals(response.Content.Headers.ContentType?.MediaType, "application/json", StringComparison.OrdinalIgnoreCase) ||
            response.Content.Headers.ContentLength > limit)
            throw new HttpRequestException("Container adapter request refused or invalid");

        // Bound chunked replies and apply the same deadline to headers and body.
        await using var stream = await response.Content.ReadAsStreamAsync(timeout.Token);
        var bytes = new byte[limit + 1];
        int length = 0;
        while (length <= limit)
        {
            int count = await stream.ReadAsync(bytes.AsMemory(length), timeout.Token);
            if (count == 0) break;
            length += count;
        }
        if (length > limit) throw new FormatException("Container adapter response too large");
        var json = JsonDocument.Parse(bytes.AsMemory(0, length),
            new JsonDocumentOptions { MaxDepth = 12, AllowDuplicateProperties = false });
        if (response.StatusCode == HttpStatusCode.Forbidden)
        {
            using (json)
            {
                if (json.RootElement.ValueKind == JsonValueKind.Object &&
                    json.RootElement.TryGetProperty("error", out var error) && error.ValueKind == JsonValueKind.String &&
                    error.GetString() == "build_access_denied")
                    throw new BuildAccessDeniedException();
                throw new HttpRequestException("Container refused the adapter request");
            }
        }
        if (json.RootElement.ValueKind == JsonValueKind.Object &&
            json.RootElement.TryGetProperty("schemaVersion", out var version) &&
            version.ValueKind == JsonValueKind.Number && version.TryGetInt32(out var v) && v == 1)
            return json;
        json.Dispose();
        throw new JsonException("Invalid adapter schema");
    }
}
