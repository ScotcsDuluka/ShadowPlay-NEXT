using System.Runtime.InteropServices;
using System.Security.Cryptography;

/// <summary>
/// Native, in-process, read-only Media Foundation AAC decode signal check.
/// Tests whether enqueued, producer-mutated PCM16 buffers were copied before
/// delivery: decoded WAV-like PCM must contain both non-silent channels and
/// remain identical across independent Native Session workers.
/// No sound hardware, FFmpeg, speaker, microphone or desktop is accessed.
/// </summary>
internal static class NativePcmSignalEvidence
{
    private static readonly Guid Major=new("48eba18e-f8c9-4687-bf11-0a74c9f96a8f");
    private static readonly Guid Subtype=new("f7e34c9a-42e8-4714-b74b-cb29d72c35e5");
    private static readonly Guid Audio=new("73647561-0000-0010-8000-00aa00389b71");
    private static readonly Guid Pcm=new("00000001-0000-0010-8000-00aa00389b71");
    private static readonly Guid Channels=new("37e48bf5-645e-4c5b-89de-ada9e29b696a");
    private static readonly Guid Rate=new("5faeeae7-0290-4c31-9e8a-c534f68d9dba");
    private static readonly Guid Bits=new("f2deb57f-40fa-4764-aa33-ed4f2d1ff669");
    private const uint AudioStream=0xFFFFFFFD;
    [DllImport("ole32.dll",ExactSpelling=true)] private static extern int CoInitializeEx(IntPtr a,uint mode);
    [DllImport("ole32.dll",ExactSpelling=true)] private static extern void CoUninitialize();
    [DllImport("mfplat.dll",ExactSpelling=true)] private static extern int MFStartup(uint version,uint flags);
    [DllImport("mfplat.dll",ExactSpelling=true)] private static extern int MFShutdown();
    [DllImport("mfplat.dll",ExactSpelling=true)] private static extern int MFCreateMediaType(out IntPtr type);
    [DllImport("mfreadwrite.dll",ExactSpelling=true,CharSet=CharSet.Unicode)]
    private static extern int MFCreateSourceReaderFromURL(
        [MarshalAs(UnmanagedType.LPWStr)]string path,IntPtr attrs,out IntPtr reader);
    [UnmanagedFunctionPointer(CallingConvention.StdCall)] private delegate int SetGuid(
        IntPtr o,ref Guid key,ref Guid val);
    [UnmanagedFunctionPointer(CallingConvention.StdCall)] private delegate int SetU32(
        IntPtr o,ref Guid key,uint val);
    [UnmanagedFunctionPointer(CallingConvention.StdCall)] private delegate int SetCurrent(
        IntPtr reader,uint stream,IntPtr reserved,IntPtr media);
    [UnmanagedFunctionPointer(CallingConvention.StdCall)] private delegate int Read(
        IntPtr reader,uint stream,uint control,out uint actual,out uint flags,
        out long pts,out IntPtr sample);
    [UnmanagedFunctionPointer(CallingConvention.StdCall)] private delegate int Contiguous(
        IntPtr sample,out IntPtr buffer);
    [UnmanagedFunctionPointer(CallingConvention.StdCall)] private delegate int Lock(
        IntPtr buffer,out IntPtr data,out uint max,out uint current);
    [UnmanagedFunctionPointer(CallingConvention.StdCall)] private delegate int Unlock(
        IntPtr buffer);
    private static T V<T>(IntPtr p,int index) where T:Delegate
        =>Marshal.GetDelegateForFunctionPointer<T>(
            Marshal.ReadIntPtr(Marshal.ReadIntPtr(p),index*IntPtr.Size));
    private static void H(int hr,string stage)
    {
        if(hr<0)throw new InvalidDataException("native_pcm_integrity_"+stage+"_0x"+((uint)hr).ToString("X8"));
    }
    private static void G(IntPtr o,Guid key,Guid val)
        =>H(V<SetGuid>(o,24)(o,ref key,ref val),"type_guid");
    private static void U(IntPtr o,Guid key,uint val)
        =>H(V<SetU32>(o,21)(o,ref key,val),"type_u32");

    public static (string Sha,long Frames,long NonSilentL,long NonSilentR,long ChannelDifferences)
        Verify(string mp4,Action<bool,string> check)
    {
        IntPtr reader=IntPtr.Zero,media=IntPtr.Zero;
        bool com=false,mf=false;
        using var decoded=new MemoryStream();
        int count=0;
        try
        {
            H(CoInitializeEx(IntPtr.Zero,0),"co_init");com=true;
            H(MFStartup(0x00020070,0),"mf_start");mf=true;
            H(MFCreateSourceReaderFromURL(mp4,IntPtr.Zero,out reader),"reader_open");
            H(MFCreateMediaType(out media),"type_create");
            G(media,Major,Audio);G(media,Subtype,Pcm);
            U(media,Channels,2);U(media,Rate,48000);U(media,Bits,16);
            H(V<SetCurrent>(reader,7)(reader,AudioStream,IntPtr.Zero,media),"pcm_select");
            for(int i=0;i<1024;i++)
            {
                IntPtr sample=IntPtr.Zero,buffer=IntPtr.Zero;
                bool locked=false;
                try
                {
                    H(V<Read>(reader,9)(reader,AudioStream,0,out uint actual,
                        out uint flags,out long pts,out sample),"read");
                    if((flags&0x31)!=0 && (flags&2)==0)
                        throw new InvalidDataException("native_pcm_reader_discontinuity");
                    if(sample!=IntPtr.Zero)
                    {
                        H(V<Contiguous>(sample,41)(sample,out buffer),"contiguous");
                        H(V<Lock>(buffer,3)(buffer,out IntPtr pixels,out _,out uint len),"lock");
                        locked=true;
                        if(len==0 || len%4!=0 || len>1024*1024)
                            throw new InvalidDataException("native_pcm_invalid_length");
                        byte[] bytes=new byte[len];
                        Marshal.Copy(pixels,bytes,0,bytes.Length);
                        decoded.Write(bytes);
                        count++;
                        if(decoded.Length>300000)
                            throw new InvalidDataException("native_pcm_decode_unbounded");
                    }
                    if((flags&2)!=0)break;
                }
                finally
                {
                    if(locked&&buffer!=IntPtr.Zero)H(V<Unlock>(buffer,4)(buffer),"unlock");
                    if(buffer!=IntPtr.Zero)Marshal.Release(buffer);
                    if(sample!=IntPtr.Zero)Marshal.Release(sample);
                }
            }
        }
        finally
        {
            if(media!=IntPtr.Zero)Marshal.Release(media);
            if(reader!=IntPtr.Zero)Marshal.Release(reader);
            if(mf)MFShutdown();
            if(com)CoUninitialize();
        }
        byte[] data=decoded.ToArray();
        long nonL=0,nonR=0,diff=0;
        for(int i=0;i<data.Length;i+=4)
        {
            short left=BitConverter.ToInt16(data,i),right=BitConverter.ToInt16(data,i+2);
            if(Math.Abs((int)left)>50)nonL++;
            if(Math.Abs((int)right)>50)nonR++;
            if(Math.Abs((int)left-right)>100)diff++;
        }
        check(count==19 && data.Length==19*1024*4,
            "native decoded AAC buffers exactly match 19 x 1024 stereo PCM frame budget");
        check(nonL>1000 && nonR>1000,
            "audio queue preserves two audible synthetic PCM channels after producer buffer mutation");
        check(diff>1500,
            "native decoded stereo channels retain distinct 440Hz/660Hz signal");
        string hash=Convert.ToHexString(SHA256.HashData(data));
        Console.WriteLine("AORUS_NATIVE_DECODED_PCM_SIGNAL sha256="+hash+
            " decoded_frames="+(data.Length/4)+
            " non_silent_left="+nonL+" non_silent_right="+nonR+
            " channel_differences="+diff+
            " device_audio=false ffmpeg_runtime=false");
        return(hash,data.Length/4,nonL,nonR,diff);
    }
}
