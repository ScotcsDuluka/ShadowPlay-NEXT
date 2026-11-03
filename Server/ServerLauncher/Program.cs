using System.Diagnostics;
using System.Text.Json;

namespace DulukaLauncher;

internal static class Program
{
    [STAThread]
    static void Main()
    {
        ApplicationConfiguration.Initialize();
        Application.Run(new MainForm());
    }
}

public class MainForm : Form
{
    // ── paths ──
    TextBox txtRoot;
    // ── ค่าที่กรอกได้ ──
    TextBox txtGhSecret, txtGhRedirect, txtSmtpHost, txtSmtpPort, txtSmtpUser, txtSmtpPass, txtSmtpFrom, txtFromName, txtDiscord;
    // ── สถานะ + log ──
    Label lblAcc, lblAdmin, lblFunnel;
    TextBox txtLog;
    System.Windows.Forms.Timer timer;
    HttpClient http = new() { Timeout = TimeSpan.FromSeconds(2) };
    string ConfigPath => Path.Combine(
        Environment.GetFolderPath(Environment.SpecialFolder.LocalApplicationData),
        "DulukaAccount", "Launcher", "config.json");

    public MainForm()
    {
        Text = "Duluka Launcher — เปิดระบบ Server";
        Width = 860; Height = 760;
        StartPosition = FormStartPosition.CenterScreen;
        Font = new Font("Segoe UI", 9.5f);

        var root = 10;
        void Lbl(int x, int y, string t) { var l = new Label { Text = t, Location = new Point(x, y), AutoSize = true }; Controls.Add(l); }
        TextBox Box(int x, int y, int w, string v = "", bool pass = false)
        {
            var t = new TextBox { Location = new Point(x, y), Width = w, UseSystemPasswordChar = pass, Text = v };
            Controls.Add(t); return t;
        }
        Button Btn(int x, int y, int w, int h, string t, EventHandler onClick)
        {
            var b = new Button { Text = t, Location = new Point(x, y), Size = new Size(w, h) };
            b.Click += onClick; Controls.Add(b); return b;
        }

        // ── โฟลเดอร์โปรเจกต์ ──
        Lbl(root, root, "โฟลเดอร์ Server:");
        txtRoot = Box(root + 110, root - 3, 700, @"C:\My Project\NVIDIA-Shadowplay\Server");

        // ── ปุ่มควบคุมหลัก ──
        int y = root + 34;
        var bAcc = Btn(root, y, 250, 38, "▶ เริ่มระบบบัญชี (5116 + Funnel)", (s, e) => RunScript("start-shared-account-funnel.ps1", "-Start"));
        var bAccStop = Btn(root + 260, y, 120, 38, "■ หยุด", (s, e) => RunScript("start-shared-account-funnel.ps1", "-Stop"));
        var bAccCheck = Btn(root + 390, y, 120, 38, "ตรวจระบบ", (s, e) => RunScript("start-shared-account-funnel.ps1", "-CheckOnly"));
        lblAcc = new Label { Text = "● ?", Location = new Point(root + 520, y + 10), AutoSize = true, Font = new Font("Segoe UI", 10, FontStyle.Bold) };
        Controls.Add(lblAcc);

        y += 48;
        var bAdmin = Btn(root, y, 250, 38, "▶ เริ่ม Local Admin (5117)", (s, e) => RunScript("start-local-admin.ps1", ""));
        var bAdminStop = Btn(root + 260, y, 120, 38, "■ หยุด", (s, e) => StopPort(5117));
        var bOpen = Btn(root + 390, y, 120, 38, "🌐 Admin", (s, e) => Open("http://127.0.0.1:5117/admin"));
        var bWeb = Btn(root + 520, y, 180, 38, "🌐 เว็บหลัก", (s, e) => Open("https://shadowplay-next.pages.dev/"));
        lblAdmin = new Label { Text = "● ?", Location = new Point(root + 710, y + 10), AutoSize = true, Font = new Font("Segoe UI", 10, FontStyle.Bold) };
        Controls.Add(lblAdmin);

        y += 56;
        Lbl(root, y, "สถานะ Funnel สาธารณะ:");
        lblFunnel = new Label { Text = "● ?", Location = new Point(root + 150, y), AutoSize = true, Font = new Font("Segoe UI", 10, FontStyle.Bold) };
        Controls.Add(lblFunnel);

        // ── กลุ่มค่าที่กรอกได้ (env สำหรับระบบ) ──
        y += 34;
        var grp = new GroupBox { Text = "ค่าต่าง ๆ (กรอกครั้งเดียว จำให้อัตโนมัติ)", Location = new Point(root, y), Size = new Size(820, 210) };
        Controls.Add(grp);
        int gx = 12, gy = 26;
        void GLbl(int x, int yy, string t) { grp.Controls.Add(new Label { Text = t, Location = new Point(x, yy), AutoSize = true }); }
        TextBox GBox(int x, int yy, int w, string name, bool pass = false)
        {
            var t = new TextBox { Location = new Point(x, yy), Width = w, Name = name, UseSystemPasswordChar = pass };
            grp.Controls.Add(t); return t;
        }
        GLbl(gx, gy, "GitHub ClientSecret:");           txtGhSecret = GBox(gx + 150, gy - 3, 240, "ghSecret", true);
        GLbl(gx + 400, gy, "GitHub Web Redirect URI:"); txtGhRedirect = GBox(gx + 560, gy - 3, 240, "ghRedirect");
        gy += 32;
        GLbl(gx, gy, "SMTP Host:");                     txtSmtpHost = GBox(gx + 150, gy - 3, 240, "smtpHost");
        GLbl(gx + 400, gy, "SMTP Port:");               txtSmtpPort = GBox(gx + 560, gy - 3, 240, "smtpPort");
        gy += 32;
        GLbl(gx, gy, "SMTP User:");                     txtSmtpUser = GBox(gx + 150, gy - 3, 240, "smtpUser");
        GLbl(gx + 400, gy, "SMTP Pass:");               txtSmtpPass = GBox(gx + 560, gy - 3, 240, "smtpPass", true);
        gy += 32;
        GLbl(gx, gy, "SMTP From (อีเมลผู้ส่ง):");        txtSmtpFrom = GBox(gx + 150, gy - 3, 240, "smtpFrom");
        GLbl(gx + 400, gy, "ชื่อผู้ส่ง (FromName):");     txtFromName = GBox(gx + 560, gy - 3, 240, "fromName");
        gy += 32;
        GLbl(gx, gy, "Discord Webhook (ไม่มีก็ปล่อยว่าง):"); txtDiscord = GBox(gx + 220, gy - 3, 400, "discord");
        Btn(700, gy - 4, 100, 30, "💾 บันทึกค่า", (s, e) => SaveConfig());

        // ── Log ──
        y += 220;
        Lbl(root, y, "Log:");
        txtLog = new TextBox
        {
            Location = new Point(root, y + 22), Size = new Size(820, 170),
            Multiline = true, ScrollBars = ScrollBars.Vertical,
            ReadOnly = true, BackColor = Color.FromArgb(12, 14, 12),
            ForeColor = Color.FromArgb(154, 222, 46), Font = new Font("Consolas", 9)
        };
        Controls.Add(txtLog);

        LoadConfig();
        timer = new System.Windows.Forms.Timer { Interval = 3000 };
        timer.Tick += async (s, e) => await Poll();
        timer.Start();
        _ = Poll();
        FormClosing += (s, e) => { /* ปิดหน้าต่างไม่ได้หมายถึงหยุด server */ };
    }

    void Log(string line)
    {
        if (txtLog.InvokeRequired) { txtLog.BeginInvoke(() => Log(line)); return; }
        txtLog.AppendText("[" + DateTime.Now.ToString("HH:mm:ss") + "] " + line + Environment.NewLine);
    }

    // ── สั่งสคริปต์ PowerShell ของระบบ (env จากช่องกรอก จะไหลต่อถึง server) ──
    void RunScript(string script, string args)
    {
        var root = txtRoot.Text.Trim();
        var path = Path.Combine(root, script);
        if (!File.Exists(path)) { Log("ไม่พบสคริปต์: " + path); return; }
        ApplyEnv();
        Log("รัน: " + script + " " + args);
        Task.Run(() =>
        {
            try
            {
                var psi = new ProcessStartInfo
                {
                    FileName = "powershell",
                    Arguments = "-NoProfile -ExecutionPolicy Bypass -File \"" + path + "\"" + (args.Length > 0 ? " " + args : ""),
                    WorkingDirectory = root,
                    UseShellExecute = false,
                    RedirectStandardOutput = true,
                    RedirectStandardError = true,
                    CreateNoWindow = true,
                };
                using var p = Process.Start(psi);
                string o = p.StandardOutput.ReadToEnd(), er = p.StandardError.ReadToEnd();
                p.WaitForExit();
                foreach (var line in (o + er).Split('\n'))
                    if (!string.IsNullOrWhiteSpace(line)) Log("  " + line.Trim());
                Log(script + " → จบ (exit " + p.ExitCode + ")");
            }
            catch (Exception ex) { Log("ผิดพลาด: " + ex.Message); }
        });
    }

    void StopPort(int port)
    {
        Task.Run(() =>
        {
            try
            {
                var psi = new ProcessStartInfo
                {
                    FileName = "powershell",
                    Arguments = "-NoProfile -Command \"Get-NetTCPConnection -LocalPort " + port + " -State Listen -ErrorAction SilentlyContinue | ForEach-Object { Stop-Process -Id $_.OwningProcess -Force }\"",
                    CreateNoWindow = true, UseShellExecute = false,
                    RedirectStandardOutput = true, RedirectStandardError = true,
                };
                using var p = Process.Start(psi);
                p.WaitForExit();
                Log("หยุดพอร์ต " + port + " แล้ว");
            }
            catch (Exception ex) { Log("ผิดพลาด: " + ex.Message); }
        });
    }

    void Open(string url) { Log("เปิด " + url); Process.Start(new ProcessStartInfo(url) { UseShellExecute = true }); }

    // ── env ให้ลูกทุกตัว (สคริปต์/server) ──
    void ApplyEnv()
    {
        void Set(string k, string v) { if (!string.IsNullOrWhiteSpace(v)) Environment.SetEnvironmentVariable(k, v.Trim()); }
        Set("DULUKA_GitHub__ClientSecret", txtGhSecret.Text);
        Set("DULUKA_GitHub__WebRedirectUri", txtGhRedirect.Text);
        Set("DULUKA_Smtp__Host", txtSmtpHost.Text);
        Set("DULUKA_Smtp__Port", txtSmtpPort.Text);
        Set("DULUKA_Smtp__User", txtSmtpUser.Text);
        Set("DULUKA_Smtp__Pass", txtSmtpPass.Text);
        Set("DULUKA_Smtp__From", txtSmtpFrom.Text);
        Set("DULUKA_Smtp__FromName", txtFromName.Text);
        Set("DULUKA_Discord__WebhookUrl", txtDiscord.Text);
    }

    // ── บันทึก/โหลดค่า ──
    void SaveConfig()
    {
        Directory.CreateDirectory(Path.GetDirectoryName(ConfigPath));
        var map = new Dictionary<string, string> { ["root"] = txtRoot.Text };
        foreach (Control c in Controls)
            if (c is GroupBox gb)
                foreach (Control g in gb.Controls)
                    if (g is TextBox tb) map[tb.Name] = tb.Text;
        File.WriteAllText(ConfigPath, JsonSerializer.Serialize(map, new JsonSerializerOptions { WriteIndented = true }));
        Log("บันทึกค่าแล้ว → " + ConfigPath);
    }

    void LoadConfig()
    {
        try
        {
            if (!File.Exists(ConfigPath)) { Log("ยังไม่มีไฟล์ค่าที่บันทึกไว้ (กรอกครั้งแรกแล้วกด 💾 บันทึกค่า)"); return; }
            var map = JsonSerializer.Deserialize<Dictionary<string, string>>(File.ReadAllText(ConfigPath));
            foreach (Control c in Controls)
            {
                if (c is TextBox tb && map.TryGetValue(tb.Name, out var v)) tb.Text = v;
                if (c is GroupBox gb)
                    foreach (Control g in gb.Controls)
                        if (g is TextBox tb2 && map.TryGetValue(tb2.Name, out var v2)) tb2.Text = v2;
            }
            Log("โหลดค่าจากรอบก่อนแล้ว");
        }
        catch (Exception ex) { Log("โหลดค่าไม่สำเร็จ: " + ex.Message); }
    }

    // ── สถานะรอบ ๆ ──
    async Task Poll()
    {
        lblAcc.Text = "● " + (await Ping("http://127.0.0.1:5116/healthz") ? "5116 ทำงาน" : "5116 หยุด");
        lblAcc.ForeColor = lblAcc.Text.Contains("ทำงาน") ? Color.FromArgb(118, 185, 0) : Color.IndianRed;
        lblAdmin.Text = "● " + (await Ping("http://127.0.0.1:5117/healthz") ? "5117 ทำงาน" : "5117 หยุด");
        lblAdmin.ForeColor = lblAdmin.Text.Contains("ทำงาน") ? Color.FromArgb(118, 185, 0) : Color.IndianRed;
        var funnel = await Ping("https://aorus-desktop.taile6314b.ts.net/healthz");
        lblFunnel.Text = "● " + (funnel ? "Funnel ออนไลน์" : "Funnel ออฟไลน์");
        lblFunnel.ForeColor = funnel ? Color.FromArgb(118, 185, 0) : Color.IndianRed;
    }

    async Task<bool> Ping(string url)
    {
        try { using var r = await http.GetAsync(url); return r.IsSuccessStatusCode; }
        catch { return false; }
    }
}
