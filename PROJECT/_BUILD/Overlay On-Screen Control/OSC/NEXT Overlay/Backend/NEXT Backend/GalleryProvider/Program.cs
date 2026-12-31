using System;
using System.IO;
using System.Runtime.InteropServices;
using System.Threading;
using System.Text;
using System.Security.Cryptography;
using System.Collections.Generic;
using System.Web.Script.Serialization;

// The signed, installed Gallery.dll is the sole thumbnail generator.
// Undocumented native plugin ABI is pinned to the verified binary pair; any
// version drift fails closed. No game process, plugin installation, or network API.
internal static class NativeGalleryProvider {
 const string Prefix="NEXT_GALLERY_RESPONSE:";
 const string GalleryHash="F00FD9082E5E3D69C0557D2D6D59AEF55E281C384203EDBA30A934ED6FABFDC7";
 const string CrimsonHash="7E2763F9EAAE6B64AC5A685BC09199263949A6902FE716F19D544F0428287E86";
 const string CryptoHash="B58FEA70203C7DC11E1576BA7CBCBA5434501E8476AD53D6E85CA2A72178BF16";
 [DllImport("kernel32.dll",SetLastError=true,CharSet=CharSet.Unicode)] static extern IntPtr AddDllDirectory(string d);
 [DllImport("kernel32.dll",SetLastError=true,CharSet=CharSet.Unicode)] static extern IntPtr LoadLibraryExW(string p,IntPtr f,uint flags);
 [DllImport("kernel32.dll",SetLastError=true)] static extern IntPtr GetProcAddress(IntPtr m,string name);
 [UnmanagedFunctionPointer(CallingConvention.Cdecl)] delegate IntPtr Info();
 [UnmanagedFunctionPointer(CallingConvention.Cdecl)] delegate void Callback(int code,IntPtr payload,IntPtr context);
 [UnmanagedFunctionPointer(CallingConvention.Cdecl)] delegate int Initialize(Callback callback,IntPtr config,IntPtr context);
 [UnmanagedFunctionPointer(CallingConvention.Cdecl)] delegate int Lifecycle();
 [UnmanagedFunctionPointer(CallingConvention.Cdecl)] delegate void Dispatch(IntPtr json);
 static readonly ManualResetEvent initDone=new ManualResetEvent(false),startDone=new ManualResetEvent(false),responseDone=new ManualResetEvent(false),stopDone=new ManualResetEvent(false),uninitDone=new ManualResetEvent(false);
 static readonly object gate=new object();
 static volatile string pendingId;
 static string response;
 static readonly Callback callback=OnMessage;
 static JavaScriptSerializer Serializer(){return new JavaScriptSerializer{MaxJsonLength=2097152};}
 static T As<T>(IntPtr p) where T:class {return Marshal.GetDelegateForFunctionPointer(p,typeof(T)) as T;}
 static object Read(Dictionary<string,object> d,string k){object v;return d.TryGetValue(k,out v)?v:null;}
 static string SHA(string path){using(var alg=SHA256.Create())using(var f=File.OpenRead(path)){return BitConverter.ToString(alg.ComputeHash(f)).Replace("-","");}}
 static void VerifiedCopy(string original,string target,string hash){
   if(!File.Exists(original)||SHA(original)!=hash)throw new InvalidOperationException("Unsupported installed OSC Gallery build");
   if(!File.Exists(target)||SHA(target)!=hash){Directory.CreateDirectory(Path.GetDirectoryName(target));File.Copy(original,target,true);}
   if(SHA(target)!=hash)throw new IOException("Gallery plugin staging mismatch");
 }
 static string PtrString(IntPtr p){
   if(p==IntPtr.Zero)return "";
   int n=0;while(n<2097152&&Marshal.ReadByte(p,n)!=0)n++;
   if(n>=2097152)return "";byte[] bytes=new byte[n];Marshal.Copy(p,bytes,0,n);return Encoding.UTF8.GetString(bytes);
 }
 static IntPtr Utf8(string s){byte[] b=Encoding.UTF8.GetBytes(s+"\0");IntPtr p=Marshal.AllocHGlobal(b.Length);Marshal.Copy(b,0,p,b.Length);return p;}
 static void OnMessage(int code,IntPtr value,IntPtr context){
  try{
   if(code==1){string cmd=PtrString(value);if(cmd=="_CmdInit_")initDone.Set();else if(cmd=="_CmdStart_")startDone.Set();else if(cmd=="_CmdStop_")stopDone.Set();else if(cmd=="_CmdUninit_")uninitDone.Set();return;}
   // Ignore log messages, plugin subscriptions/events and unrelated modules.
   if(code!=3&&code!=4)return;
   string target=pendingId;if(target==null)return;
   string text=PtrString(value);if(!text.Contains(target))return;
   var obj=Serializer().Deserialize<Dictionary<string,object>>(text);
   if(Convert.ToString(Read(obj,"reference_uniqueid"))!=target||Convert.ToString(Read(obj,"method"))!="GetThumbnail")return;
   lock(gate){response=text;}responseDone.Set();
  }catch(Exception){ }
 }
 static void Reply(object v){Console.WriteLine(Prefix+Serializer().Serialize(v));Console.Out.Flush();}
 static void Error(string reason){Reply(new{ok=false,error=reason});}
 static string Thumbnail(string message){
   var obj=Serializer().Deserialize<Dictionary<string,object>>(message);
   var p=Read(obj,"payload") as Dictionary<string,object>;if(p==null||Convert.ToString(Read(p,"_return_code"))!="0")return null;
   string thumb=Read(p,"thumbnail") as string;const string marker="data:image/png;base64,";
   if(thumb==null||!thumb.StartsWith(marker,StringComparison.Ordinal)||thumb.Length>1048576)return null;
   byte[] bytes=Convert.FromBase64String(thumb.Substring(marker.Length));
   if(bytes.Length<24||bytes[0]!=137||bytes[1]!=80||bytes[2]!=78||bytes[3]!=71)return null;
   return thumb;
 }
 static bool ValidPath(string file){
   if(string.IsNullOrWhiteSpace(file)||file.Length>32760||file.Length<3||!char.IsLetter(file[0])||file[1]!=':'||file[2]!='\\'||file.IndexOf(':',2)>=0||!Path.IsPathRooted(file))return false;
   if(!string.Equals(Path.GetFullPath(file),file,StringComparison.OrdinalIgnoreCase)||!File.Exists(file))return false;
   string ext=Path.GetExtension(file).ToLowerInvariant();return Array.IndexOf(new[]{".png",".jpg",".jpeg",".bmp",".gif",".webp",".mp4",".mkv",".mov",".webm",".avi",".m4v"},ext)>=0;
 }
 public static int Main(){
   Console.InputEncoding=new UTF8Encoding(false);Console.OutputEncoding=new UTF8Encoding(false);
   try{
    string root=Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.LocalApplicationData),"Duluka Studios","ShadowPlay NEXT","OSC-GalleryProvider-11.0.5.420");
    string cef=Path.Combine(root,"CEF"),dep=Path.Combine(cef,"dependencies"),dir=Path.Combine(cef,"plugins","NVIDIA Overlay"),res=Path.Combine(cef,"Resources","config"),media=Path.Combine(root,"media");
    foreach(string p in new[]{cef,dep,dir,res,media})Directory.CreateDirectory(p);
    string original=Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.ProgramFiles),"NVIDIA Corporation","NVIDIA App","CEF");
    string dll=Path.Combine(dir,"Gallery.dll");
    VerifiedCopy(Path.Combine(original,"plugins","NVIDIA Overlay","Gallery.dll"),dll,GalleryHash);
    VerifiedCopy(Path.Combine(original,"dependencies","CrimsonUtil.dll"),Path.Combine(dep,"CrimsonUtil.dll"),CrimsonHash);
    VerifiedCopy(Path.Combine(original,"dependencies","libcrypto-3-x64.dll"),Path.Combine(dep,"libcrypto-3-x64.dll"),CryptoHash);
    // Local provider config, not a replacement for NVIDIA App's own settings.
    string cfgFile=Path.Combine(res,"product-config.json");
    if(!File.Exists(cfgFile))File.WriteAllText(cfgFile,"{\"logging\":{\"level\":\"error\",\"loggers\":[]}}");
    Directory.SetCurrentDirectory(cef);AddDllDirectory(dep);
    IntPtr lib=LoadLibraryExW(dll,IntPtr.Zero,0x100|0x1000);
    if(lib==IntPtr.Zero){Error("Native Gallery plugin failed to load");return 1;}
    IntPtr rec=As<Info>(GetProcAddress(lib,"NvCefPluginGetInfo"))();
    if(rec==IntPtr.Zero||Marshal.ReadInt32(rec)!=2||Marshal.PtrToStringAnsi(Marshal.ReadIntPtr(rec,8))!="Gallery"){Error("Native Gallery ABI mismatch");return 2;}
    var init=As<Initialize>(Marshal.ReadIntPtr(rec,0x18));var start=As<Lifecycle>(Marshal.ReadIntPtr(rec,0x20));var stop=As<Lifecycle>(Marshal.ReadIntPtr(rec,0x38));var uninit=As<Lifecycle>(Marshal.ReadIntPtr(rec,0x40));var dispatch=As<Dispatch>(Marshal.ReadIntPtr(rec,0x48));
    var config=new Dictionary<string,object>{{"depsPath",dep},{"exePath",cef},{"appdata",root},{"additionalDataDirs",new[]{root}},{"mediaDirs",new Dictionary<string,string>{{"videos",media},{"pictures",media}}}};
    IntPtr conf=Utf8(Serializer().Serialize(config));int ir;
    try{ir=init(callback,conf,IntPtr.Zero);}finally{Marshal.FreeHGlobal(conf);}
    if(ir!=1&&ir!=2||ir==2&&!initDone.WaitOne(7000)){Error("Native Gallery initialization failed");return 3;}
    int sr=start();
    if(sr!=1&&sr!=2||sr==2&&!startDone.WaitOne(7000)){Error("Native Gallery start failed");return 4;}
    try{
      string line;
      while((line=Console.ReadLine())!=null){
       try{
        if(line.Length>65536){Error("request too large");continue;}
        var req=Serializer().Deserialize<Dictionary<string,object>>(line);
        string file=Read(req,"file") as string;int w=Convert.ToInt32(Read(req,"width"));int h=Convert.ToInt32(Read(req,"height"));
        if(!ValidPath(file)||w<16||w>256||h<16||h>256){Error("invalid thumbnail request");continue;}
        string id=Guid.NewGuid().ToString();
        var request=new Dictionary<string,object>{{"system","CrimsonNative"},{"module","Gallery"},{"source_system","CrimsonNative"},{"source_module","cefclient"},{"type","request"},{"method","GetThumbnail"},{"uniqueid",id},{"payload",new Dictionary<string,object>{{"file",file},{"width",w},{"height",h}}}};
        responseDone.Reset();lock(gate){response=null;}pendingId=id;
        IntPtr wire=Utf8(Serializer().Serialize(request));
        try{dispatch(wire);}finally{Marshal.FreeHGlobal(wire);}
        bool ok=responseDone.WaitOne(12000);pendingId=null;
        if(!ok){Error("Native Gallery thumbnail timed out");continue;}
        string msg;lock(gate){msg=response;}
        string thumb=Thumbnail(msg);if(thumb==null){Error("Native Gallery did not return a valid PNG");continue;}
        Reply(new{ok=true,thumbnail=thumb,provider="OSC Gallery.dll"});
       }catch(Exception){pendingId=null;Error("Native Gallery request failed");}
      }
    } finally{
      try{if(stop()==2)stopDone.WaitOne(2000);if(uninit()==2)uninitDone.WaitOne(2000);}catch(Exception){ }
      GC.KeepAlive(callback);
    }
    return 0;
   }catch(Exception e){Error(e.Message);return 5;}
 }
}