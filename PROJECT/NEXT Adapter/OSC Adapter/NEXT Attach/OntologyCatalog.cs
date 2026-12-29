using System.Security.Cryptography;
using System.Text.Json;

internal sealed record ApprovedOntologyTarget(
    string GameId,
    string DisplayName,
    string[] ExecutableNames,
    string[] Sha256,
    long ImageSize,
    string RenderApi);

internal static class OntologyCatalog
{
    private const string ApiRoot = "https://nv-ontology.pages.dev/api/v1";
    private const string GameId = "5minlab.smash-legends";

    internal static async Task<(string Version, ApprovedOntologyTarget Target)> FetchAsync(
        CancellationToken cancellationToken = default)
    {
        using var handler = new HttpClientHandler { UseProxy = false, AllowAutoRedirect = false };
        using var http = new HttpClient(handler) { Timeout = TimeSpan.FromSeconds(8) };

        var manifestBytes = await GetBoundedAsync(http, $"{ApiRoot}/catalog/manifest", 65536, cancellationToken);
        using var manifestDoc = JsonDocument.Parse(manifestBytes, new JsonDocumentOptions { MaxDepth = 12 });
        var manifest = manifestDoc.RootElement;
        var version = RequiredString(manifest, "catalogVersion", 32);
        if (!IsVersion(version) ||
            RequiredString(manifest, "component", 64) != "ApplicationOntology" ||
            RequiredString(manifest, "artifactType", 32) != "catalog-json" ||
            RequiredString(manifest, "downloadUrl", 512) != $"{ApiRoot}/catalog/download/{version}")
            throw new FormatException("Invalid ApplicationOntology manifest");

        var catalogBytes = await GetBoundedAsync(http,
            $"{ApiRoot}/catalog/download/{version}", 128 * 1024, cancellationToken);
        if (manifest.GetProperty("sizeBytes").GetInt64() != catalogBytes.Length ||
            !HashEquals(manifest.GetProperty("sha256").GetString(), catalogBytes))
            throw new FormatException("ApplicationOntology catalog integrity mismatch");

        var approvalsBytes = await GetBoundedAsync(http,
            $"{ApiRoot}/identity/approvals", 128 * 1024, cancellationToken);
        var target = Parse(manifestBytes, catalogBytes, approvalsBytes);
        return (version, target);
    }

    internal static ApprovedOntologyTarget Parse(
        byte[] manifestBytes,
        byte[] catalogBytes,
        byte[] approvalsBytes)
    {
        using var manifestDoc = JsonDocument.Parse(manifestBytes, new JsonDocumentOptions { MaxDepth = 12 });
        using var catalogDoc = JsonDocument.Parse(catalogBytes, new JsonDocumentOptions { MaxDepth = 20 });
        using var approvalsDoc = JsonDocument.Parse(approvalsBytes, new JsonDocumentOptions { MaxDepth = 16 });
        var manifest = manifestDoc.RootElement;
        var catalog = catalogDoc.RootElement;
        var approvals = approvalsDoc.RootElement;
        var version = RequiredString(manifest, "catalogVersion", 32);

        if (!IsVersion(version) ||
            RequiredString(manifest, "component", 64) != "ApplicationOntology" ||
            RequiredString(manifest, "artifactType", 32) != "catalog-json" ||
            RequiredString(manifest, "downloadUrl", 512) != $"{ApiRoot}/catalog/download/{version}" ||
            manifest.GetProperty("sizeBytes").GetInt64() != catalogBytes.Length ||
            !HashEquals(manifest.GetProperty("sha256").GetString(), catalogBytes) ||
            RequiredString(catalog, "catalogVersion", 32) != version ||
            RequiredString(approvals, "catalogVersion", 32) != version ||
            !approvals.GetProperty("ok").GetBoolean())
            throw new FormatException("Ontology API version or integrity mismatch");

        var entries = catalog.GetProperty("entries");
        var approvalsById = new Dictionary<string, JsonElement>(StringComparer.Ordinal);
        foreach (var approval in approvals.GetProperty("games").EnumerateArray())
        {
            var id = RequiredString(approval, "gameId", 128);
            if (!approvalsById.TryAdd(id, approval))
                throw new FormatException("Duplicate ontology approval");
        }

        var names = new HashSet<string>(StringComparer.OrdinalIgnoreCase);
        var catalogIds = new HashSet<string>(StringComparer.Ordinal);
        ApprovedOntologyTarget? selected = null;
        int count = 0;
        foreach (var entry in entries.EnumerateArray())
        {
            count++;
            var id = RequiredString(entry, "gameId", 128);
            if (!catalogIds.Add(id))
                throw new FormatException("Duplicate ontology game identity");
            var displayName = RequiredString(entry, "displayName", 256);
            var executableNames = entry.GetProperty("executableNames").EnumerateArray()
                .Select(x => x.GetString() ?? throw new FormatException("Invalid executable name"))
                .ToArray();
            if (executableNames.Length == 0 || executableNames.Length > 128 ||
                executableNames.Any(x => !ValidExecutableName(x) || !names.Add(x)))
                throw new FormatException("Invalid or ambiguous executable name");

            var hashes = entry.GetProperty("sha256").EnumerateArray()
                .Select(x => NormalizeHash(x.GetString())).ToArray();
            var renderApis = entry.GetProperty("renderApis").EnumerateArray()
                .Select(x => x.GetString() ?? throw new FormatException("Invalid render API"))
                .ToArray();
            if (hashes.Distinct(StringComparer.Ordinal).Count() != hashes.Length ||
                renderApis.Distinct(StringComparer.Ordinal).Count() != renderApis.Length)
                throw new FormatException("Duplicate ontology identity data");

            if (id != GameId)
                continue;

            if (!approvalsById.TryGetValue(id, out var approval) ||
                !approval.GetProperty("discovered").GetBoolean() ||
                !approval.GetProperty("attachEligible").GetBoolean() ||
                RequiredString(approval, "identityStatus", 32) != "pinned" ||
                RequiredString(approval, "attachRoute", 16) != "d3d11" ||
                renderApis.Length != 1 || renderApis[0] != "d3d11" ||
                hashes.Length == 0 ||
                RequiredString(entry.GetProperty("identity"), "status", 32) != "pinned")
                throw new FormatException("SMASH LEGENDS is not approved for this DX11 Hook");

            var evidence = entry.GetProperty("identity").GetProperty("evidence").EnumerateArray()
                .Where(x => executableNames.Contains(
                    RequiredString(x, "executableName", 260), StringComparer.OrdinalIgnoreCase))
                .Select(x => (Hash: NormalizeHash(x.GetProperty("hash").GetString()),
                    Size: x.GetProperty("sizeBytes").GetInt64()))
                .Where(x => x.Size > 0 && hashes.Contains(x.Hash, StringComparer.Ordinal))
                .ToArray();
            if (evidence.Length == 0)
                throw new FormatException("Pinned game identity has no matching evidence");

            selected = new ApprovedOntologyTarget(id, displayName, executableNames,
                hashes, evidence[0].Size, "d3d11");
        }

        if (count != manifest.GetProperty("gameCount").GetInt32() ||
            approvalsById.Count != count ||
            approvalsById.Keys.Any(id => !catalogIds.Contains(id)) ||
            selected is null)
            throw new FormatException("Ontology catalog and approvals do not agree");
        return selected;
    }

    private static async Task<byte[]> GetBoundedAsync(
        HttpClient http, string url, int maximumBytes, CancellationToken cancellationToken)
    {
        using var response = await http.GetAsync(url, HttpCompletionOption.ResponseHeadersRead, cancellationToken);
        var contentLength = response.Content.Headers.ContentLength;
        if (!response.IsSuccessStatusCode || response.Headers.Location is not null ||
            (contentLength.HasValue && contentLength.Value > maximumBytes))
            throw new HttpRequestException("Ontology API request failed or exceeded its bounds");
        await using var stream = await response.Content.ReadAsStreamAsync(cancellationToken);
        using var output = new MemoryStream();
        var buffer = new byte[4096];
        int read;
        while ((read = await stream.ReadAsync(buffer, cancellationToken)) > 0)
        {
            if (output.Length + read > maximumBytes)
                throw new FormatException("Ontology API response too large");
            output.Write(buffer, 0, read);
        }
        return output.ToArray();
    }

    private static bool HashEquals(string? expected, ReadOnlySpan<byte> bytes)
    {
        try { return NormalizeHash(expected) == Convert.ToHexString(SHA256.HashData(bytes)); }
        catch (FormatException) { return false; }
    }

    private static string NormalizeHash(string? value)
    {
        if (value is null || value.Length != 64 || !value.All(Uri.IsHexDigit))
            throw new FormatException("Invalid SHA-256");
        return value.ToUpperInvariant();
    }

    private static string RequiredString(JsonElement element, string property, int maximumLength)
    {
        var value = element.GetProperty(property).GetString();
        if (string.IsNullOrWhiteSpace(value) || value.Length > maximumLength ||
            value.Any(char.IsControl))
            throw new FormatException($"Invalid ontology field: {property}");
        return value;
    }

    private static bool ValidExecutableName(string value) =>
        value.Length is > 4 and <= 260 &&
        value.EndsWith(".exe", StringComparison.OrdinalIgnoreCase) &&
        !value.Any(c => char.IsControl(c) || c is '/' or '\\' or ':');

    private static bool IsVersion(string value) =>
        value.Split('.').Length == 3 &&
        value.Split('.').All(part => part.Length > 0 && part.All(char.IsAsciiDigit));
}
