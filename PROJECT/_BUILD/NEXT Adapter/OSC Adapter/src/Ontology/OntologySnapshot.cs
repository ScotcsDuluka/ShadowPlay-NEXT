// Container User owns game discovery; Adapter consumes typed, read-only metadata.
// This module does not attach to a process or treat a catalog hint as verified API.
using System.Text.Json;
namespace NvidiaOscAdapterHost;
internal sealed record OntologySnapshot(ulong Generation,int? Pid,string? GameId,string? DisplayName,
    string? CatalogVersion,string[] RenderApiHints,bool IdentityVerified,bool HookReady,string RenderMode)
{
    internal static OntologySnapshot Parse(string text)
    {
        if (text.Length > 65536) throw new FormatException("snapshot too large");
        using var doc=JsonDocument.Parse(text,new JsonDocumentOptions{MaxDepth=16});
        var value=doc.RootElement;
        if(value.GetProperty("schemaVersion").GetInt32()!=1)throw new FormatException("schema");
        ulong generation=value.GetProperty("generation").GetUInt64();
        if(value.GetProperty("renderMode").GetString()!="desktop"||value.GetProperty("hookReady").GetBoolean())
            throw new FormatException("unqualified mode");
        var game=value.GetProperty("foregroundGame");
        if(game.ValueKind==JsonValueKind.Null)return new(generation,null,null,null,null,[],false,false,"desktop");
        if(game.GetProperty("status").GetString()!="matched"||game.GetProperty("attachmentAuthorized").GetBoolean()||
           game.GetProperty("renderApiConfirmed").GetBoolean()||game.GetProperty("identityVerified").GetBoolean())
            throw new FormatException("unverified catalog state");
        int pid=game.GetProperty("pid").GetInt32();if(pid<=0)throw new FormatException("pid");
        string Bounded(string key,int max){var s=game.GetProperty(key).GetString();if(string.IsNullOrWhiteSpace(s)||s.Length>max||s.Any(char.IsControl))throw new FormatException(key);return s;}
        var hints=game.GetProperty("renderApis").EnumerateArray().Select(x=>x.GetString()??"").Distinct().ToArray();
        if(hints.Length>6||hints.Any(x=>x is not ("d3d9" or "d3d10" or "d3d11" or "d3d12" or "vulkan" or "opengl")))throw new FormatException("render hints");
        return new(generation,pid,Bounded("gameId",128),Bounded("displayName",256),Bounded("catalogVersion",32),hints,false,false,"desktop");
    }
}
internal sealed class OntologyState
{
    internal OntologySnapshot? Current {get;private set;}
    internal bool Accept(OntologySnapshot next){
        if(Current is not null&&next.Generation<=Current.Generation)return false;
        Current=next;return true;
    }
    // When the connection is replaced or lost, discard stale process state.
    internal void Disconnect()=>Current=null;
}

// A fixed local read-only endpoint. Disconnection never enables Hook Mode.
internal static class OntologyClient
{
    // Container owns the foreground generation; no local scan or periodic game polling.
    internal static async Task WatchAsync(CancellationToken ct)
    {
        using var handler=new HttpClientHandler{UseProxy=false,AllowAutoRedirect=false};
        using var http=new HttpClient(handler){Timeout=TimeSpan.FromSeconds(20)};
        var state=new OntologyState();
        while(!ct.IsCancellationRequested){
            try{
                using var req=state.Current is { } known
                    ? new HttpRequestMessage(HttpMethod.Post,"http://127.0.0.1:59012/v1/ontology/foreground/watch"){
                        Content=new StringContent(JsonSerializer.Serialize(new{knownGeneration=known.Generation}),System.Text.Encoding.UTF8,"application/json")}
                    : new HttpRequestMessage(HttpMethod.Get,"http://127.0.0.1:59012/v1/ontology/foreground");
                using var response=await http.SendAsync(req,HttpCompletionOption.ResponseHeadersRead,ct);
                response.EnsureSuccessStatusCode();
                var next=await ParseResponse(response,ct);
                if(state.Accept(next))Console.WriteLine(JsonSerializer.Serialize(next));
            }catch(OperationCanceledException) when(ct.IsCancellationRequested){break;}
            catch(Exception){
                if(state.Current!=null)Console.WriteLine("{\"state\":\"disconnected\",\"hookReady\":false}");
                state.Disconnect();await Task.Delay(TimeSpan.FromSeconds(2),ct);
            }
        }
    }
    private static async Task<OntologySnapshot> ParseResponse(HttpResponseMessage response,CancellationToken cancellationToken)
    {
        if(response.Content.Headers.ContentLength>65536)throw new FormatException("snapshot too large");
        await using var stream=await response.Content.ReadAsStreamAsync(cancellationToken);
        using var output=new MemoryStream();var buffer=new byte[4096];int count;
        while((count=await stream.ReadAsync(buffer,cancellationToken))>0){if(output.Length+count>65536)throw new FormatException("snapshot too large");output.Write(buffer,0,count);}
        return OntologySnapshot.Parse(new System.Text.UTF8Encoding(false,true).GetString(output.ToArray()));
    }
    internal static async Task<OntologySnapshot> ReadAsync(CancellationToken cancellationToken=default)
    {
        using var handler=new HttpClientHandler{UseProxy=false,AllowAutoRedirect=false};
        using var http=new HttpClient(handler){Timeout=TimeSpan.FromSeconds(2)};
        using var response=await http.GetAsync("http://127.0.0.1:59012/v1/ontology/foreground",HttpCompletionOption.ResponseHeadersRead,cancellationToken);
        response.EnsureSuccessStatusCode();
        if(response.Content.Headers.ContentLength>65536)throw new FormatException("snapshot too large");
        await using var stream=await response.Content.ReadAsStreamAsync(cancellationToken);
        using var output=new MemoryStream();
        var buffer=new byte[4096];int count;
        while((count=await stream.ReadAsync(buffer,cancellationToken))>0){
            if(output.Length+count>65536)throw new FormatException("snapshot too large");
            output.Write(buffer,0,count);
        }
        return OntologySnapshot.Parse(new System.Text.UTF8Encoding(false,true).GetString(output.ToArray()));
    }
}
