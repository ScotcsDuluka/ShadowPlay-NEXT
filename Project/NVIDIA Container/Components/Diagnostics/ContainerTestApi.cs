using System;
using System.Collections.Generic;
using System.IO;
using System.Net;
using System.Net.Sockets;
using System.Text.Json;
using System.Threading.Tasks;

/// <summary>
/// Loopback control API host: transport, request security, and production
/// forwarding (ontology, game watcher, OSC adapter, capture gateway, GPU routes,
/// OBS runtime). The simulated ShadowPlay/NvCamera/Duluka state machine with its
/// gates and testMode marks lives in ContainerSimulatedDispatch; Dispatch serves
/// the OBS runtime routes and delegates the rest to it.
/// </summary>
// Global-namespace convention matches NvContainer.cs.
internal sealed class ContainerTestApi
{
    private readonly bool _enabled;
    private readonly TcpListener _listener;
    private readonly Action<string> _log;
    private readonly Action<JsonElement> _publishEvents;
    private readonly Func<JsonElement, bool> _publishHotkeyEvents;
    private readonly ObsRuntime _obsRuntime;
    private readonly Func<int, long, bool> _markNvGraphicsReady;
    private readonly Func<object> _getNvGraphicsStatus;
    private readonly Func<bool> _openNvGraphics;
    private readonly ApplicationOntologyClient _applicationOntologyClient;
    private readonly GameWatcher _gameWatcher;
    private readonly OscAdapterLifecycle _oscAdapterLifecycle;
    private readonly Func<object> _getCaptureEngineCatalog;
    private readonly Func<object> _getCaptureWorkerStatus;
    private readonly Func<object> _getCaptureCapabilities;
    private readonly Func<object> _getCaptureContract;
    private readonly Func<bool, JsonElement, (int Status, object Response)> _forwardRecordCommand;
    private readonly Func<(int Status, object Response)> _getCaptureDisplays;
    private readonly Func<bool, JsonElement, (int Status, object Response)> _forwardDisplayCommand;
    private readonly object _stateLock = new object();
    private readonly ContainerSimulatedDispatch _simulated;
    private int _lastReadyPidLogged;
    private int _lastRejectedReadyPidLogged;

    internal ContainerTestApi(bool enabled, int port, Action<string> log,
        Action<JsonElement> publishEvents, ObsRuntime obsRuntime,
        Func<int, long, bool> markNvGraphicsReady, Func<object> getNvGraphicsStatus,
        Func<bool> openNvGraphics, ApplicationOntologyClient applicationOntologyClient,
        GameWatcher gameWatcher, OscAdapterLifecycle oscAdapterLifecycle,
        Func<object> getCaptureEngineCatalog, Func<object> getCaptureWorkerStatus,
        Func<object> getCaptureCapabilities,
        Func<bool, JsonElement, (int Status, object Response)> forwardRecordCommand,
        Func<(int Status, object Response)> getCaptureDisplays,
        Func<bool, JsonElement, (int Status, object Response)> forwardDisplayCommand,
        Func<object> getCaptureContract, Func<JsonElement, bool> publishHotkeyEvents = null)
    {
        _enabled = enabled;
        _simulated = new ContainerSimulatedDispatch(enabled);
        _log = log;
        _publishEvents = publishEvents;
        _publishHotkeyEvents = publishHotkeyEvents;
        _obsRuntime = obsRuntime;
        _markNvGraphicsReady = markNvGraphicsReady;
        _getNvGraphicsStatus = getNvGraphicsStatus;
        _openNvGraphics = openNvGraphics;
        _applicationOntologyClient = applicationOntologyClient;
        _gameWatcher = gameWatcher;
        _oscAdapterLifecycle = oscAdapterLifecycle;
        _getCaptureEngineCatalog = getCaptureEngineCatalog;
        _getCaptureWorkerStatus = getCaptureWorkerStatus;
        _getCaptureCapabilities = getCaptureCapabilities;
        _getCaptureContract = getCaptureContract;
        _forwardRecordCommand = forwardRecordCommand;
        _getCaptureDisplays = getCaptureDisplays;
        _forwardDisplayCommand = forwardDisplayCommand;
        _listener = new TcpListener(IPAddress.Loopback, port);
    }

    internal void Start()
    {
        try
        {
            _listener.Start();
            _log("[test-api] listening on 127.0.0.1:" + ((IPEndPoint)_listener.LocalEndpoint).Port);
            _ = AcceptRequests();
        }
        catch (Exception ex)
        {
            _log("[test-api] failed to start: " + ex.Message);
        }
    }

    private async Task AcceptRequests()
    {
        while (true)
        {
            TcpClient client;
            try
            {
                client = await _listener.AcceptTcpClientAsync().ConfigureAwait(false);
            }
            catch (SocketException)
            {
                return;
            }

            _ = Task.Run(() => HandleRequest(client));
        }
    }

    private void HandleRequest(TcpClient client)
    {
        using (client)
        {
            try
            {
                // A loopback client that connects but never sends headers must not pin a
                // worker thread forever; these are synchronous Stream reads/writes.
                client.ReceiveTimeout = 3000;
                client.SendTimeout = 3000;
                client.NoDelay = true;

                var remote = client.Client.RemoteEndPoint as IPEndPoint;
                var stream = client.GetStream();
                if (remote == null || !IPAddress.IsLoopback(remote.Address))
                {
                    Write(stream, 403, new { error = "loopback only" });
                    return;
                }

                var request = ReadRequest(stream);
                var security = ControlRequestSecurity.Validate(request.Method, request.Headers);
                if (security.Status != 200)
                {
                    Write(stream, security.Status, new { error = security.Error });
                    return;
                }
                if (request.Method == "GET" && request.Path == "/v1/ontology/status")
                {
                    var result = _applicationOntologyClient.GetStatus();
                    Write(stream, result.StatusCode, result.Body);
                    return;
                }

                if (request.Method == "GET" && request.Path == "/v1/game-watcher/status")
                {
                    Write(stream, 200, _gameWatcher.GetStatus());
                    return;
                }

                if (request.Method == "GET" &&
                    request.Path is "/v1/osc-adapter/status" or "/v1/hook-overlay/status")
                {
                    Write(stream, 200, _oscAdapterLifecycle.GetStatus());
                    return;
                }

                if (request.Method == "POST" && request.Path == "/v1/ontology/resolve")
                {
                    if (request.Body.Length > 16 * 1024)
                    {
                        Write(stream, 413, new
                        {
                            error = new { code = "invalid_request", message = "Request body exceeds 16 KiB." }
                        });
                        return;
                    }

                    using var ontologyDocument = JsonDocument.Parse(request.Body);
                    var result = _applicationOntologyClient.Resolve(ontologyDocument.RootElement);
                    Write(stream, result.StatusCode, result.Body);
                    return;
                }

                if (request.Method == "GET" && request.Path == "/v1/status")
                {
                    var obs = _obsRuntime?.GetStatus();
                    Write(stream, 200, new
                    {
                        ok = true,
                        testMode = _enabled,
                        obsEnabled = _obsRuntime?.Enabled ?? false,
                        obs
                    });
                    return;
                }

                if (request.Method == "GET" && request.Path == "/v1/capture/engines")
                {
                    Write(stream, 200, _getCaptureEngineCatalog());
                    return;
                }
                if (request.Method == "GET" && request.Path == "/v1/capture/status")
                {
                    Write(stream, 200, _getCaptureWorkerStatus());
                    return;
                }
                if (request.Method == "GET" && request.Path == "/v1/capture/contract")
                {
                    Write(stream, 200, _getCaptureContract());
                    return;
                }
                if (request.Method == "GET" && request.Path == "/v1/capture/capabilities")
                {
                    Write(stream, 200, _getCaptureCapabilities());
                    return;
                }
                if (request.Method == "POST" && request.Path is
                    "/v1/capture/record/start" or "/v1/capture/record/stop")
                {
                    using var commandDocument = JsonDocument.Parse(request.Body);
                    var result = _forwardRecordCommand(
                        request.Path == "/v1/capture/record/start", commandDocument.RootElement);
                    Write(stream, result.Status, result.Response);
                    return;
                }
                if (request.Method == "GET" && request.Path == "/v1/capture/displays")
                {
                    var result = _getCaptureDisplays();
                    Write(stream, result.Status, result.Response);
                    return;
                }
                if (request.Method == "POST" && request.Path is
                    "/v1/capture/display/select" or "/v1/capture/screenshot")
                {
                    if (request.Body.Length > 4096)
                    {
                        Write(stream, 413, new { saved = false, code = "capture_request_too_large" });
                        return;
                    }
                    using var displayDocument = JsonDocument.Parse(request.Body);
                    var result = _forwardDisplayCommand(
                        request.Path == "/v1/capture/screenshot", displayDocument.RootElement);
                    Write(stream, result.Status, result.Response);
                    return;
                }
                if (request.Path.StartsWith("/v1/capture/replay/", StringComparison.Ordinal))
                {
                    Write(stream, 501, new { code = "not_supported_by_worker_contract",
                        availability = "Unavailable" });
                    return;
                }

                if (request.Method == "GET" && request.Path == "/v1/gpu/graphics/status")
                {
                    Write(stream, 200, _getNvGraphicsStatus());
                    return;
                }
                if (request.Method == "POST" && request.Path == "/v1/gpu/graphics/open")
                {
                    if (!_openNvGraphics())
                    {
                        Write(stream, 503, new { error = "NvGraphics is not ready or its window is unavailable." });
                        return;
                    }
                    Write(stream, 200, new { opened = true });
                    return;
                }
                if (request.Method == "POST" && request.Path == "/v1/gpu/graphics/ready")
                {
                    using var readyDocument = JsonDocument.Parse(request.Body);
                    var pid = readyDocument.RootElement.TryGetProperty("pid", out var pidValue) &&
                        pidValue.TryGetInt32(out var processId) ? processId : 0;
                    var windowHandle = readyDocument.RootElement.TryGetProperty("windowHandle", out var handleValue) &&
                        handleValue.TryGetInt64(out var handle) ? handle : 0;
                    if (!_markNvGraphicsReady(pid, windowHandle))
                    {
                        lock (_stateLock)
                        {
                            if (_lastRejectedReadyPidLogged != pid)
                            {
                                _lastRejectedReadyPidLogged = pid;
                                _log("[NvGraphics] readiness rejected (PID " + pid + ", HWND " + windowHandle + ")");
                            }
                        }
                        Write(stream, 409, new { error = "NvGraphics process identity could not be verified." });
                        return;
                    }
                    lock (_stateLock)
                    {
                        if (_lastReadyPidLogged != pid)
                        {
                            _lastReadyPidLogged = pid;
                            _log("[NvGraphics] readiness accepted (PID " + pid + ")");
                        }
                    }
                    Write(stream, 200, new { ready = true, pid });
                    return;
                }

                if (request.Method == "POST" && request.Path.StartsWith("/v1/hotkey/", StringComparison.Ordinal))
                {
                    var name = request.Path.Substring("/v1/hotkey/".Length);
                    var hotkeyId = ContainerSimulatedDispatch.HotkeyId(name);
                    if (hotkeyId == null)
                    {
                        Write(stream, 404, new { error = "unknown hotkey" });
                        return;
                    }

                    var result = HotkeyRequest.Dispatch(name, hotkeyId, request.Headers,
                        _publishHotkeyEvents, _log, _enabled);
                    Write(stream, result.Status, result.Response);
                    return;
                }

                // NvGraphics GPU-state bridge: validated receive + fixed-name forward.
                if (request.Method == "POST" && request.Path == "/v1/gpu/runtime")
                {
                    var (status, response) = GpuRuntimeRoute.Handle(
                        request.Body, _publishEvents, _log);
                    Write(stream, status, response);
                    return;
                }
                if (request.Method == "POST" && request.Path == "/v1/gpu/preference")
                {
                    var (status, response) = GpuRuntimeRoute.HandlePreference(
                        request.Body, _publishEvents, _log);
                    Write(stream, status, response);
                    return;
                }
                if (request.Method == "POST" && request.Path == "/v1/gpu/inventory")
                {
                    var (status, response) = GpuRuntimeRoute.HandleInventory(
                        request.Body, _publishEvents, _log);
                    Write(stream, status, response);
                    return;
                }
                if (request.Method == "GET" && request.Path == "/v1/gpu/profiles")
                {
                    var (status, response) = GpuProfilesRoute.GetProfiles();
                    Write(stream, status, response);
                    return;
                }
                if (request.Method == "GET" && request.Path == "/v1/gpu/running-games")
                {
                    var (status, response) = GpuProfilesRoute.GetRunningGames();
                    Write(stream, status, response);
                    return;
                }
                if (request.Method == "POST" && request.Path == "/v1/gpu/profiles/add")
                {
                    var (status, response) = GpuProfilesRoute.AddRunningGame(request.Body);
                    Write(stream, status, response);
                    return;
                }
                if (request.Method == "GET" && request.Path == "/v1/gpu/manager")
                {
                    var (status, response) = GpuManagerRoute.GetState();
                    Write(stream, status, response);
                    return;
                }
                if (request.Method == "GET" && request.Path == "/v1/gpu/file-picker/executable")
                {
                    var (status, response) = GpuFilePickerRoute.BrowseExecutable();
                    Write(stream, status, response);
                    return;
                }
                if (request.Method == "GET" && request.Path == "/v1/gpu/running-profile-paths")
                {
                    var (status, response) = GpuManagerRoute.GetRunningProfilePaths();
                    Write(stream, status, response);
                    return;
                }
                if (request.Method == "POST" && request.Path == "/v1/gpu/restart")
                {
                    var (status, response) = GpuProfilesRoute.RestartRunningGame(request.Body);
                    Write(stream, status, response);
                    return;
                }
                if (request.Method == "POST" && request.Path == "/v1/gpu/profiles/save")
                {
                    var (status, response) = GpuManagerRoute.SaveProfile(request.Body);
                    Write(stream, status, response);
                    return;
                }
                if (request.Method == "POST" && request.Path == "/v1/gpu/profiles/remove")
                {
                    var (status, response) = GpuManagerRoute.RemoveProfile(
                        request.Body, _publishEvents);
                    Write(stream, status, response);
                    return;
                }
                if (request.Method == "POST" && request.Path == "/v1/gpu/preference/apply")
                {
                    var (status, response) = GpuManagerRoute.ApplyPreference(
                        request.Body, _publishEvents);
                    Write(stream, status, response);
                    return;
                }
                if (request.Method == "POST" && request.Path == "/v1/gpu/preference/remove")
                {
                    var (status, response) = GpuManagerRoute.RemoveWindowsEntry(
                        request.Body, _publishEvents);
                    Write(stream, status, response);
                    return;
                }
                if (request.Method == "POST" && request.Path == "/v1/gpu/backups/restore")
                {
                    var (status, response) = GpuManagerRoute.RestoreBackup(request.Body);
                    Write(stream, status, response);
                    return;
                }
                if (request.Method == "POST" && request.Path == "/v1/gpu/runtime/check")
                {
                    var (status, response) = GpuManagerRoute.CheckRuntime(
                        request.Body, _publishEvents);
                    Write(stream, status, response);
                    return;
                }
                var dispatchRequest = request.Method == "POST" && request.Path == "/v1/dispatch";
                var directObsRequest = request.Path is "/v1/obs/settings" or "/v1/obs/status" or "/v1/obs/test";
                if (!dispatchRequest && !directObsRequest)
                {
                    Write(stream, 404, new { error = "not found" });
                    return;
                }

                using var document = JsonDocument.Parse(request.Body.Length == 0
                    ? "{}" : System.Text.Encoding.UTF8.GetString(request.Body));
                var root = document.RootElement;
                var method = dispatchRequest ? ReadString(root, "method") : request.Method;
                var path = dispatchRequest ? ReadString(root, "path") : request.Path;
                var body = dispatchRequest
                    ? (root.TryGetProperty("body", out var value) ? value : default)
                    : root;
                Write(stream, 200, Dispatch(method, path, body));
            }
            catch (JsonException ex)
            {
                try { Write(client.GetStream(), 400, new { error = "invalid JSON", message = ex.Message }); } catch { }
            }
            catch (IOException)
            {
                try { Write(client.GetStream(), 400, new { error = "malformed HTTP request" }); } catch { }
            }
            catch (Exception ex)
            {
                _log("[test-api] request failed: " + ex.Message);
                try { Write(client.GetStream(), 500, new { error = "test dispatch failed" }); } catch { }
            }
        }

    }

    private static (string Method, string Path, byte[] Body, Dictionary<string, string> Headers) ReadRequest(NetworkStream stream)
    {
        var headerBytes = new List<byte>();
        while (headerBytes.Count < 16384)
        {
            var value = stream.ReadByte();
            if (value < 0) throw new IOException("Client closed before sending HTTP headers");
            headerBytes.Add((byte)value);
            var count = headerBytes.Count;
            if (count >= 4 && headerBytes[count - 4] == 13 && headerBytes[count - 3] == 10 &&
                headerBytes[count - 2] == 13 && headerBytes[count - 1] == 10)
                break;
        }
        if (headerBytes.Count >= 16384) throw new IOException("HTTP headers exceed the allowed size");

        var lines = System.Text.Encoding.ASCII.GetString(headerBytes.ToArray())
            .Split(new[] { "\r\n" }, StringSplitOptions.None);
        var requestLine = lines[0].Split(' ');
        if (requestLine.Length < 2) throw new IOException("Invalid HTTP request line");
        var path = new Uri("http://127.0.0.1" + requestLine[1]).AbsolutePath;
        var contentLength = 0;
        var headers = new Dictionary<string, string>(StringComparer.OrdinalIgnoreCase);
        for (var i = 1; i < lines.Length; i++)
        {
            var separator = lines[i].IndexOf(':');
            if (separator <= 0) continue;
            var name = lines[i].Substring(0, separator).Trim();
            var value = lines[i].Substring(separator + 1).Trim();
            if (!headers.TryAdd(name, value))
                throw new IOException("Duplicate HTTP request header");
            if (!name.Equals("Content-Length", StringComparison.OrdinalIgnoreCase)) continue;
            if (!int.TryParse(value, out contentLength) ||
                contentLength < 0 || contentLength > 262144)
                throw new IOException("Invalid or oversized Content-Length");
        }
        if (headers.ContainsKey("Transfer-Encoding"))
            throw new IOException("Chunked requests are not supported by the control API");

        var body = new byte[contentLength];
        var offset = 0;
        while (offset < body.Length)
        {
            var read = stream.Read(body, offset, body.Length - offset);
            if (read == 0) throw new IOException("Client closed before sending the request body");
            offset += read;
        }
        return (requestLine[0], path, body, headers);
    }

    private object Dispatch(string method, string path, JsonElement body)
    {
        if (path == "/v1/obs/settings")
        {
            if (method == "GET") return ContainerSimulatedDispatch.Reply(_obsRuntime.GetSettings());
            if (method == "POST")
            {
                var error = _obsRuntime.UpdateSettings(body);
                return error == null
                    ? ContainerSimulatedDispatch.Reply(_obsRuntime.GetSettings())
                    : ContainerSimulatedDispatch.ErrorReply(error);
            }
        }
        if (path == "/v1/obs/status" && method == "GET")
            return ContainerSimulatedDispatch.Reply(_obsRuntime.GetStatus());
        if (path == "/v1/obs/test" && method == "POST")
            return ContainerSimulatedDispatch.Reply(_obsRuntime.TestConnection());

        return _simulated.Dispatch(method, path, body);
    }

    private static string ReadString(JsonElement element, string property)
    {
        return element.TryGetProperty(property, out var value) && value.ValueKind == JsonValueKind.String
            ? value.GetString() : "";
    }

    private static void Write(NetworkStream stream, int statusCode, object value)
    {
        var bytes = JsonSerializer.SerializeToUtf8Bytes(value);
        var statusText = statusCode == 200 ? "OK"
            : statusCode == 204 ? "No Content"
            : statusCode == 400 ? "Bad Request"
            : statusCode == 403 ? "Forbidden"
            : statusCode == 404 ? "Not Found"
            : statusCode == 409 ? "Conflict"
            : statusCode == 413 ? "Payload Too Large"
            : statusCode == 415 ? "Unsupported Media Type"
            : statusCode == 502 ? "Bad Gateway"
            : statusCode == 503 ? "Service Unavailable"
            : statusCode == 504 ? "Gateway Timeout"
            : statusCode == 501 ? "Not Implemented"
            : "Internal Server Error";
        var headers = System.Text.Encoding.ASCII.GetBytes(
            "HTTP/1.1 " + statusCode + " " + statusText + "\r\n" +
            "Content-Type: application/json; charset=utf-8\r\n" +
            "Content-Length: " + bytes.Length + "\r\nConnection: close\r\n\r\n");
        stream.Write(headers, 0, headers.Length);
        stream.Write(bytes, 0, bytes.Length);
    }
}
