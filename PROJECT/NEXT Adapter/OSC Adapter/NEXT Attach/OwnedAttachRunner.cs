using System.Diagnostics;
using System.Security.Cryptography;
internal static class OwnedAttachRunner
{
    private const string FixtureHash = "D10B98CFC793191F140F61DDA283D62C3338978681ACA067DE3E9E5033ADAF73";
    private const string ModuleHash = "F765945F8EFBC9B9DAE2EE968ECB1452BBD797C53E1F235A6A456BD50097ECA3";
    private static string Digest(string path) { using var file = File.OpenRead(path); return Convert.ToHexString(SHA256.HashData(file)); }
    internal static async Task<int> RunAsync()
    {
        var root = AppContext.BaseDirectory;
        var fixture = Path.Combine(root, "next_visual_autostart_fixture.exe");
        var dll = Path.Combine(root, "OSC Adapter Hook.dll");
        if (!File.Exists(fixture) || !File.Exists(dll) || Digest(fixture) != FixtureHash || Digest(dll) != ModuleHash)
        { Console.Error.WriteLine("Owned artifacts not verified; refused."); return 2; }
        using var cts = new CancellationTokenSource(TimeSpan.FromSeconds(25));
        using var child = new Process { StartInfo = new ProcessStartInfo(fixture) {
            WorkingDirectory = root, UseShellExecute = false, CreateNoWindow = true,
            RedirectStandardInput = true, RedirectStandardOutput = true, RedirectStandardError = true
        }};
        if (!child.Start()) return 3;
        var errors = child.StandardError.ReadToEndAsync(cts.Token);
        try {
            var first = await child.StandardOutput.ReadLineAsync(cts.Token);
            Console.WriteLine(first);
            if (first != "READY: owned DX11 fixture running; awaiting ATTACH" || child.HasExited) return 4;
            await Task.Delay(500, cts.Token);
            if(child.HasExited) return 5;
            Console.WriteLine($"NEXT Attach: owned child PID={child.Id}; post-start load request");
            await child.StandardInput.WriteLineAsync("ATTACH"); await child.StandardInput.FlushAsync(cts.Token);
            var output = await child.StandardOutput.ReadToEndAsync(cts.Token);
            await child.WaitForExitAsync(cts.Token);
            Console.Write(output); Console.Error.Write(await errors);
            if(child.ExitCode != 0 || !output.Contains("targetPixel=0xff2020ff expected=0xff2020ff") ||
                !output.Contains("PASS: plain local module load")) return 6;
            Console.WriteLine("PASS: NEXT Attach controlled late-load, exact DX11 pixel and clean stop.");
            return 0;
        } catch(OperationCanceledException) { Console.Error.WriteLine("Owned fixture timeout."); return 7; }
        finally {
            if(!child.HasExited) { child.Kill(entireProcessTree:true); await child.WaitForExitAsync(); }
        }
    }
}
