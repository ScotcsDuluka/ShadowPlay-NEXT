using System.Diagnostics;
using System.Reflection;
using System.Security.Cryptography;
using DulukaEngine.Encoder;
using DulukaEngine.Encoder.Nvenc;
using DulukaEngine.Video;

// Dedicated external regression harness. Runs real NVENC on synthetic D3D11
// frames, then reuses 12 owned H264 AU buffers across isolated MF sessions.
// NO real Desktop Duplication, WASAPI devices, Screen/Audio capture, FFmpeg,
// Production NvCapture or NodeAPI. Never writes outside the evidence directory.
if(args.Length!=1)throw new ArgumentException("expected absolute unique test evidence directory");
string root=Path.GetFullPath(args[0]);
if(Directory.Exists(root)&&Directory.EnumerateFileSystemEntries(root).Any())
    throw new IOException("native_chaos_evidence_directory_not_empty");
Directory.CreateDirectory(root);
int checks=0;
void Ok(bool result,string name)
{
    if(!result)throw new InvalidDataException("CHAOS_TEST_FAIL "+name);
    Console.WriteLine("PASS "+name);
    Interlocked.Increment(ref checks);
}
var timer=Stopwatch.StartNew();
var assembly=typeof(NvencEncoderBackend).Assembly;
var fixture=assembly.GetType("DulukaEngine.Encoder.Tests.Lifecycle.NvencNativeFaultTests",true)!;
MethodInfo Method(string name)=>fixture.GetMethod(name,BindingFlags.NonPublic|BindingFlags.Static)
  ??throw new MissingMethodException(fixture.FullName,name);
object? Invoke(string method,params object?[] arguments)
{
    try{return Method(method).Invoke(null,arguments);}
    catch(TargetInvocationException error) when(error.InnerException is not null)
    {throw error.InnerException;}
}
// Environment gate: probes the REAL native NVENC runtime; on machines without
// one this dedicated harness must SKIP truthfully, never crash with an
// unhandled Friend SkipException.
try
{
    Invoke("Test_HardwareGate");
}
catch(Exception gateError) when(gateError.GetType().Name=="SkipException")
{
    Console.WriteLine("AORUS_NATIVE_AV_CONCURRENT_SESSION_CHAOS_SKIP reason="+
        gateError.Message+" hardware_nvenc=false full_decode_native=false"+
        " ffmpeg_runtime=false live_desktop=false wasapi_opened=false production=false");
    return 0;
}
Ok(true,"real NVENC adapter and native encode API available on AORUS");
var config=(EncoderConfig)Invoke("ValidSmallConfig")!;
var frames=new List<(PacketMetadata Meta,byte[] Payload)>();
var nal=new NvencH264PacketGate();
using(var encoder=(NvencEncoderBackend)Invoke("NewBackend",(object)Array.Empty<Action<string>>())!)
{
    encoder.Initialize(config);
    encoder.Start();
    try
    {
        using var gpu=(IDisposable)Invoke("CreateDevice")!;
        for(int i=0;i<12;i++)
        {
            using var input=(IVideoFrame)Invoke("CreateSharedFrame",gpu,640,480,(long)i)!;
            EncodedPacket? output=null;
            bool encoded=encoder.Encode(input,ref output);
            Ok(encoded&&output is not null&&output.PayloadLength>0,
                "NVENC synthetic texture submitted and compressed frame "+i);
            try
            {
                nal.Validate(output!.Metadata,output.Payload.AsSpan(0,output.PayloadLength));
                frames.Add((output.Metadata,output.Payload.AsSpan(0,output.PayloadLength).ToArray()));
            }
            finally{output!.Dispose();}
        }
        int delayed=encoder.Flush(p=>{try{throw new InvalidDataException(
            "unexpected delayed packet; test needs bounded synchronous mode");}
            finally{p.Dispose();}});
        Ok(delayed==0&&frames.Count==12,
            "all 12 NVENC access units delivered without unaccounted delayed packets");
    }
    finally{encoder.Stop();}
}
Ok(nal.HasCodecHeaders&&nal.AcceptedPackets==12,
    "H264 SPS/PPS and ordered real NVENC access units verified");
byte[] headers=nal.GetAnnexBSequenceHeader();

static short[] Tone(int index)
{
    short[] pcm=new short[2048];
    for(int i=0;i<1024;i++)
    {
        double t=(index*1024.0+i)/48000.0;
        pcm[i*2]=(short)(4000*Math.Sin(2*Math.PI*440*t));
        pcm[i*2+1]=(short)(4000*Math.Sin(2*Math.PI*660*t));
    }
    return pcm;
}
const long Epoch=100_000_000;
static long AudioPts(int index)=>Epoch+
    (long)Math.Round((decimal)index*1024*10_000_000/48000,
        MidpointRounding.AwayFromZero);

async Task<string> ParallelSession(string name,int capacity)
{
    string path=Path.Combine(root,name);
    Directory.CreateDirectory(path);
    using var worker=new NativeNvencAvSerializedWorker(path,"recording",headers,capacity);
    var vp=Task.Run(async()=>{
        for(int i=0;i<frames.Count;i++)
        {
            var frame=frames[i];
            byte[] borrowed=frame.Payload.ToArray();
            Task queued=worker.QueueVideo(frame.Meta,borrowed,1,i,
                Epoch+frame.Meta.PresentationTimestampTicks);
            Array.Fill(borrowed,(byte)0xFF); // producer immediately reuses its buffer
            await queued.WaitAsync(TimeSpan.FromSeconds(10));
        }
    });
    var ap=Task.Run(async()=>{
        for(int i=0;i<19;i++)
        {
            short[] borrowed=Tone(i);
            Task queued=worker.QueuePcm(borrowed,i,(long)i*1024,AudioPts(i));
            Array.Fill(borrowed,(short)0); // producer immediately reuses its buffer
            await queued.WaitAsync(TimeSpan.FromSeconds(10));
        }
    });
    await Task.WhenAll(vp,ap).WaitAsync(TimeSpan.FromSeconds(30));
    Ok(worker.MaxQueueLengthSeen<=capacity &&
       worker.MaxQueueLengthSeen>=0,
       name+" bounded queue never exceeds declared capacity="+capacity);
    string verified=await worker.CompleteAndVerifyAsync((success,why)=>{
        if(!success)throw new InvalidDataException("native_full_decode:"+why);
    }).WaitAsync(TimeSpan.FromSeconds(30));
    Ok(File.Exists(verified)&&worker.LastVerifiedPath==verified&&
       !File.Exists(Path.Combine(path,"recording.staging-test-only.mp4")),
        name+" publishes only full Native-verified A/V file");
    return verified;
}
var parallel=await Task.WhenAll(
    ParallelSession("session-a",2),
    ParallelSession("session-b",3)).WaitAsync(TimeSpan.FromSeconds(50));
Ok(parallel.Length==2 && parallel.Distinct(StringComparer.OrdinalIgnoreCase).Count()==2,
    "two independent Native RecordingSessions verified simultaneously");
long aLen=new FileInfo(parallel[0]).Length,bLen=new FileInfo(parallel[1]).Length;
Ok(aLen>1000&&bLen>1000&&aLen<1_000_000&&bLen<1_000_000,
    "two concurrent Native H264 + AAC outputs have bounded nonempty payloads");
foreach(string file in parallel)
    NativeMfTwoTrackDecodeEvidence.Verify(file,Ok);
var pcmA=NativePcmSignalEvidence.Verify(parallel[0],Ok);
var pcmB=NativePcmSignalEvidence.Verify(parallel[1],Ok);
Ok(pcmA.Frames==19456 && pcmB.Frames==19456 && pcmA.Sha==pcmB.Sha,
    "two independent Native AAC sessions decode identical non-silent PCM, proving deterministic queued buffer ownership");
Ok(Directory.GetFiles(root,"*.staging-test-only.mp4",SearchOption.AllDirectories).Length==0,
    "parallel video/audio Session completion leaves no unverified staging files");

// Force producer-facing fatal error and verify bounded worker shutdown, clean
// stage, and no publication.  No fault-injection into NVIDIA driver itself.
string faultDir=Path.Combine(root,"fault-propagation");
Directory.CreateDirectory(faultDir);
using(var worker=new NativeNvencAvSerializedWorker(faultDir,"bad",headers,capacity:2))
{
    await worker.QueueVideo(frames[0].Meta,frames[0].Payload,1,0,Epoch)
        .WaitAsync(TimeSpan.FromSeconds(10));
    bool fault=false;
    try
    {
        await worker.QueueVideo(frames[0].Meta,frames[0].Payload,1,0,Epoch)
            .WaitAsync(TimeSpan.FromSeconds(10));
    }
    catch(InvalidDataException){fault=true;}
    Ok(fault,"duplicate H264 source frame produces a visible producer failure");
    bool closed=false;
    try{_ = worker.QueuePcm(Tone(0),0,0,Epoch);}
    catch(InvalidOperationException){closed=true;}
    Ok(closed,"failed writer terminates its input queue and rejects fresh packets");
}
Ok(!Directory.EnumerateFiles(faultDir,"*.mp4").Any(),
    "fatal packet error never retains incomplete or Verified MP4");

// Verify disposal without Finish only cleans stage, even with 1 video packet.
string cancelledDir=Path.Combine(root,"unfinished");
Directory.CreateDirectory(cancelledDir);
using(var worker=new NativeNvencAvSerializedWorker(cancelledDir,"aborted",headers,2))
{
    await worker.QueueVideo(frames[0].Meta,frames[0].Payload,1,0,Epoch)
        .WaitAsync(TimeSpan.FromSeconds(10));
}
Ok(!Directory.EnumerateFiles(cancelledDir,"*.mp4").Any(),
    "unfinished native single-writer is disposed without any media publication");

Ok(timer.Elapsed<TimeSpan.FromSeconds(100),
    "two-session hardware Native A/V regression terminates within CPU/time budget");
var hashes=parallel.Select(p=>Convert.ToHexString(SHA256.HashData(File.ReadAllBytes(p)))).ToArray();
Console.WriteLine("AORUS_NATIVE_AV_CONCURRENT_SESSION_CHAOS_PASS checks="+checks+
    " sessions=2 video_per_session=12 pcm_per_session=19"+
    " hardware_nvenc=true full_decode_native=true max_queue=3"+
    " ffmpeg_runtime=false live_desktop=false wasapi_opened=false"+
    " production=false elapsed_ms="+timer.ElapsedMilliseconds);
Console.WriteLine("SESSION_SHA256_A="+hashes[0]);
Console.WriteLine("SESSION_SHA256_B="+hashes[1]);
return 0;
