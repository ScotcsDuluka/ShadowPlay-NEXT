using System;
using System.Text.Json;

/// <summary>
/// Simulated ShadowPlay/NvCamera/Duluka dispatch extracted from ContainerTestApi
/// (Defragment step 2). Owns the simulated recording/filter state machine with its
/// original gates and testMode marks: menu-support routes answer even when test
/// mode is disabled, every other simulated route returns handled=false until
/// enabled. ContainerTestApi keeps transport, security validation, OBS runtime
/// routes, and production capture/gateway forwarding. Every response here is a
/// simulation, never proof of real capture.
/// </summary>
// Global-namespace convention matches NvContainer.cs / ContainerTestApi.cs.
internal sealed class ContainerSimulatedDispatch
{
    private readonly bool _enabled;
    private readonly object _stateLock = new object();
    private bool _recordEnabled;
    private bool _irEnabled;
    private bool _broadcastEnabled;
    private bool _broadcastPaused;
    private bool _modsEnabled = true;

    internal ContainerSimulatedDispatch(bool enabled)
    {
        _enabled = enabled;
    }

    internal static string HotkeyId(string name)
    {
        switch (name.ToLowerInvariant())
        {
            case "openshare":
            case "overlaytoggle": return "OSC";
            case "screenshot": return "Screenshot";
            case "recordtoggle": return "Manual";
            case "recordsave": return "DVR";
            case "dvrtoggle":
            case "instantreplaytoggle": return "DVRToggle";
            case "broadcasttoggle": return "GameCast";
            case "broadcastpausetoggle": return "PauseResume";
            case "cameratoggle": return "Camera";
            case "mictoggle": return "MicToggle";
            case "fps": return "FPS";
            case "nvcameraui": return "NvCameraUI";
            case "modsui": return "ModsUI";
            case "modstoggle": return "ModsToggle";
            case "modspreset1": return "ModsPreset1";
            case "modspreset2": return "ModsPreset2";
            case "modspreset3": return "ModsPreset3";
            case "modspresetcycle": return "ModsPresetCycle";
            case "commentstoggle": return "CommentsToggle";
            case "overlayaswitch": return "CustomOverlayA";
            case "overlaybswitch": return "CustomOverlayB";
            case "overlaycswitch": return "CustomOverlayC";
            case "pmocoverlay": return "PMOCOverlay";
            case "pmocoverlaycycle": return "PMOCOverlayCycle";
            case "pmocresetaveragemetrics": return "PMOCResetAverageMetrics";
            case "pmocloggingtoggle": return "PMOCLoggingToggle";
            default: return null;
        }
    }

    internal object Dispatch(string method, string path, JsonElement body)
    {
        if (IsMenuSupportRoute(method, path))
        {
            lock (_stateLock) return DispatchMenuSupport(method, path, body);
        }

        if (!_enabled)
            return new { handled = false };

        if (path.StartsWith("/ShadowPlay/v.1.0/", StringComparison.Ordinal))
            return DispatchShadowPlay(method, path, body);

        if (path.StartsWith("/NvCamera/v.1.", StringComparison.Ordinal))
        {
            lock (_stateLock) return DispatchGameFilter(method, path, body);
        }

        if (path == "/Duluka/v.1.0/State" && method == "GET")
        {
            lock (_stateLock)
            {
                return Reply(new
                {
                    recordState = _recordEnabled ? "Recording" : "Idle",
                    irState = _irEnabled ? "Armed" : "Idle",
                    savePath = "",
                    testMode = true
                });
            }
        }

        if (path == "/Duluka/v.1.0/Actual" && method == "POST")
            return ErrorReply("Capture engine actuals are disabled in test mode", 409);

        return new { handled = false };
    }

    private static bool IsMenuSupportRoute(string method, string path)
    {
        return (method == "GET" &&
                (path == "/NvCamera/v.1.0/Compatible" ||
                 path == "/NvCamera/v.1.0/GetNvCameraConfig" ||
                 path == "/ShadowPlay/v.1.0/Screenshot/Support")) ||
            (method == "POST" &&
                (path == "/NvCamera/v.1.0/GetAvailable" ||
                 path == "/NvCamera/v.1.0/GetFreestyleSupport" ||
                 path == "/NvCamera/v.1.0/EnableMods"));
    }

    private object DispatchMenuSupport(string method, string path, JsonElement body)
    {
        var testMode = _enabled;
        if (method == "GET" && path == "/NvCamera/v.1.0/Compatible")
            return Reply(testMode ? new { compatible = true, testMode = true } : new { compatible = true });
        if (method == "GET" && path == "/ShadowPlay/v.1.0/Screenshot/Support")
            return Reply(testMode ? new { support = true, testMode = true } : new { support = true });
        if (method == "POST" && path == "/NvCamera/v.1.0/GetAvailable")
        {
            // NvCameraService waits for this notification; the REST reply alone times out.
            var features = new[] { "sdk", "mods", "allowOffline" };
            var events = new[]
            {
                Event("/NvCamera/v.1.0/Notifications", new { type = "available", features })
            };
            return Reply(testMode
                ? new { available = true, supported = true, testMode = true }
                : new { available = true, supported = true }, events);
        }
        if (method == "POST" && path == "/NvCamera/v.1.0/GetFreestyleSupport")
            return Reply(testMode ? new { supported = true, testMode = true } : new { supported = true });
        if (method == "GET" && path == "/NvCamera/v.1.0/GetNvCameraConfig")
            return Reply(testMode
                ? new { enabled = _modsEnabled, testMode = true }
                : new { enabled = _modsEnabled });
        if (method == "POST" && path == "/NvCamera/v.1.0/EnableMods")
        {
            if (!TryBoolean(body, "enabled", out var enabled) && !TryBoolean(body, "enable", out enabled))
                return ErrorReply("EnableMods requires an enabled boolean");
            _modsEnabled = enabled;
            return Reply(testMode
                ? new { success = true, enabled = _modsEnabled, testMode = true }
                : new { success = true, enabled = _modsEnabled });
        }

        return new { handled = false };
    }

    private object DispatchShadowPlay(string method, string path, JsonElement body)
    {
        lock (_stateLock)
        {
            if (path == "/ShadowPlay/v.1.0/OSC/MainView" && method == "POST")
                return Reply(new
                {
                    instantReplayEnabled = _irEnabled,
                    instantReplayRunning = _irEnabled,
                    manualRecordEnabled = _recordEnabled,
                    broadcastProvider = "AlwaysAsk",
                    webcamPresent = false,
                    webcamShown = false,
                    micPresentCount = 0,
                    micMode = "off",
                    audioMode = "both",
                    coplayEnabled = false,
                    testMode = true
                });

            if (path == "/ShadowPlay/v.1.0/Capture/State" && method == "GET")
            {
                if (_recordEnabled) return Reply(new { captureMode = 0, recordingState = 1, testMode = true });
                if (_irEnabled) return Reply(new { captureMode = 1, recordingState = 1, testMode = true });
                if (_broadcastEnabled) return Reply(new { captureMode = 2, recordingState = 1, testMode = true });
                return Reply(new { captureMode = 0, recordingState = 0, testMode = true });
            }

            if (path == "/ShadowPlay/v.1.0/Record/Enable")
            {
                if (method == "GET") return Reply(new { status = _recordEnabled, testMode = true });
                if (method == "POST" && TryBoolean(body, "status", out var enabled))
                {
                    var changed = _recordEnabled != enabled;
                    _recordEnabled = enabled;
                    return Reply(
                        new { status = enabled, accepted = true, testMode = true },
                        changed ? new object[]
                        {
                            Event("/ShadowPlay/v.1.0/Record/Enable", new { status = enabled, testMode = true }),
                            Event("/ShadowPlay/v.1.0/Record/Running", new { running = enabled, testMode = true })
                        } : Array.Empty<object>());
                }
                if (method == "POST") return ErrorReply("Record enable requires a boolean status field");
            }

            if (path == "/ShadowPlay/v.1.0/Record/Running" && method == "GET")
                return Reply(new { running = _recordEnabled, testMode = true });
            if (path == "/ShadowPlay/v.1.0/Record/Save" && method == "POST")
            {
                var changed = _recordEnabled;
                _recordEnabled = false;
                return Reply(new { status = true, saved = true, testMode = true },
                    changed ? new object[]
                    {
                        Event("/ShadowPlay/v.1.0/Record/Enable", new { status = false, testMode = true }),
                        Event("/ShadowPlay/v.1.0/Record/Running", new { running = false, testMode = true }),
                        Event("/ShadowPlay/v.1.0/Notification", new { notification = "recordingSaved", result = 0, testMode = true })
                    } : Array.Empty<object>());
            }

            if (path == "/ShadowPlay/v.1.0/InstantReplay/Enable")
            {
                if (method == "GET") return Reply(new { status = _irEnabled, testMode = true });
                if (method == "POST" && TryBoolean(body, "status", out var enabled))
                {
                    var changed = _irEnabled != enabled;
                    _irEnabled = enabled;
                    return Reply(new { status = enabled, accepted = true, testMode = true },
                        changed ? new object[]
                        {
                            Event("/ShadowPlay/v.1.0/InstantReplay/Enable", new { status = enabled, testMode = true }),
                            Event("/ShadowPlay/v.1.0/InstantReplay/Started", new { started = enabled, testMode = true })
                        } : Array.Empty<object>());
                }
                if (method == "POST") return ErrorReply("Instant Replay enable requires a boolean status field");
            }

            if (path == "/ShadowPlay/v.1.0/InstantReplay/Running" && method == "GET")
                return Reply(new { running = _irEnabled, testMode = true });
            if (path == "/ShadowPlay/v.1.0/InstantReplay/Save" && method == "POST")
                return Reply(new { status = true, saved = true, testMode = true },
                    new[] { Event("/ShadowPlay/v.1.0/InstantReplay/Save", new { status = true, testMode = true }) });

            if (path == "/ShadowPlay/v.1.0/Broadcast/Enable")
            {
                if (method == "GET") return Reply(new { status = _broadcastEnabled, testMode = true });
                if (method == "POST" && TryBoolean(body, "status", out var enabled))
                {
                    var changed = _broadcastEnabled != enabled;
                    _broadcastEnabled = enabled;
                    return Reply(new { status = enabled, accepted = true, testMode = true },
                        changed ? new object[]
                        {
                            Event("/ShadowPlay/v.1.0/Broadcast/Enable", new { status = enabled, testMode = true })
                        } : Array.Empty<object>());
                }
                if (method == "POST") return ErrorReply("Broadcast enable requires a boolean status field");
            }

            if (path == "/ShadowPlay/v.1.0/Broadcast/Running" && method == "GET")
                return Reply(new { running = _broadcastEnabled, testMode = true });
            if (path == "/ShadowPlay/v.1.0/Broadcast/Pause" && method == "POST" &&
                TryBoolean(body, "status", out var paused))
            {
                var changed = _broadcastPaused != paused;
                _broadcastPaused = paused;
                return Reply(new { status = true, paused = _broadcastPaused, testMode = true },
                    changed ? new[] { Event("/ShadowPlay/v.1.0/Broadcast/Pause", new { status = paused, testMode = true }) }
                        : Array.Empty<object>());
            }
            if (path == "/ShadowPlay/v.1.0/Broadcast/Pause" && method == "POST")
                return ErrorReply("Broadcast pause requires a boolean status field");

            if (path == "/ShadowPlay/v.1.0/Screenshot/Support" && method == "GET")
                return Reply(new { support = true, testMode = true });
            if (path == "/ShadowPlay/v.1.0/Screenshot/Capture" && method == "POST")
                return Reply(new { success = true, captured = true, testMode = true },
                    new[] { Event("/ShadowPlay/v.1.0/Notification", new { notification = "screenshot", result = 0, testMode = true }) });

            return new { handled = false };
        }
    }

    private object DispatchGameFilter(string method, string path, JsonElement body)
    {
        if (method == "GET" && path.EndsWith("/Compatible", StringComparison.Ordinal))
            return Reply(new { compatible = true, testMode = true });
        if (path.EndsWith("/GetAvailable", StringComparison.Ordinal))
            return Reply(new { available = true, supported = true, testMode = true });
        if (method == "POST" && path.EndsWith("/Capture/Control", StringComparison.Ordinal))
        {
            if (!TryBoolean(body, "capture", out var capture))
                return ErrorReply("Capture control requires a capture boolean");

            return Reply(
                new { success = true, capture, testMode = true },
                new[]
                {
                    // The notification's capture field carries NVCAMERA_STATUS, not the requested boolean.
                    Event("/NvCamera/v.1.0/Notifications", new { type = "captureControlChange", capture = 1 })
                });
        }
        if (path.EndsWith("/GetFreestyleSupport", StringComparison.Ordinal))
            return Reply(new { supported = true, testMode = true });
        if (path.EndsWith("/GetFilters", StringComparison.Ordinal))
            return Reply(new { filters = Array.Empty<object>(), supported = true, testMode = true });
        if (path.EndsWith("/GetIntegration", StringComparison.Ordinal))
            return Reply(new { integrated = true, testMode = true });
        if (path.EndsWith("/GetNvCameraConfig", StringComparison.Ordinal))
            return Reply(new { enabled = _modsEnabled, testMode = true });
        if (path.EndsWith("/SetFilterAndAttributesSupported", StringComparison.Ordinal) ||
            path.EndsWith("/SetMultipleFilterAPISupport", StringComparison.Ordinal) ||
            path.EndsWith("/ReshadeSupported", StringComparison.Ordinal))
            return Reply(new { supported = true, testMode = true });
        if (path.EndsWith("/EnableMods", StringComparison.Ordinal) && method == "POST")
        {
            if (TryBoolean(body, "enabled", out var enabled) || TryBoolean(body, "enable", out enabled))
                _modsEnabled = enabled;
            return Reply(new { success = true, enabled = _modsEnabled, testMode = true });
        }

        return Reply(new { success = true, supported = true, testMode = true });
    }

    // Shared /v1/dispatch reply envelope; the OBS production routes in
    // ContainerTestApi reply through the same shape.
    internal static object Reply(object body, object[] events = null)
    {
        return new { handled = true, statusCode = 200, body, events = events ?? Array.Empty<object>() };
    }

    internal static object ErrorReply(string message, int statusCode = 400)
    {
        return new
        {
            handled = true,
            statusCode,
            body = new { type = "Error", code = 4, codeText = "ET_INVALID_DATA", message },
            events = Array.Empty<object>()
        };
    }

    internal static object Event(string name, object data) => new { name, data };

    private static bool TryBoolean(JsonElement element, string property, out bool value)
    {
        value = false;
        if (element.ValueKind != JsonValueKind.Object ||
            !element.TryGetProperty(property, out var field) ||
            (field.ValueKind != JsonValueKind.True && field.ValueKind != JsonValueKind.False))
            return false;
        value = field.GetBoolean();
        return true;
    }
}
