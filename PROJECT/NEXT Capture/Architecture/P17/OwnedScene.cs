using System;
using System.Drawing;
using System.Windows.Forms;
using System.IO;
using System.Runtime.InteropServices;
using System.Web.Script.Serialization;
using System.Diagnostics;
using System.Linq;
// Owned neutral test bars only. Never reads pixels or audio.
public sealed class Scene : Form {
 [StructLayout(LayoutKind.Sequential,CharSet=CharSet.Unicode)]
 struct DISPLAY_DEVICE {
  public int cb;
  [MarshalAs(UnmanagedType.ByValTStr,SizeConst=32)] public string DeviceName;
  [MarshalAs(UnmanagedType.ByValTStr,SizeConst=128)] public string DeviceString;
  public int StateFlags;
  [MarshalAs(UnmanagedType.ByValTStr,SizeConst=128)] public string DeviceID;
  [MarshalAs(UnmanagedType.ByValTStr,SizeConst=128)] public string DeviceKey;
 }
 [StructLayout(LayoutKind.Sequential)] struct RECT{public int Left,Top,Right,Bottom;}
 [DllImport("user32.dll",CharSet=CharSet.Unicode)] static extern bool EnumDisplayDevices(string device,uint index,ref DISPLAY_DEVICE info,uint flags);
 [DllImport("user32.dll")] static extern bool SetProcessDPIAware();
 [DllImport("user32.dll")] static extern IntPtr GetForegroundWindow();
 [DllImport("user32.dll")] static extern bool GetWindowRect(IntPtr hwnd,out RECT r);
 readonly string dir;readonly Rectangle target;readonly Timer timer=new Timer();
 readonly Stopwatch age=Stopwatch.StartNew();int phase=0;bool wasReady=false;
 Scene(Rectangle bounds,string root){
  dir=root;target=bounds;TopMost=true;ShowInTaskbar=false;StartPosition=FormStartPosition.Manual;
  FormBorderStyle=FormBorderStyle.None;Bounds=target;DoubleBuffered=true;
  Shown+=(sender,args)=>{Activate();Invalidate();timer.Start();};
  timer.Interval=33;timer.Tick+=(sender,args)=>{
   if(File.Exists(Path.Combine(dir,"close.flag"))||age.ElapsedMilliseconds>20000){Close();return;}
   RECT r;bool exact=GetForegroundWindow()==Handle&&GetWindowRect(Handle,out r)&&
    r.Left==target.Left&&r.Top==target.Top&&r.Right==target.Right&&r.Bottom==target.Bottom;
   if(exact){if(!wasReady){File.WriteAllText(Path.Combine(dir,"ready.flag"),"owned-scene-foreground-exact");wasReady=true;}}
   else if(wasReady){File.WriteAllText(Path.Combine(dir,"unsafe.flag"),"foreground or geometry lost");}
   phase ^= 1;Invalidate();
  };
  FormClosed+=(sender,args)=>timer.Stop();
 }
 protected override void OnPaint(PaintEventArgs e){
  int mask=phase==0?0x55:0xaa;int w=ClientSize.Width,h=ClientSize.Height;
  using(var white=new SolidBrush(Color.FromArgb(238,238,238)))using(var black=new SolidBrush(Color.FromArgb(32,32,32))){
   e.Graphics.Clear(Color.FromArgb(32,32,32));
   for(int i=0;i<8;i++)e.Graphics.FillRectangle((mask&(1<<i))!=0?white:black,i*w/8,0,(i+1)*w/8-i*w/8,h);
  }
 }
 [STAThread] public static int Main(string[] args){
  if(args.Length!=2)return 2;SetProcessDPIAware();Application.EnableVisualStyles();
  try{
   var plan=new JavaScriptSerializer().Deserialize<System.Collections.Generic.Dictionary<string,object>>(File.ReadAllText(args[0]));
   string monitor=(string)plan["monitorId"];int width=Convert.ToInt32(plan["width"]),height=Convert.ToInt32(plan["height"]);
   var matches=new System.Collections.Generic.List<Screen>();
   foreach(var s in Screen.AllScreens){
    for(uint i=0;i<32;i++){
     var d=new DISPLAY_DEVICE();d.cb=Marshal.SizeOf(typeof(DISPLAY_DEVICE));
     if(!EnumDisplayDevices(s.DeviceName,i,ref d,1))break;
     if((d.StateFlags&1)!=0&&String.Equals(d.DeviceID,monitor,StringComparison.OrdinalIgnoreCase)&&s.Bounds.Width==width&&s.Bounds.Height==height){matches.Add(s);}
    }
   }
   if(matches.Count!=1){File.WriteAllText(Path.Combine(args[1],"error.flag"),"exact display selection failed");return 3;}
   Application.Run(new Scene(matches[0].Bounds,args[1]));return 0;
  }catch(Exception e){File.WriteAllText(Path.Combine(args[1],"error.flag"),e.GetType().Name);return 4;}
 }
}
