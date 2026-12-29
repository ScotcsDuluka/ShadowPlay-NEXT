using System.Diagnostics;
using System.Text.Json;
namespace NvidiaOscAdapterHost;

// Explicit validation entry point only. The Adapter owns the child and its
// inherited stdio channel. No discovery, remote load, or foreign process access.
internal static class OwnedSessionRunner
{
    internal static async Task<OwnedSessionStatus> RunAsync(CancellationToken cancellationToken)
    {
        var exe=Path.Combine(AppContext.BaseDirectory,"Validation","next_host_frame_publisher_ipc_check.exe");
        if(!File.Exists(exe))throw new FileNotFoundException("Owned DX11 validation component is missing",exe);
        using var deadline=CancellationTokenSource.CreateLinkedTokenSource(cancellationToken);
        deadline.CancelAfter(TimeSpan.FromSeconds(20));var ct=deadline.Token;
        var c=new OwnedSessionCoordinator(sessionTimeout:TimeSpan.FromSeconds(10));
        using var p=new Process{StartInfo=new ProcessStartInfo(exe){WorkingDirectory=Path.GetDirectoryName(exe)!,UseShellExecute=false,CreateNoWindow=true,RedirectStandardInput=true,RedirectStandardOutput=true,RedirectStandardError=true}};
        p.StartInfo.ArgumentList.Add("--adapter-session");
        if(!p.Start())throw new InvalidOperationException("Owned validation launch failed");
        var errors=p.StandardError.ReadToEndAsync(ct);OwnedSessionLease lease=default;int step=0;int lines=0;
        try {
            while(await p.StandardOutput.ReadLineAsync(ct) is { } line){
                if(++lines>64||line.Length>4096)throw new FormatException("validation output limit");
                if(!line.StartsWith('{'))continue;
                using var doc=JsonDocument.Parse(line,new JsonDocumentOptions{MaxDepth=8});var v=doc.RootElement;
                var kind=v.GetProperty("kind").GetString();
                if(step==0&&kind=="adapter"){
                    lease=c.BeginOwned(new(v.GetProperty("low").GetUInt32(),v.GetProperty("high").GetInt32()));
                    await p.StandardInput.WriteLineAsync(lease.SessionId.ToString("D"));await p.StandardInput.FlushAsync(ct);step++;continue;
                }
                if(step==0||v.GetProperty("sessionId").GetGuid()!=lease.SessionId||c.ExpireIfDue())throw new InvalidOperationException("stale validation session");
                ulong generation=v.GetProperty("generation").GetUInt64();
                bool accepted=step switch {
                    1 when kind=="host-offer"=>c.Offer(lease,new(lease.SessionId,generation,v.GetProperty("sequence").GetUInt64(),v.GetProperty("width").GetUInt32(),v.GetProperty("height").GetUInt32(),new(v.GetProperty("low").GetUInt32(),v.GetProperty("high").GetInt32()),v.GetProperty("visible").GetBoolean())),
                    2 when kind=="consumer-bound"=>c.ConfirmConsumerBound(lease,generation,new(v.GetProperty("low").GetUInt32(),v.GetProperty("high").GetInt32()),v.GetProperty("width").GetUInt32(),v.GetProperty("height").GetUInt32()),
                    3 when kind=="present-ack"=>c.AcknowledgePresent(lease,generation,v.GetProperty("sequence").GetUInt64(),v.GetProperty("drawn").GetBoolean()),
                    _=>false
                };
                if(!accepted)throw new InvalidOperationException("invalid validation event order or identity");step++;
            }
            await p.WaitForExitAsync(ct);await errors;
            var proof=c.Status;
            if(p.ExitCode!=0||step!=4||!proof.QualifiedOwnedFrame)throw new InvalidOperationException("DX11 frame proof incomplete");
            return proof;
        } finally {
            if(!p.HasExited){try{p.Kill(entireProcessTree:true);}catch(InvalidOperationException){}}
            if(lease.SessionId!=Guid.Empty)c.Stop(lease);
            try{await errors;}catch(OperationCanceledException){}
        }
    }
}