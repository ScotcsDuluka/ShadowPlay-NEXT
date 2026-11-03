using DulukaEngine.DesktopAvClock.Native;
using DulukaEngine.Encoder;

/// <summary>
/// Isolated, opt-in TEST RecordingSession. Consumes actual NVENC H264 AUs and
/// synthesized PCM16; owns one Native Media Foundation H264+AAC SinkWriter.
/// Starts/ends one clock epoch and fails closed on missing or stale media.
/// Never connects to real Desktop, WASAPI, OSC, NodeAPI, NvCapture or FFmpeg.
/// Only accepts the fixed 640x480 30fps / 12 video / 19 PCM block lab case.
/// Not a substitute for the Production RecordingSession implementation.
/// </summary>
internal sealed class NativeNvencAvRecordingSession : IDisposable
{
    public enum Lifecycle { Created, Running, Verifying, Verified, Faulted, Disposed }
    private readonly string _staged,_verified;
    private readonly byte[] _headers;
    private readonly long _epochQpc,_qpcFrequency;
    private readonly DesktopAvSessionClock _clock;
    private readonly AudioDeviceDriftGate _drift=new();
    private readonly NvencH264PacketGate _gate=new();
    private NativeNvencVideoMp4Experiment? _writer;
    private int _video,_audio;
    private Lifecycle _state=Lifecycle.Created;
    public Lifecycle State => _state;
    public int VideoFrames => _video;
    public int AudioPackets => _audio;
    public string? VerifiedPath => _state==Lifecycle.Verified ? _verified : null;

    public NativeNvencAvRecordingSession(string directory,string baseName,
        byte[] spsPps,long epochQpc=100_000_000,long qpcFrequency=10_000_000)
    {
        if(baseName.Length is < 1 or > 60 ||
           !baseName.All(c=>char.IsAsciiLetterOrDigit(c)||c=='-'||c=='_'))
            throw new ArgumentException("native_session_invalid_test_basename");
        if(spsPps is null || spsPps.Length is < 12 or > 4096)
            throw new ArgumentException("native_session_missing_sps_pps");
        if(epochQpc<=0||qpcFrequency<=0)
            throw new ArgumentOutOfRangeException(nameof(epochQpc));
        _headers=spsPps.ToArray();
        string dir=Path.GetFullPath(directory);
        _staged=Path.Combine(dir,baseName+".staging-test-only.mp4");
        _verified=Path.Combine(dir,baseName+".verified-test-only.mp4");
        if(File.Exists(_staged)||File.Exists(_verified))
            throw new IOException("native_session_will_not_overwrite");
        _epochQpc=epochQpc;
        _qpcFrequency=qpcFrequency;
        _clock=new(_epochQpc,_qpcFrequency);
    }

    private void Require(Lifecycle required)
    {
        if(_state!=required)
            throw new InvalidOperationException("native_session_wrong_state_"+_state);
    }
    private void FaultAndCleanup()
    {
        _state=Lifecycle.Faulted;
        try{_writer?.Dispose();}finally{_writer=null;}
        // Writer Dispose deletes staging on incomplete outputs. If a completed
        // file failed verification, it is still only test evidence: remove it.
        if(File.Exists(_staged))File.Delete(_staged);
    }
    public void Start()
    {
        Require(Lifecycle.Created);
        try
        {
            _writer=new NativeNvencVideoMp4Experiment(
                _staged,_headers,nativeAacAudio:true);
            _state=Lifecycle.Running;
        }
        catch{FaultAndCleanup();throw;}
    }
    public void SubmitVideo(PacketMetadata meta,byte[] payload,
        long sourceGeneration,long sourceSequence,long rawCaptureQpc)
    {
        Require(Lifecycle.Running);
        try
        {
            var slots=_clock.OfferRealVideo(sourceGeneration,sourceSequence,rawCaptureQpc);
            if(slots.Count!=1 || slots[0].IsHeld ||
               Math.Abs(slots[0].Pts100ns-meta.PresentationTimestampTicks)>10)
                throw new InvalidDataException("native_session_gap_or_pts_requires_real_video_worker");
            _gate.Validate(meta,payload);
            _writer!.Write(meta,payload);
            _video++;
        }
        catch{FaultAndCleanup();throw;}
    }
    public void SubmitPcm(short[] stereo,int sequence,
        long devicePositionFrames,long firstSampleQpc100ns)
    {
        Require(Lifecycle.Running);
        try
        {
            if(sequence!=_audio)
                throw new InvalidDataException("native_session_audio_sequence_invalid");
            var plan=_clock.OfferAudio(devicePositionFrames,firstSampleQpc100ns,1024);
            if(plan.GapFrames!=0 || plan.TimestampUnreliable ||
               Math.Abs(plan.Pts100ns-DesktopAvSessionClock.SamplesTo100ns(
                   (long)sequence*1024,48000))>10)
                throw new InvalidDataException("native_session_pcm_gap_or_clock_invalid");
            var observation=_drift.Observe(devicePositionFrames,firstSampleQpc100ns);
            if(!observation.Accepted)
                throw new InvalidDataException("native_session_audio_drift_gate_rejected");
            _writer!.WritePcm16(stereo,sequence);
            _audio++;
        }
        catch{FaultAndCleanup();throw;}
    }
    public string FinishAndVerify(Action<bool,string> check)
    {
        Require(Lifecycle.Running);
        _state=Lifecycle.Verifying;
        try
        {
            if(_video!=12 || _audio!=19 ||
               !_gate.HasCodecHeaders || _gate.AcceptedPackets!=12)
                throw new InvalidDataException("native_session_missing_media_packets");
            var end=_clock.VerifyEnd(_video,(long)_audio*1024);
            if(!end.Accepted || !_drift.EvaluateFinal().Accepted)
                throw new InvalidDataException("native_session_clock_rejected:"+end.Reason);
            if(_writer!.FinalizeForTestOnly()!=_staged)
                throw new InvalidDataException("native_session_stage_path_mismatch");
            _writer.Dispose();
            _writer=null;
            NativeVerifiedEvidencePublisher.Publish(_staged,_verified,check);
            if(!File.Exists(_verified)||File.Exists(_staged))
                throw new InvalidDataException("native_session_verification_missing");
            _state=Lifecycle.Verified;
            Console.WriteLine("AORUS_NVENC_AV_RECORDING_SESSION_TEST_VERIFIED video=12 audio=19"+
                " skew_ms="+end.EndSkewMs.ToString("F3",
                    System.Globalization.CultureInfo.InvariantCulture)+
                " live=false ffmpeg_runtime=false production=false");
            return _verified;
        }
        catch{FaultAndCleanup();throw;}
    }
    public void Abort()
    {
        Require(Lifecycle.Running);
        FaultAndCleanup();
    }
    public void Dispose()
    {
        if(_state==Lifecycle.Disposed)return;
        if(_state is Lifecycle.Running or Lifecycle.Verifying)FaultAndCleanup();
        _state=Lifecycle.Disposed;
    }
}
