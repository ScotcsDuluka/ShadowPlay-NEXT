using System.Security.Cryptography;
using System.Text.Json;

const string version = "1.2.10";
const string gameId = "5minlab.smash-legends";
const string executable = "Smash_Legends.exe";
const string imageHash = "AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA";

static void Check(bool condition, string message)
{
    if (!condition) throw new InvalidOperationException(message);
}

static (byte[] Manifest, byte[] Catalog, byte[] Approvals) Payload(
    bool attachEligible = true,
    string route = "d3d11",
    string approvalVersion = version,
    string evidenceHash = imageHash)
{
    var catalog = JsonSerializer.SerializeToUtf8Bytes(new
    {
        catalogVersion = version,
        entries = new[]
        {
            new
            {
                gameId,
                displayName = "SMASH LEGENDS",
                executableNames = new[] { executable },
                renderApis = new[] { "d3d11" },
                sha256 = new[] { imageHash },
                identity = new
                {
                    status = "pinned",
                    evidence = new[]
                    {
                        new { hash = evidenceHash, executableName = executable, sizeBytes = 666624 }
                    }
                }
            }
        }
    });
    var manifest = JsonSerializer.SerializeToUtf8Bytes(new
    {
        component = "ApplicationOntology",
        artifactType = "catalog-json",
        catalogVersion = version,
        sizeBytes = catalog.Length,
        gameCount = 1,
        sha256 = Convert.ToHexString(SHA256.HashData(catalog)).ToLowerInvariant(),
        downloadUrl = $"https://nv-ontology.pages.dev/api/v1/catalog/download/{version}"
    });
    var approvals = JsonSerializer.SerializeToUtf8Bytes(new
    {
        catalogVersion = approvalVersion,
        ok = true,
        games = new[]
        {
            new
            {
                gameId,
                discovered = true,
                identityStatus = "pinned",
                attachRoute = route,
                attachEligible
            }
        }
    });
    return (manifest, catalog, approvals);
}

static void Reject((byte[] Manifest, byte[] Catalog, byte[] Approvals) payload)
{
    bool rejected = false;
    try
    {
        OntologyCatalog.Parse(payload.Manifest, payload.Catalog, payload.Approvals);
    }
    catch (Exception error) when (error is FormatException or JsonException or InvalidOperationException)
    {
        rejected = true;
    }
    Check(rejected, "Invalid approval payload was accepted");
}

var valid = Payload();
var target = OntologyCatalog.Parse(valid.Manifest, valid.Catalog, valid.Approvals);
Check(target.GameId == gameId && target.RenderApi == "d3d11", "approved target was not resolved");
Check(target.Sha256.SequenceEqual(new[] { imageHash }) && target.ImageSize == 666624,
    "pinned executable identity was not preserved");

Reject(Payload(attachEligible: false));
Reject(Payload(route: "d3d12"));
Reject(Payload(approvalVersion: "1.2.9"));
Reject(Payload(evidenceHash: "B".PadLeft(64, 'B')));

var tampered = Payload();
tampered.Catalog[0] ^= 0x01;
Reject(tampered);

Console.WriteLine("PASS: API approval, route, version, pinned SHA evidence, and catalog integrity gates.");
