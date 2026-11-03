using System.Net.Mail;
using System.Net.Http.Json;
using System.Text.Json;

namespace Duluka.Server.Integrations;

/// <summary>Server-side email shape check. Deliberately stricter than the
/// CBT1 application validator because this address receives security mail.
/// MailAddress.TryCreate alone accepts exotic forms that confuse operators.</summary>
public static class EmailPolicy
{
    private static readonly System.Text.RegularExpressions.Regex Pattern =
        new("^[A-Za-z0-9._%+-]+@[A-Za-z0-9.-]+\\.[A-Za-z]{2,}$",
            System.Text.RegularExpressions.RegexOptions.Compiled);

    public static bool IsValid(string? email) =>
        !string.IsNullOrWhiteSpace(email) && email.Length <= 254 && Pattern.IsMatch(email);
}

/// <summary>
/// Outbound SMTP for account security mail (password reset links). ALL
/// credentials come from configuration/environment ONLY — never stored in the
/// database (same hard rule as DULUKA_GitHub__ClientSecret):
///   DULUKA_Smtp__Host, DULUKA_Smtp__Port, DULUKA_Smtp__User,
///   DULUKA_Smtp__Pass, DULUKA_Smtp__From
/// When Host is empty the sender is UNCONFIGURED and every send request fails
/// closed (the caller replies generically, no token is ever generated).
/// SmtpClient is used deliberately: zero new dependencies for a v0 feature.
/// </summary>
public sealed class EmailSender(IConfiguration config, ILogger<EmailSender> logger)
{
    private string Host => config["Smtp:Host"] ?? "";
    private int Port => config.GetValue("Smtp:Port", 587);
    private string User => config["Smtp:User"] ?? "";
    private string Pass => config["Smtp:Pass"] ?? "";
    private string From => config["Smtp:From"] ?? "";
    /// <summary>Friendly sender name shown in mail clients, e.g.
    /// "Duluka Account &lt;from@address&gt;". DULUKA_Smtp__FromName.</summary>
    private string FromName => config["Smtp:FromName"] ?? "Duluka Account";

    public bool IsConfigured =>
        !string.IsNullOrWhiteSpace(Host) && !string.IsNullOrWhiteSpace(From);

    /// <summary>Send a plain-text mail. Throws on ANY failure — callers decide
    /// how much of that reaches the client (security mail: never echo it).</summary>
    public async Task SendAsync(string to, string subject, string body, string? htmlBody = null)
    {
        if (!IsConfigured)
            throw new InvalidOperationException("email_not_configured");
        using var message = new MailMessage
        {
            From = new MailAddress(From, FromName),
            Subject = subject,
        };
        message.To.Add(new MailAddress(to));
        if (htmlBody is null)
        {
            message.Body = body;
        }
        else
        {
            // Proper multipart/alternative: Body = plain fallback, HTML as an
            // alternate view — mail clients pick the richest part they support.
            message.Body = body;
            message.AlternateViews.Add(AlternateView.CreateAlternateViewFromString(
                htmlBody, new System.Net.Mime.ContentType("text/html; charset=utf-8")));
        }
        using var client = Port is > 0 and <= 65535
            ? new SmtpClient(Host, Port) : new SmtpClient(Host);
        client.EnableSsl = true;
        if (!string.IsNullOrWhiteSpace(User))
        {
            client.UseDefaultCredentials = false;
            client.Credentials = new System.Net.NetworkCredential(User, Pass);
        }
        await client.SendMailAsync(message);
        logger.LogInformation("Security mail sent to {To} via {Host}:{Port}",
            to, Host, Port);
    }

    /// <summary>Branded HTML password-reset mail. Presentation lives here so
    /// the caller passes only the link and the DID. Inline styles only — mail
    /// clients strip stylesheets; light background renders everywhere.</summary>
    public Task SendPasswordResetAsync(string to, string resetLink, string did)
    {
        string plain =
            "A password reset was requested for your Duluka Account.\n\n" +
            "Open this link within 15 minutes to choose a new password:\n" + resetLink + "\n\n" +
            "If you did not request this, ignore this mail — the link can be used only once.\n" +
            did;
        string html =
            "<!doctype html><html><body style=\"margin:0;padding:0;background:#eef1ec;font-family:'Segoe UI',Helvetica,Arial,sans-serif;\">" +
            "<table role=\"presentation\" width=\"100%\" cellpadding=\"0\" cellspacing=\"0\" style=\"background:#eef1ec;padding:28px 12px;\"><tr><td align=\"center\">" +
            "<table role=\"presentation\" width=\"560\" cellpadding=\"0\" cellspacing=\"0\" style=\"max-width:560px;width:100%;border:1px solid #d9dfd2;background:#ffffff;\">" +
            "<tr><td style=\"background:#0a0f08;padding:26px 30px;\">" +
            "<div style=\"font:800 20px/1 'Segoe UI',Helvetica,Arial,sans-serif;color:#ffffff;letter-spacing:1px;\">DULUKA <span style=\"color:#76b900;\">ACCOUNT</span></div>" +
            "<div style=\"font:700 10px/1 Arial,sans-serif;color:#76b900;letter-spacing:3px;margin-top:10px;\">ACCOUNT SECURITY · CBT1</div>" +
            "</td></tr>" +
            "<tr><td style=\"padding:28px 30px 6px 30px;\">" +
            "<h1 style=\"font:600 24px/1.25 'Segoe UI',Helvetica,Arial,sans-serif;color:#12160e;margin:0;\">Reset your password</h1>" +
            "<p style=\"font:14px/1.65 Arial,sans-serif;color:#3a4238;margin:14px 0 0;\">Someone requested a password reset for your Duluka Account. Click the button below within <b>15 minutes</b> to choose a new password.</p>" +
            "</td></tr>" +
            "<tr><td style=\"padding:20px 30px 4px 30px;\">" +
            "<a href=\"" + System.Net.WebUtility.HtmlEncode(resetLink) + "\" style=\"display:block;background:#76b900;color:#06130a;text-align:center;padding:15px 18px;font:bold 15px/1 'Segoe UI',Helvetica,Arial,sans-serif;text-decoration:none;letter-spacing:.4px;\">RESET PASSWORD</a>" +
            "<p style=\"font:12px/1.5 Arial,sans-serif;color:#6e7866;margin:16px 0 0;word-break:break-all;\">Button not working? Copy this link:<br>" + System.Net.WebUtility.HtmlEncode(resetLink) + "</p>" +
            "</td></tr>" +
            "<tr><td style=\"padding:22px 30px 26px 30px;border-top:1px solid #eef1ec;\">" +
            "<p style=\"font:12px/1.6 Arial,sans-serif;color:#8a9384;margin:0;\">Didn't request this? Ignore this mail — the link is single-use and expires in 15 minutes.</p>" +
            "<p style=\"font:11px/1.5 Consolas,monospace;color:#a0a89b;margin:10px 0 0;\">" + System.Net.WebUtility.HtmlEncode(did) + "</p>" +
            "<p style=\"font:11px/1.5 Arial,sans-serif;color:#c0c6ba;margin:10px 0 0;\">Duluka Account — one identity, every device.</ · Bangkok, Thailand</p>" +
            "</td></tr>" +
            "</table></td></tr></table></body></html>";
        return SendAsync(to, "Duluka Account — password reset", plain, html);
    }
}

/// <summary>
/// Fire-and-forget Discord webhook notifier (new CBT1 applications). The
/// webhook URL is a bearer secret — configuration/environment ONLY:
///   DULUKA_Discord__WebhookUrl
/// A missing or failing webhook NEVER fails the request that triggered it.
/// </summary>
public sealed class DiscordNotifier(IHttpClientFactory factory, IConfiguration config, ILogger<DiscordNotifier> logger)
{
    private string WebhookUrl => (config["Discord:WebhookUrl"] ?? "").Trim();

    public bool IsConfigured => WebhookUrl.Length > 0 &&
        WebhookUrl.StartsWith("https://", StringComparison.OrdinalIgnoreCase);

    /// <summary>Post a simple message embed. Returns false when unconfigured
    /// or when Discord rejects (logged, swallowed).</summary>
    public async Task<bool> PostAsync(string content)
    {
        if (!IsConfigured) return false;
        try
        {
            var client = factory.CreateClient("discord");
            using var response = await client.PostAsJsonAsync(WebhookUrl,
                new { content, username = "Duluka Account" });
            if (!response.IsSuccessStatusCode)
                logger.LogWarning("Discord webhook rejected: {Status}", response.StatusCode);
            return response.IsSuccessStatusCode;
        }
        catch (Exception ex)
        {
            logger.LogWarning(ex, "Discord webhook delivery failed");
            return false;
        }
    }
}

/// <summary>
/// Health of the ACCOUNT SERVICE stack as seen from the operator console:
///   local  — the shared account API process (5116) answering /healthz
///   funnel — the PUBLIC tunnel URL answering end-to-end (cloudflared/tailscale
///            + the API in one check; a failure isolates the public path)
/// Configuration: AccountService:LocalHealthUrl / AccountService:PublicHealthUrl.
/// </summary>
public sealed class ServiceStatus(IHttpClientFactory factory, IConfiguration config, ILogger<ServiceStatus> logger)
{
    private string LocalUrl => config["AccountService:LocalHealthUrl"] ?? "http://127.0.0.1:5116/healthz";
    private string PublicUrl => config["AccountService:PublicHealthUrl"]
        ?? "https://aorus-desktop.taile6314b.ts.net/healthz";

    public async Task<(bool Local, bool Funnel, string? FunnelUrl)> CheckAsync(CancellationToken ct = default)
    {
        var local = await PingAsync(LocalUrl, TimeSpan.FromSeconds(2), ct);
        var funnelUrl = PublicUrl;
        var funnel = funnelUrl.Length > 0 && await PingAsync(funnelUrl, TimeSpan.FromSeconds(4), ct);
        if (!local) logger.LogWarning("Account service local health check FAILED ({Url})", LocalUrl);
        return (local, funnel, funnelUrl.Length > 0 ? funnelUrl : null);
    }

    private async Task<bool> PingAsync(string url, TimeSpan timeout, CancellationToken ct)
    {
        try
        {
            var client = factory.CreateClient("status");
            client.Timeout = timeout;
            using var response = await client.GetAsync(url, HttpCompletionOption.ResponseHeadersRead, ct);
            return response.IsSuccessStatusCode;
        }
        catch (Exception ex)
        {
            logger.LogInformation("Health ping {Url} failed: {Message}", url, ex.Message);
            return false;
        }
    }
}
