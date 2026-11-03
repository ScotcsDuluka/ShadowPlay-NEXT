using DulukaEngine.Encoder;

/// <summary>Independent concurrent audio/video producers -> one native writer,
/// with real NVENC video packets and test-only synthesized audio.</summary>
internal static class NativeNvencAvSerializedWorkerTests
{
    private const long Epoch=100_000_000;
    private static short[] Pcm(int index)
    {
        var pcm=new short[2048];
        for(int i=0;i<1024;i++)
        {
            double t=(index*1024.0+i)/48000.0;
            pcm[i*2]=(short)(6000*Math.Sin(2*Math.PI*440*t));
            pcm[i*2+1]=(short)(6000*Math.Sin(2*Math.PI*660*t));
        }
        return pcm;
    }
    public static void Run(string runDirectory,
        IReadOnlyList<(PacketMetadata Meta,byte[] Payload)> frames,
        byte[] headers,Action<bool,string> check)
    {
        var dir=Path.Combine(runDirectory,"serialized-worker");
        Directory.CreateDirectory(dir);
        using(var worker=new NativeNvencAvSerializedWorker(dir,"dual-producer",headers))
        {
            var video=Task.Run(async()=>{
                for(int i=0;i<frames.Count;i++)
                {
                    var item=frames[i];
                    await worker.QueueVideo(item.Meta,item.Payload,1,i,
                        Epoch+item.Meta.PresentationTimestampTicks);
                }
            });
            var audio=Task.Run(async()=>{
                for(int i=0;i<19;i++)
                {
                    long time=Epoch+(long)Math.Round(
                        (decimal)i*1024*10_000_000/48000,
                        MidpointRounding.AwayFromZero);
                    await worker.QueuePcm(Pcm(i),i,(long)i*1024,time);
                }
            });
            Task.WhenAll(video,audio).GetAwaiter().GetResult();
            check(video.IsCompletedSuccessfully&&audio.IsCompletedSuccessfully,
                "two independent producer Tasks submitted all NVENC/AAC packet data");
            string result=worker.CompleteAndVerifyAsync(check).GetAwaiter().GetResult();
            check(File.Exists(result)&&result.EndsWith("verified-test-only.mp4") &&
                  worker.LastVerifiedPath==result,
                "single dedicated writer published only fully native-verified two-track MP4");
            bool refused=false;
            try { worker.QueuePcm(Pcm(0),0,0,Epoch); }
            catch(InvalidOperationException){refused=true;}
            check(refused,"serialized native writer rejects late packets after verification");
        }
        string retained=Path.Combine(dir,"dual-producer.verified-test-only.mp4");
        check(File.Exists(retained),
            "verified MP4 survives worker teardown with COM resources released");
        // Releasing a Worker without Finish must not leave an MP4 behind.
        using(var unfinished=new NativeNvencAvSerializedWorker(dir,"unfinished",headers,
            capacity:2))
        {
            unfinished.QueueVideo(frames[0].Meta,frames[0].Payload,1,0,Epoch)
                .GetAwaiter().GetResult();
        }
        check(!File.Exists(Path.Combine(dir,"unfinished.staging-test-only.mp4")) &&
              !File.Exists(Path.Combine(dir,"unfinished.verified-test-only.mp4")),
            "disposed unfinished multi-producer worker deletes partial native MP4");

        // Fault on the writer must reach the producer and prevent publish.
        using(var faulted=new NativeNvencAvSerializedWorker(dir,"bad-source",headers))
        {
            faulted.QueueVideo(frames[0].Meta,frames[0].Payload,1,0,Epoch)
                .GetAwaiter().GetResult();
            bool propagated=false;
            try
            {
                faulted.QueueVideo(frames[0].Meta,frames[0].Payload,1,0,Epoch)
                    .GetAwaiter().GetResult();
            }
            catch(InvalidDataException){propagated=true;}
            check(propagated,
                "native queue forwards duplicate H264 validation failure to producer");
        }
        check(!File.Exists(Path.Combine(dir,"bad-source.staging-test-only.mp4")) &&
              !File.Exists(Path.Combine(dir,"bad-source.verified-test-only.mp4")),
            "writer-thread fatal packet error leaves no published test MP4");

        Console.WriteLine("AORUS_NATIVE_NVENC_AV_SERIALIZED_WORKER_PASS"+
            " video_producers=1 audio_producers=1 writer_threads=1"+
            " video_frames=12 audio_blocks=19 native_decode=true"+
            " no_live_devices=true ffmpeg_runtime=false production=false");
    }
}
