using System;
using System.IO;
using System.IO.Compression;
using System.Reflection;
using System.Diagnostics;
using System.Security.Cryptography;
using System.Security.Principal;
using System.Collections.Generic;
using System.Linq;
using System.Windows.Forms;
using System.Drawing;
using System.Management;
using System.ServiceProcess;
using System.Threading;
[assembly: AssemblyTitle("ShadowPlay NEXT CBT1 Installer")]
[assembly: AssemblyProduct("ShadowPlay NEXT CBT1")]
[assembly: AssemblyCompany("Duluka Studios")]
[assembly: AssemblyFileVersion("4.10.1001.1")]
[assembly: AssemblyVersion("4.10.1001.1")]
internal static class Setup {
    const string Title = "ShadowPlay NEXT | CBT1 Setup";
    const string Prefix = "Build-DEV/";
    const string Marker = ".next-setup-owner";
    const string MarkerValue = "Duluka Studios ShadowPlay NEXT Setup v1";
    const string Container = "NEXT Container\\NEXT Container.exe";
    const string Worker = "NEXT Container\\NEXT Container User.exe";
    static readonly string[] Required = {"Launcher.exe", Container, Worker, "NEXT Container\\NEXT Setup Provisioner.exe", "NEXT Container\\NEXT SPHelper.exe", "Overlay On-Screen Control\\NEXT OSC128\\NEXT OSC128.exe", "Overlay On-Screen Control\\OSC\\NEXT Overlay\\Backend\\NEXT Backend\\NEXT Backend.exe", "Overlay On-Screen Control\\OSC\\NEXT Overlay\\NEXT Helper\\NEXT Helper.exe", "Overlay On-Screen Control\\OSC\\NEXT Overlay\\SDK Viewer\\SDK Viewer.exe"};
    static string Sid() { return WindowsIdentity.GetCurrent().User.Value; }
    static bool Admin() { return new WindowsPrincipal(WindowsIdentity.GetCurrent()).IsInRole(WindowsBuiltInRole.Administrator); }
    static Stream Payload() { var s=Assembly.GetExecutingAssembly().GetManifestResourceStream("payload.zip"); if(s==null) throw new IOException("Missing embedded package."); return s; }
    static string Hash(Stream s) { using(var h=SHA256.Create()) return BitConverter.ToString(h.ComputeHash(s)).Replace("-",""); }
    static void CheckPayload() { using(var s=Payload()) if(Hash(s)!=Package.Hash) throw new IOException("Embedded package checksum mismatch."); }
    static string SafePath(string root, string name) {
        name=name.Replace('\\','/');
        if(!name.StartsWith(Prefix,StringComparison.Ordinal)) throw new IOException("Unexpected package root.");
        string relative=name.Substring(Prefix.Length).TrimEnd('/');
        if(relative.Length==0) return root;
        foreach(string part in relative.Split('/')) {
            if(part.Length==0||part=="."||part==".."||part.EndsWith(".")||part.EndsWith(" ")||part.IndexOfAny(Path.GetInvalidFileNameChars())>=0) throw new IOException("Invalid archive path.");
        }
        string result=Path.GetFullPath(Path.Combine(root,relative.Replace('/','\\')));
        if(!result.StartsWith(root+Path.DirectorySeparatorChar,StringComparison.OrdinalIgnoreCase)) throw new IOException("Archive path escapes destination.");
        return result;
    }
    static void Extract(string root, Action<int,int> progress) {
        CheckPayload();
        var names=new HashSet<string>(StringComparer.OrdinalIgnoreCase);
        using(var s=Payload()) using(var z=new ZipArchive(s,ZipArchiveMode.Read)) {
            if(z.Entries.Count!=Package.Count) throw new IOException("Package file count mismatch.");
            long total=0; int i=0;
            foreach(var e in z.Entries) {
                string dest=SafePath(root,e.FullName);
                if(!names.Add(dest)) throw new IOException("Duplicate archive path.");
                if((e.ExternalAttributes & 0x400)!=0 || ((e.ExternalAttributes>>16)&0xF000)==0xA000) throw new IOException("Unexpected archive link.");
                total=checked(total+e.Length); if(total>2L*1024*1024*1024) throw new IOException("Package exceeds allowed extracted size.");
                if(e.FullName.EndsWith("/")||e.FullName.EndsWith("\\")) Directory.CreateDirectory(dest);
                else { Directory.CreateDirectory(Path.GetDirectoryName(dest)); using(var input=e.Open()) using(var output=new FileStream(dest,FileMode.CreateNew,FileAccess.Write,FileShare.None)){input.CopyTo(output);if(output.Length!=e.Length)throw new IOException("Short archive entry.");} }
                if(progress!=null)progress(++i,z.Entries.Count);
            }
        }
        foreach(string f in Required) if(!File.Exists(Path.Combine(root,f))) throw new IOException("Missing required component: "+f);
    }
    static void NoLinks(string p) { for(string q=p;!String.IsNullOrEmpty(q);q=Path.GetDirectoryName(q)) if((Directory.Exists(q)||File.Exists(q))&&(File.GetAttributes(q)&FileAttributes.ReparsePoint)!=0) throw new IOException("Linked installation paths are not supported: "+q); }
    static string ServiceInfo(out string account,out string state,out string mode) {
        using(var search=new ManagementObjectSearcher("SELECT PathName, StartName, State, StartMode FROM Win32_Service WHERE Name='NEXT Container'")) using(var results=search.Get()) foreach(ManagementObject item in results) using(item) { account=(string)item["StartName"];state=(string)item["State"];mode=(string)item["StartMode"];return (string)item["PathName"]; }
        account=state=mode=null;return null;
    }
    static void Closed(string root) {
        using(var search=new ManagementObjectSearcher("SELECT ExecutablePath FROM Win32_Process WHERE Name='Launcher.exe' OR Name LIKE 'NEXT %' OR Name='SDK Viewer.exe' OR Name='sdk-presentmon.exe'")) using(var results=search.Get()) foreach(ManagementObject item in results) using(item) { var p=item["ExecutablePath"] as string; if(p!=null&&p.StartsWith(root+"\\",StringComparison.OrdinalIgnoreCase)) throw new IOException("Close ShadowPlay NEXT and its components before updating."); }
    }
    static string PriorRoot(string command) {
        if(command==null)return null;
        if(!command.StartsWith("\"")||!command.EndsWith("\" --service",StringComparison.Ordinal))throw new IOException("Unknown NEXT Container command; nothing stopped.");
        string exe=command.Substring(1,command.Length-1-"\" --service".Length);
        if(!Path.IsPathRooted(exe)||!String.Equals(Path.GetFileName(exe),"NEXT Container.exe",StringComparison.OrdinalIgnoreCase)||!String.Equals(Path.GetFileName(Path.GetDirectoryName(exe)),"NEXT Container",StringComparison.OrdinalIgnoreCase))throw new IOException("Unknown NEXT service layout.");
        NoLinks(exe);
        var info=FileVersionInfo.GetVersionInfo(exe);
        if(info.CompanyName!="Duluka Studios"||info.OriginalFilename!="NEXT Container.exe"||info.ProductName!="ShadowPlay NEXT")throw new IOException("Unknown NEXT service publisher.");
        return Path.GetDirectoryName(Path.GetDirectoryName(exe));
    }
    static bool OwnedProcessPath(string p,string root) {
        if(String.IsNullOrEmpty(p)||String.IsNullOrEmpty(root)||!p.StartsWith(root+"\\",StringComparison.OrdinalIgnoreCase))return false;
        string rel=p.Substring(root.Length+1);
        return Required.Any(x=>String.Equals(x,rel,StringComparison.OrdinalIgnoreCase))
            || String.Equals(rel,"Overlay On-Screen Control\\OSC\\NEXT Overlay\\SDK Viewer\\sdk-presentmon.exe",StringComparison.OrdinalIgnoreCase);
    }
    static List<Process> PackageProcesses(string root) {
        var found=new List<Process>();
        if(root==null)return found;
        foreach(var p in Process.GetProcesses()) {
            try { if(OwnedProcessPath(p.MainModule.FileName,root))found.Add(p);else p.Dispose(); }
            catch{p.Dispose();}
        }
        return found;
    }
    static dynamic FindTask(dynamic folder,string name) {
        try{return folder.GetTask(name);}
        catch(Exception e){if(e.HResult==unchecked((int)0x80070002))return null;throw;}
    }
    static int VerifyCleanTaskLookup() {
        Type type=Type.GetTypeFromProgID("Schedule.Service");
        if(type==null)return 4;
        dynamic sch=Activator.CreateInstance(type);sch.Connect();dynamic folder=sch.GetFolder("\\");
        return FindTask(folder,"NEXT-Setup-Nonexistent-Probe-"+Guid.NewGuid().ToString("N"))==null?0:5;
    }
    static dynamic OwnedTask(string prior, string target) {
        Type type=Type.GetTypeFromProgID("Schedule.Service");
        if(type==null)throw new IOException("Task Scheduler unavailable.");
        dynamic sch=Activator.CreateInstance(type);sch.Connect();dynamic folder=sch.GetFolder("\\");
        dynamic task=FindTask(folder,"NEXT Container User");if(task==null)return null;
        dynamic definition=task.Definition;dynamic principal=definition.Principal;
        string owner=principal.UserId;
        if(!owner.StartsWith("S-1-"))owner=new NTAccount(owner).Translate(typeof(SecurityIdentifier)).Value;
        if(owner!=Sid()||principal.LogonType!=3||principal.RunLevel!=0||definition.Actions.Count!=1)throw new IOException("Existing NEXT startup task has an unexpected owner or policy.");
        dynamic action=definition.Actions.Item(1);string executable=((string)action.Path).Trim('"');
        if(!String.IsNullOrEmpty((string)action.Arguments)||!(String.Equals(executable,Path.Combine(target,Worker),StringComparison.OrdinalIgnoreCase)||(prior!=null&&String.Equals(executable,Path.Combine(prior,Worker),StringComparison.OrdinalIgnoreCase))))throw new IOException("Existing NEXT startup task belongs to another package.");
        return task;
    }
    static void StopOwned(string prior,string root,string state) {
        dynamic task=OwnedTask(prior,root);
        var processes=PackageProcesses(root);
        if(prior!=null&&!String.Equals(prior,root,StringComparison.OrdinalIgnoreCase))processes.AddRange(PackageProcesses(prior));
        bool busy=state=="Running"||processes.Count>0||(task!=null&&task.State==4);
        if(!busy){foreach(var p in processes)p.Dispose();return;}
        if(MessageBox.Show("ShadowPlay NEXT is running. Setup will close its programs and stop its service to install the update. Any active NEXT recording may stop. Other programs and games will not be closed.\n\nContinue?",Title,MessageBoxButtons.OKCancel,MessageBoxIcon.Warning)!=DialogResult.OK)throw new OperationCanceledException("Update cancelled. No program was stopped.");
        // Stop the verified sign-in supervisor before stopping its controlled children.
        if(task!=null&&task.State==4)task.Stop(0);
        if(state=="Running") {
            using(var svc=new ServiceController("NEXT Container")){svc.Stop();svc.WaitForStatus(ServiceControllerStatus.Stopped,TimeSpan.FromSeconds(20));}
        }else if(state!=null&&state!="Stopped")throw new IOException("NEXT service is changing state; retry.");
        foreach(var p in processes){try{if(!p.HasExited&&p.MainWindowHandle!=IntPtr.Zero)p.CloseMainWindow();}catch{}finally{p.Dispose();}}
        Thread.Sleep(1000);
        var remaining=PackageProcesses(root);
        if(prior!=null&&!String.Equals(prior,root,StringComparison.OrdinalIgnoreCase))remaining.AddRange(PackageProcesses(prior));
        foreach(var p in remaining){try{if(!p.HasExited&&(OwnedProcessPath(p.MainModule.FileName,root)||OwnedProcessPath(p.MainModule.FileName,prior))){p.Kill();if(!p.WaitForExit(5000))throw new IOException("NEXT process did not close.");}}finally{p.Dispose();}}
        Closed(root);if(prior!=null&&!String.Equals(prior,root,StringComparison.OrdinalIgnoreCase))Closed(prior);
    }
    static void Install(Action<int,int> progress) {
        if(!Admin()) throw new IOException("Administrator approval is required.");
        if(!String.IsNullOrEmpty(Environment.GetEnvironmentVariable("SHADOWPLAY_NEXT_DATA"))) throw new IOException("Close the test environment before installing.");
        string parent=Environment.GetFolderPath(Environment.SpecialFolder.ProgramFiles);
        string root=Path.Combine(parent,"ShadowPlay NEXT");
        NoLinks(parent);NoLinks(root);
        string stage=Path.Combine(parent,"ShadowPlay NEXT.setup-"+Guid.NewGuid().ToString("N"));
        string backup=null; bool promoted=false;
        string a,state,mode;
        string old=ServiceInfo(out a,out state,out mode);
        if(old!=null&&(!String.Equals(a,@"NT AUTHORITY\LocalService",StringComparison.OrdinalIgnoreCase)||mode=="Disabled")) throw new IOException("Existing NEXT Container has an unsupported account or is disabled. Nothing was changed.");
        string prior=PriorRoot(old);
        if(Directory.Exists(root)) {
            if(!File.Exists(Path.Combine(root,Marker))||File.ReadAllText(Path.Combine(root,Marker))!=MarkerValue)throw new IOException("An existing installation is not owned by this Setup; no files were replaced.");
            NoLinks(Path.Combine(root,Marker));
        }

        // Never change a service's account or grant blanket admin rights. Native Container setup owns SCM and per-user task provisioning.
        Directory.CreateDirectory(stage);
        try {
            Extract(stage,progress);
            File.WriteAllText(Path.Combine(stage,Marker),MarkerValue);
            using(var check=Process.Start(new ProcessStartInfo(Path.Combine(stage,"NEXT Container\\NEXT Setup Provisioner.exe"),"--verify-package"){UseShellExecute=false,CreateNoWindow=true})){if(!check.WaitForExit(10000)||check.ExitCode!=0)throw new IOException("The package metadata check failed before any installed programs were stopped.");}
            StopOwned(prior,root,state);
            if(Directory.Exists(root)) { backup=root+".backup-"+DateTime.UtcNow.ToString("yyyyMMdd-HHmmss")+"-"+Guid.NewGuid().ToString("N").Substring(0,8); Directory.Move(root,backup); }
            try { Directory.Move(stage,root);promoted=true; } catch { if(backup!=null&&!Directory.Exists(root))Directory.Move(backup,root);throw; }
            var exe=Path.Combine(root,Container);
            using(var p=Process.Start(new ProcessStartInfo(Path.Combine(root,"NEXT Container\\NEXT Setup Provisioner.exe"),"--setup-elevated "+Sid()+" --quiet"){UseShellExecute=false,WorkingDirectory=Path.GetDirectoryName(exe),CreateNoWindow=true})) {
                if(!p.WaitForExit(120000)) throw new IOException("Container setup is still running. Keep the installed files; verify the service before retrying.");
                if(p.ExitCode!=0)throw new IOException("Container setup returned "+p.ExitCode+". The installed files and any previous backup were retained.");
            }
            string path=ServiceInfo(out a,out state,out mode);
            if(!String.Equals(path,"\""+exe+"\" --service",StringComparison.OrdinalIgnoreCase)||state!="Running"||mode!="Auto"||!String.Equals(a,@"NT AUTHORITY\LocalService",StringComparison.OrdinalIgnoreCase))throw new IOException("Container service did not verify as automatic, running, and LocalService.");
            // Atomic Launcher config updates need delete/replace on the exact
            // admin-created settings file, not write access to Program Files
            // or to arbitrary service/account configuration.
            string shared=Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.CommonApplicationData),"ShadowPlay NEXT");
            foreach(string file in new[]{"Launcher.config.json","Launcher.config.json.bak"}) {
                string config=Path.Combine(shared,file);
                if(!File.Exists(config))continue;
                NoLinks(config);
                var acl=File.GetAccessControl(config);
                acl.AddAccessRule(new System.Security.AccessControl.FileSystemAccessRule(WindowsIdentity.GetCurrent().User,System.Security.AccessControl.FileSystemRights.Modify,System.Security.AccessControl.AccessControlType.Allow));
                File.SetAccessControl(config,acl);
            }
            // Existing valid startup task may have been stopped for the update.
            dynamic installedTask=OwnedTask(root,root);if(installedTask==null)throw new IOException("NEXT Container User startup task was not registered.");if(installedTask.State!=4)installedTask.Run(null);
            // Native setup has verified service/control pipe and interactive startup task.
            CreateShortcut(Environment.GetFolderPath(Environment.SpecialFolder.Programs),root);
            CreateShortcut(Environment.GetFolderPath(Environment.SpecialFolder.DesktopDirectory),root);
        } finally { if(!promoted&&Directory.Exists(stage)) { NoLinks(stage); Directory.Delete(stage,true); } }
    }
    static void CreateShortcut(string folder, string root) {
        if(String.IsNullOrEmpty(folder)||!Directory.Exists(folder))throw new IOException("Windows shortcut folder unavailable.");
        string launcher=Path.Combine(root,"Launcher.exe");
        Type shellType=Type.GetTypeFromProgID("WScript.Shell");
        if(shellType==null)throw new IOException("Windows shortcut support unavailable.");
        dynamic shell=Activator.CreateInstance(shellType);
        string shortcut=Path.Combine(folder,"ShadowPlay NEXT.lnk");
        if(File.Exists(shortcut)) {
            dynamic existing=shell.CreateShortcut(shortcut);
            if(!String.Equals((string)existing.TargetPath,launcher,StringComparison.OrdinalIgnoreCase))shortcut=Path.Combine(folder,"ShadowPlay NEXT (CBT1).lnk");
        }
        dynamic link=shell.CreateShortcut(shortcut);
        if(File.Exists(shortcut)&&!String.Equals((string)link.TargetPath,launcher,StringComparison.OrdinalIgnoreCase))throw new IOException("An unrelated shortcut already uses the CBT1 name.");
        link.TargetPath=launcher;link.WorkingDirectory=root;link.IconLocation=launcher+",0";link.Description="ShadowPlay NEXT CBT1";link.Save();
    }
    [STAThread] static int Main(string[] args) {
        try {
            if(args.Length==1&&args[0]=="--verify-clean-task")return VerifyCleanTaskLookup();
            if(args.Length==2&&args[0]=="--verify-package") {
                string root=Path.GetFullPath(args[1]); if(Directory.Exists(root)||File.Exists(root))return 3;
                string tmp=Path.GetFullPath(Path.GetTempPath()).TrimEnd('\\')+"\\";
                if(!root.StartsWith(tmp,StringComparison.OrdinalIgnoreCase))return 3;
                NoLinks(Path.GetDirectoryName(root));Directory.CreateDirectory(root);Extract(root,null);File.WriteAllText(Path.Combine(root,"verification.txt"),Package.Hash+" "+Package.Count);return 0;
            }
            if(args.Length!=0&&(args.Length!=2||args[0]!="--elevated"||args[1]!=Sid()||!Admin()))throw new IOException("Use the same Windows account to approve installation.");
            if(!Admin()) {
                if(MessageBox.Show("Install ShadowPlay NEXT 4.10.1001.1 (CBT1)?\n\nWindows will ask for administrator approval once. Existing settings will be retained.",Title,MessageBoxButtons.OKCancel,MessageBoxIcon.Information)!=DialogResult.OK)return 2;
                using(var p=Process.Start(new ProcessStartInfo(Application.ExecutablePath,"--elevated "+Sid()){UseShellExecute=true,Verb="runas"})){p.WaitForExit();return p.ExitCode;}
            }
            Application.EnableVisualStyles();
            using(var f=new Form(){Text=Title,Width=520,Height=150,StartPosition=FormStartPosition.CenterScreen,FormBorderStyle=FormBorderStyle.FixedDialog,MaximizeBox=false,MinimizeBox=false,ControlBox=false}) {
                var label=new Label(){Text="Installing ShadowPlay NEXT...",AutoSize=true,Left=20,Top=15};var bar=new ProgressBar(){Left=20,Top=44,Width=460,Height=25};f.Icon=Icon.ExtractAssociatedIcon(Application.ExecutablePath);f.Controls.Add(label);f.Controls.Add(bar);f.Show();f.Refresh();
                Install((i,n)=>{bar.Maximum=n;bar.Value=i;if(i==n)label.Text="Configuring NEXT Container and startup...";f.Refresh();});
            }
            MessageBox.Show("Installation complete. NEXT Container is running and will start automatically. Open ShadowPlay NEXT from Start.",Title,MessageBoxButtons.OK,MessageBoxIcon.Information);return 0;
        }catch(Exception e){if(args.Length==0||!args[0].StartsWith("--verify-"))MessageBox.Show(e.Message+"\n\nCode: 0x"+e.HResult.ToString("X8"),Title,MessageBoxButtons.OK,MessageBoxIcon.Error);return 1;}
    }
}

