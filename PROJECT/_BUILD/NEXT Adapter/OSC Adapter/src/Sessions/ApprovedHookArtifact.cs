using System.Security.Cryptography;
namespace NvidiaOscAdapterHost;

// The approval describes an exact artifact, not a filename-only permission.
// The verifier does not load any process, modify files, or enable Hook Mode.
internal sealed record ApprovedHookStatus(string GameId,string FileName,string ExpectedSha256,string? ActualSha256,
    bool ArtifactVerified,bool LiveAttachmentReady,string Reason);
internal static class ApprovedHookArtifact
{
    internal const string FileName="OSC Adapter Hook.dll";
    internal const string Sha256="3A1C4327ECA7A0B28E9873D5589C130B03E1A467BFE02495201EDE8DF58BC2DB";
    internal const long ExpectedLength=760832;
    internal static ApprovedHookStatus Verify(string baseDirectory)
    {
        const string game="5minlab.smash-legends";
        string path=Path.Combine(baseDirectory,"Validation","SL-Approval",FileName);
        try {
            using var f=new FileStream(path,FileMode.Open,FileAccess.Read,FileShare.Read);
            if(f.Length!=ExpectedLength)return new(game,FileName,Sha256,null,false,false,"artifact-size-mismatch");
            string actual=Convert.ToHexString(SHA256.HashData(f));
            bool match=string.Equals(actual,Sha256,StringComparison.Ordinal);
            return new(game,FileName,Sha256,actual,match,false,match?"awaiting-compatible-approved-loader":"artifact-sha256-mismatch");
        }catch(FileNotFoundException){return new(game,FileName,Sha256,null,false,false,"artifact-missing");}
        catch(DirectoryNotFoundException){return new(game,FileName,Sha256,null,false,false,"artifact-missing");}
        catch(IOException){return new(game,FileName,Sha256,null,false,false,"artifact-unavailable");}
        catch(UnauthorizedAccessException){return new(game,FileName,Sha256,null,false,false,"artifact-unavailable");}
    }
}