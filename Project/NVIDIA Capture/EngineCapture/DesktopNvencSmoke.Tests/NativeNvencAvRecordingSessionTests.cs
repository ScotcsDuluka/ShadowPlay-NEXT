using DulukaEngine.Encoder;

/// <summary>
/// Test-only end-to-end lifecycle exercises with real NVENC encoded frames
/// and synthetic PCM. Does not record the screen or read audio devices.
/// No FFmpeg executable is used by the Native RecordingSession itself.
/// </summary>
internal static class NativeNvencAvRecordingSessionTests
{
    private const long Epoch=100_000_000;
    private static short[] Tone(int index)
    {
        var samples=new short[2048];
        for(int n=0;n<1024;n++)
        {
            double t=(index*1024.0+n)/48000.0;
            samples[n*2]=(short)(6000*Math.Sin(2*Math.PI*440*t));
            samples[n*2+1]=(short)(6000*Math.Sin(2*Math.PI*660*t));
        }
        return samples;
    }
    private static void Fill(NativeNvencAvRecordingSession session,
        IReadOnlyList<(PacketMetadata Meta,byte[] Payload)> frames,
        int maxAudio=19,long audioOffset=0)
    {
        int audioIndex=0;
        for(int i=0;i<frames.Count;i++)
        {
            var packet=frames[i];
            session.SubmitVideo(packet.Meta,packet.Payload,1,i,
                checked(Epoch+packet.Meta.PresentationTimestampTicks));
            while(audioIndex<maxAudio && audioIndex*1024 < (i+1)*1600)
            {
                long pts=Epoch+audioOffset+(long)Math.Round(
                    (decimal)audioIndex*1024*10_000_000/48000,
                    MidpointRounding.AwayFromZero);
                session.SubmitPcm(Tone(audioIndex),audioIndex,
                    (long)audioIndex*1024,pts);
                audioIndex++;
            }
        }
    }
    private static void Rejected(Action action,Action<bool,string> check,string description)
    {
        try
        {
            action();
            throw new Exception("lifecycle_unexpected_accept_"+description);
        }
        catch(Exception ex) when(ex is InvalidDataException or InvalidOperationException)
        {
            check(true,description);
        }
    }
    public static void Run(string directory,string sourceH264,
        string ffmpeg,string ffprobe,
        IReadOnlyList<(PacketMetadata Meta,byte[] Payload)> frames,
        byte[] headers,Action<bool,string> check)
    {
        string run=Path.Combine(directory,"native-session-lifecycle");
        Directory.CreateDirectory(run);
        using(var complete=new NativeNvencAvRecordingSession(run,"full",headers))
        {
            Rejected(()=>complete.SubmitVideo(frames[0].Meta,frames[0].Payload,
                1,0,Epoch),check,"unstarted Native A/V Session refuses NVENC frames");
            complete.Start();
            check(complete.State==NativeNvencAvRecordingSession.Lifecycle.Running,
                "Native A/V Session enters Running only after native MF writer starts");
            Rejected(complete.Start,check,"double Start is forbidden by native session state");
            Fill(complete,frames);
            check(complete.VideoFrames==12&&complete.AudioPackets==19,
                "Native Session streamed all real NVENC frames and PCM blocks");
            string verified=complete.FinishAndVerify(check);
            check(complete.State==NativeNvencAvRecordingSession.Lifecycle.Verified &&
                complete.VerifiedPath==verified && File.Exists(verified),
                "native session transitions Running->Verifying->Verified after full decode");
            IndependentVideoEvidence.Verify(sourceH264,verified,ffmpeg,ffprobe,check,
                withAudio:true);
            Rejected(()=>complete.SubmitPcm(Tone(0),19,19L*1024,Epoch),
                check,"verified Native A/V Session cannot write post-final audio");
        }

        // Media callbacks are independent in real Capture: do not rely on a
        // perfect cross-track alternation. This isolated test pushes all
        // synthetic PCM packets before the NVENC H264 packets while keeping
        // each stream's sequence and shared clock monotonic.
        using(var audioFirst=new NativeNvencAvRecordingSession(run,"audio-first",headers))
        {
            audioFirst.Start();
            for(int i=0;i<19;i++)
            {
                long stamp=Epoch+(long)Math.Round(
                    (decimal)i*1024*10_000_000/48000,
                    MidpointRounding.AwayFromZero);
                audioFirst.SubmitPcm(Tone(i),i,(long)i*1024,stamp);
            }
            for(int i=0;i<frames.Count;i++)
                audioFirst.SubmitVideo(frames[i].Meta,frames[i].Payload,1,i,
                    Epoch+frames[i].Meta.PresentationTimestampTicks);
            string file=audioFirst.FinishAndVerify(check);
            check(audioFirst.State==NativeNvencAvRecordingSession.Lifecycle.Verified &&
                  File.Exists(file),
                "Native MP4 passes audio-first arrival ordering with one common epoch");
        }

        using(var shortAudio=new NativeNvencAvRecordingSession(run,"missing-pcm",headers))
        {
            shortAudio.Start();
            Fill(shortAudio,frames,maxAudio:18);
            Rejected(()=>shortAudio.FinishAndVerify(check),check,
                "Native A/V Session cannot finalize with only 18 of 19 PCM blocks");
            check(shortAudio.State==NativeNvencAvRecordingSession.Lifecycle.Faulted &&
                  !File.Exists(Path.Combine(run,"missing-pcm.staging-test-only.mp4")) &&
                  !File.Exists(Path.Combine(run,"missing-pcm.verified-test-only.mp4")),
                "audio-incomplete Session faults, removes stage and cannot publish");
        }

        using(var duplicate=new NativeNvencAvRecordingSession(run,"duplicate-video",headers))
        {
            duplicate.Start();
            duplicate.SubmitVideo(frames[0].Meta,frames[0].Payload,1,0,Epoch);
            Rejected(()=>duplicate.SubmitVideo(frames[0].Meta,frames[0].Payload,1,0,Epoch),
                check,"duplicate NVENC sequence/QPC faults Native RecordingSession");
            check(duplicate.State==NativeNvencAvRecordingSession.Lifecycle.Faulted &&
                  !File.Exists(Path.Combine(run,"duplicate-video.staging-test-only.mp4")),
                "video duplicate aborts Native MF Sink Writer and deletes incomplete stage");
        }

        using(var delayed=new NativeNvencAvRecordingSession(run,"late-audio",headers))
        {
            delayed.Start();
            Rejected(()=>Fill(delayed,frames,audioOffset:500_000),check,
                "50ms delayed synthetic PCM is rejected on its first packet before MP4 Save");
            check(delayed.State==NativeNvencAvRecordingSession.Lifecycle.Faulted &&
                  !File.Exists(Path.Combine(run,"late-audio.verified-test-only.mp4")),
                "A/V clock violation never reaches Verified publication");
        }

        using(var aborted=new NativeNvencAvRecordingSession(run,"aborted",headers))
        {
            aborted.Start();
            aborted.SubmitVideo(frames[0].Meta,frames[0].Payload,1,0,Epoch);
            aborted.Abort();
            check(aborted.State==NativeNvencAvRecordingSession.Lifecycle.Faulted &&
                  !File.Exists(Path.Combine(run,"aborted.staging-test-only.mp4")),
                "opt-in native session Abort cleans incomplete MP4 output");
            Rejected(aborted.Start,check,"aborted Session cannot restart on same ownership epoch");
        }

        Console.WriteLine("AORUS_NATIVE_NVENC_AV_SESSION_LIFECYCLE_PASS"+
            " video_hw_nvenc=true audio_source=synthetic verified_full_decode=true"+
            " cases=complete,missing_pcm,duplicate,late_audio,abort"+
            " live_desktop=false wasapi_opened=false ffmpeg_runtime=false production=false");
    }
}
