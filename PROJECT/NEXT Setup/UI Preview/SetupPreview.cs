using System;
using System.Drawing;
using System.Drawing.Drawing2D;
using System.IO;
using System.Reflection;
using System.Runtime.InteropServices;
using System.Windows.Forms;

[assembly: AssemblyTitle("ShadowPlay NEXT - Setup UI Preview")]
[assembly: AssemblyProduct("ShadowPlay NEXT")]
[assembly: AssemblyCompany("Duluka Studios")]

internal sealed class PreviewForm : Form {
    const int W = 920, H = 610;
    static readonly Color Bg = ColorTranslator.FromHtml(LauncherTheme.Background);
    static readonly Color PanelBg = ColorTranslator.FromHtml(LauncherTheme.Panel);
    static readonly Color Border = ColorTranslator.FromHtml(LauncherTheme.Border);
    static readonly Color Green = ColorTranslator.FromHtml(LauncherTheme.Green);
    static readonly Color Bright = ColorTranslator.FromHtml(LauncherTheme.GreenBright);
    static readonly Color White = ColorTranslator.FromHtml(LauncherTheme.White);
    static readonly Color Muted = ColorTranslator.FromHtml(LauncherTheme.Muted);
    static readonly Color TextColor = ColorTranslator.FromHtml(LauncherTheme.Text);
    static readonly Color Side = Color.FromArgb(21,23,25);
    static readonly Color BlackGreen = Color.FromArgb(17,27,6);
    readonly Panel content, sidebar;
    readonly Button primary, back, cancel;
    readonly Label[] steps = new Label[3];
    readonly Timer timer = new Timer();
    Label progressLabel, progressDetail;
    ProgressTrack track;
    int stage = 0, progress = 0;
    bool snapshot;
    [DllImport("user32.dll")] static extern bool ReleaseCapture();
    [DllImport("user32.dll")] static extern IntPtr SendMessage(IntPtr h, int m, IntPtr w, IntPtr l);
    static Font F(float size, bool bold) { return new Font("Segoe UI", size, bold ? FontStyle.Bold : FontStyle.Regular, GraphicsUnit.Point); }
    static Label Txt(string text, float size, Color color, bool bold, int x, int y, int w, int h) {
        var l = new Label { Text=text, ForeColor=color, BackColor=Color.Transparent, Font=F(size,bold), AutoSize=false, TextAlign=ContentAlignment.MiddleLeft, Location=new Point(x,y), Size=new Size(w,h), UseMnemonic=false };
        return l;
    }
    static Panel Box(int x,int y,int w,int h,Color color) {return new Panel{Location=new Point(x,y),Size=new Size(w,h),BackColor=color};}
    static Button Btn(string text, int x, int y, int w, int h, bool accent) {
        Button b=new Button { Text=text, Font=F(10,true), Location=new Point(x,y), Size=new Size(w,h), FlatStyle=FlatStyle.Flat, BackColor=accent?Green:PanelBg, ForeColor=accent?BlackGreen:White, Cursor=Cursors.Hand, UseVisualStyleBackColor=false };
        b.FlatAppearance.BorderColor=accent?Green:Border;
        b.FlatAppearance.BorderSize=1;
        b.FlatAppearance.MouseOverBackColor=accent?Bright:Color.FromArgb(41,48,37);
        b.FlatAppearance.MouseDownBackColor=accent?Color.FromArgb(111,174,0):Side;
        return b;
    }
    void Drag(object sender,MouseEventArgs e){if(e.Button==MouseButtons.Left){ReleaseCapture();SendMessage(Handle,0xA1,(IntPtr)2,IntPtr.Zero);}}
    void AddStep(int index,string name,int y){
        var l=Txt(name,11,Muted,true,18,y,192,46);
        l.Padding=new Padding(12,0,0,0);
        l.Paint+=(sender,e)=>{if(l.BackColor==Color.FromArgb(37,43,33)){using(var b=new SolidBrush(Green))e.Graphics.FillRectangle(b,0,0,2,l.Height);}};sidebar.Controls.Add(l);steps[index]=l;
    }
    public PreviewForm(bool renderOnly) {
        snapshot=renderOnly;
        Text="ShadowPlay NEXT | Installer UI Preview"; AccessibleName=Text;
        StartPosition=FormStartPosition.CenterScreen; FormBorderStyle=FormBorderStyle.None; BackColor=Border;
        ClientSize=new Size(W,H); MinimumSize=Size; MaximumSize=Size; AutoScaleMode=AutoScaleMode.None; DoubleBuffered=true;
        Icon=Icon.ExtractAssociatedIcon(Application.ExecutablePath);
        Panel title=Box(1,1,W-2,54,Color.FromArgb(21,22,23)); Controls.Add(title); title.MouseDown+=Drag;
        var mark=new BrandMark{Location=new Point(20,14),Size=new Size(29,27)};title.Controls.Add(mark);mark.MouseDown+=Drag;
        Label name=Txt("SHADOWPLAY",13,White,true,61,0,151,54);title.Controls.Add(name);name.MouseDown+=Drag;
        Label next=Txt("NEXT",13,Bright,true,214,0,64,54);title.Controls.Add(next);next.MouseDown+=Drag;
        Label label=Txt("SETUP",9,Muted,true,283,0,70,54);title.Controls.Add(label);label.MouseDown+=Drag;
        Label preview=Txt("UI PREVIEW  /  NO PAYLOAD",9,Muted,true,570,0,275,54);preview.TextAlign=ContentAlignment.MiddleRight;title.Controls.Add(preview);preview.MouseDown+=Drag;
        Button close=Btn("×",872,9,35,35,false);close.Font=F(15,false);close.FlatAppearance.BorderSize=0;close.BackColor=title.BackColor;close.Click+=(s,e)=>Close();title.Controls.Add(close);
        sidebar=Box(1,55,226,500,Side);Controls.Add(sidebar);
        sidebar.Controls.Add(Txt("INSTALLATION",9,Muted,true,30,25,172,24));
        sidebar.Controls.Add(Txt("ShadowPlay NEXT",11,White,true,30,53,188,31));
        AddStep(0,"01   Welcome",114);AddStep(1,"02   Installation",170);AddStep(2,"03   Complete",226);
        sidebar.Controls.Add(Box(30,330,166,1,Border));
        sidebar.Controls.Add(Txt("RELEASE CHANNEL",9,Muted,true,30,344,170,25));
        var edition=Txt(LauncherTheme.Channel,10,Bright,true,30,372,170,25);sidebar.Controls.Add(edition);
        sidebar.Controls.Add(Txt("Version "+LauncherTheme.Version,9,Muted,false,30,400,172,25));
        sidebar.Controls.Add(Txt("DULUKA STUDIOS",9,Muted,true,30,456,172,26));
        content=Box(228,55,691,500,Bg);Controls.Add(content);
        Panel footer=Box(1,556,W-2,53,Side);Controls.Add(footer);
        footer.Controls.Add(Txt("PREVIEW  ·  No files or system settings are changed.",9,Muted,false,20,0,470,52));
        cancel=Btn("Cancel",556,8,92,37,false); back=Btn("Back",657,8,100,37,false);primary=Btn("Continue",766,8,132,37,true);
        footer.Controls.Add(cancel);footer.Controls.Add(back);footer.Controls.Add(primary);
        cancel.Click+=(s,e)=>Close();back.Click+=(s,e)=>{if(stage==1)ShowStage(0);};
        primary.Click+=(s,e)=>{if(stage==0)ShowStage(1);else if(stage==1){ShowStage(2);timer.Start();}else if(stage==3)Close();};
        AcceptButton=primary;CancelButton=cancel;
        timer.Interval=45;timer.Tick+=(s,e)=>{SetProgress(Math.Min(100,progress+2));if(progress>=100){timer.Stop();ShowStage(3);}};
        FormClosing+=(s,e)=>timer.Stop();
        ShowStage(0);
    }
    void StepState(int i){
        for(int n=0;n<steps.Length;n++){steps[n].BackColor=n==i?Color.FromArgb(37,43,33):Color.Transparent;steps[n].ForeColor=n==i?White:n<i?Bright:Muted;}
    }
    void Header(string eyebrow,string headline,string sub) {
        content.Controls.Add(Txt(eyebrow,9,Bright,true,32,24,610,24));
        content.Controls.Add(Txt(headline,25,White,true,30,51,629,56));
        content.Controls.Add(Txt(sub,10,TextColor,false,32,109,627,42));
    }
    void Card(int y,string heading,string line) {
        Panel c=Box(32,y,627,77,PanelBg);content.Controls.Add(c);c.Controls.Add(Box(0,0,2,77,Green));
        c.Controls.Add(Txt(heading,11,White,true,15,8,595,26));
        c.Controls.Add(Txt(line,9,Muted,false,15,37,595,28));
    }
    private void ShowStage(int n) {
        stage=n;content.SuspendLayout();
        while(content.Controls.Count>0){var c=content.Controls[0];content.Controls.Remove(c);c.Dispose();}
        StepState(n==0?0:n==3?2:1);
        back.Visible=n==1;cancel.Visible=n!=3;cancel.Enabled=true;primary.Enabled=n!=2;primary.Visible=true;
        if(n==0){
            primary.Text="Continue";
            Header("SHADOWPLAY NEXT   /   INSTALLER","Set up ShadowPlay NEXT","A new installation experience built from the Launcher design.");
            var banner=new PictureBox{Location=new Point(32,166),Size=new Size(627,202),SizeMode=PictureBoxSizeMode.StretchImage,BackColor=PanelBg};
            using(Stream stream=Assembly.GetExecutingAssembly().GetManifestResourceStream("launcher-brand.jpg"))
                if(stream!=null)using(Image image=Image.FromStream(stream))banner.Image=new Bitmap(image);
            banner.Disposed+=(s,e)=>{if(banner.Image!=null)banner.Image.Dispose();};
            content.Controls.Add(banner);
            content.Controls.Add(Txt("INSTALLER INTERFACE PREVIEW",10,Bright,true,32,387,620,25));
            content.Controls.Add(Txt("Explore the welcome, installation and completion screens. This preview does not contain an application package.",10,Muted,false,32,417,627,51));
        } else if(n==1){
            primary.Text="Preview install";
            Header("02   /   INSTALLATION","Installation options","Review the destination and installation details before continuing.");
            Card(169,"Installation location",Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.ProgramFiles),"ShadowPlay NEXT"));
            Card(260,"Package","ShadowPlay NEXT  ·  "+LauncherTheme.Channel+"  ·  "+LauncherTheme.Version);
            Card(351,"Preview mode","No application payload, registry writes, service changes or shortcuts.");
        } else if(n==2){
            primary.Text="Installing...";progress=0;
            Header("02   /   INSTALLATION","Installing ShadowPlay NEXT","Previewing the installer progress interface. No actual files are being copied.");
            Panel c=Box(32,179,627,192,PanelBg);content.Controls.Add(c);
            c.Controls.Add(Txt("Installation progress",12,White,true,19,17,575,30));
            track=new ProgressTrack{Location=new Point(20,70),Size=new Size(587,12),Percent=0};c.Controls.Add(track);
            progressLabel=Txt("0%",11,Bright,true,20,91,150,29);c.Controls.Add(progressLabel);
            progressDetail=Txt("Preparing preview...",10,Muted,false,20,129,580,33);c.Controls.Add(progressDetail);
            content.Controls.Add(Txt("SIMULATED PROGRESS  ·  Preview only",10,Muted,true,32,393,627,30));
        } else {
            primary.Text="Finish";
            Header("03   /   COMPLETE","Setup preview complete","The installer interface flow is ready to review.");
            Panel c=Box(32,179,627,168,PanelBg);content.Controls.Add(c);
            c.Controls.Add(Box(0,0,3,168,Green));
            c.Controls.Add(Txt("✓",34,Bright,true,22,22,72,65));
            c.Controls.Add(Txt("Preview completed",16,White,true,100,27,493,42));
            c.Controls.Add(Txt("No application files were installed. No Windows settings were changed.",10,Muted,false,100,80,492,54));
            content.Controls.Add(Txt("DULUKA STUDIOS  ·  SHADOWPLAY NEXT",10,Muted,true,32,385,627,30));
        }
        content.ResumeLayout();
        if(!snapshot)Activate();
    }
    void SetProgress(int p){
        progress=p; if(track!=null)track.Percent=p;if(progressLabel!=null)progressLabel.Text=p.ToString()+"%";
        if(progressDetail!=null)progressDetail.Text=p<25?"Preparing preview...":p<65?"Previewing package stage...":p<90?"Previewing component setup...":"Completing preview...";
    }
    internal int SelfTest(string dir) {
        if(!Directory.Exists(dir))Directory.CreateDirectory(dir);
        Show();Application.DoEvents();
        for(int n=0;n<4;n++){
            ShowStage(n);if(n==2)SetProgress(62);
            Application.DoEvents();
            using(var b=new Bitmap(ClientSize.Width,ClientSize.Height)){DrawToBitmap(b,new Rectangle(Point.Empty,ClientSize));b.Save(Path.Combine(dir,"setup-preview-"+n+".png"),System.Drawing.Imaging.ImageFormat.Png);}
        }
        if(stage!=3 || primary.Text!="Finish" || progress!=62 || back.Visible || cancel.Visible) return 2;
        Close();return 0;
    }
    sealed class BrandMark:Control{
        protected override void OnPaint(PaintEventArgs e){e.Graphics.SmoothingMode=SmoothingMode.AntiAlias;using(var p=new Pen(Green,2)){e.Graphics.DrawPolygon(p,new[]{new Point(6,2),new Point(27,2),new Point(22,24),new Point(1,24)});e.Graphics.DrawPolygon(p,new[]{new Point(10,8),new Point(21,7),new Point(17,17),new Point(7,17)});}using(var b=new SolidBrush(Bright))e.Graphics.FillRectangle(b,12,11,5,5);}
    }
    sealed class ProgressTrack:Control{
        int value;public int Percent{get{return value;}set{this.value=value;Invalidate();}}
        protected override void OnPaint(PaintEventArgs e){using(var b=new SolidBrush(Border))e.Graphics.FillRectangle(b,ClientRectangle);using(var b=new SolidBrush(Green))e.Graphics.FillRectangle(b,0,0,(int)(Width*value/100.0),Height);}
    }
    [STAThread] static int Main(string[] args) {
        Application.EnableVisualStyles();Application.SetCompatibleTextRenderingDefault(false);
        if(args.Length==2&&args[0]=="--self-test"){using(var f=new PreviewForm(true))return f.SelfTest(args[1]);}
        if(args.Length!=0)return 3;
        Application.Run(new PreviewForm(false));return 0;
    }
}