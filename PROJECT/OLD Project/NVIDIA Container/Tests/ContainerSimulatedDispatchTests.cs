using System.Text.Json;

// Route-parity regression for the ContainerTestApi simulation extraction
// (Defragment step 2): the serialized /v1/dispatch reply shape, the enabled
// gate, menu-support answering while disabled, shared mods state across both
// dispatchers, and the hotkey mapping table must all stay byte-for-byte equal
// to the pre-extraction behavior. No sockets, no live services.

var checks = 0;
void Check(bool pass, string message)
{
    if (!pass) throw new Exception(message);
    checks++;
}
static JsonElement AsJson(object reply) => JsonSerializer.SerializeToElement(reply);
static JsonElement B(JsonElement reply) => reply.GetProperty("body");

JsonElement empty = default;

var sim = new ContainerSimulatedDispatch(true);

// --- OSC/MainView reply parity ---
var mainView = AsJson(sim.Dispatch("POST", "/ShadowPlay/v.1.0/OSC/MainView", empty));
Check(mainView.GetProperty("handled").GetBoolean() &&
      mainView.GetProperty("statusCode").GetInt32() == 200, "MainView not handled");
Check(!B(mainView).GetProperty("manualRecordEnabled").GetBoolean() &&
      !B(mainView).GetProperty("instantReplayEnabled").GetBoolean(), "MainView initial state wrong");
Check(B(mainView).GetProperty("broadcastProvider").GetString() == "AlwaysAsk", "MainView broadcast provider changed");
Check(B(mainView).GetProperty("micMode").GetString() == "off" &&
      B(mainView).GetProperty("audioMode").GetString() == "both", "MainView audio parity lost");
Check(B(mainView).GetProperty("testMode").GetBoolean(), "MainView lost testMode mark");
Check(mainView.GetProperty("events").GetArrayLength() == 0, "MainView events unexpected");

// --- Record lifecycle: enable -> events -> state -> save -> stop ---
var statusOn = JsonSerializer.SerializeToElement(new { status = true });
var enable = AsJson(sim.Dispatch("POST", "/ShadowPlay/v.1.0/Record/Enable", statusOn));
Check(B(enable).GetProperty("accepted").GetBoolean(), "record enable not accepted");
var enableEvents = enable.GetProperty("events");
Check(enableEvents.GetArrayLength() == 2, "record enable event count changed");
Check(enableEvents[0].GetProperty("name").GetString() == "/ShadowPlay/v.1.0/Record/Enable", "record enable event name changed");
Check(enableEvents[1].GetProperty("name").GetString() == "/ShadowPlay/v.1.0/Record/Running", "record running event missing");
Check(enableEvents[1].GetProperty("data").GetProperty("running").GetBoolean(), "record running state lost");
var repeat = AsJson(sim.Dispatch("POST", "/ShadowPlay/v.1.0/Record/Enable", statusOn));
Check(repeat.GetProperty("events").GetArrayLength() == 0, "idempotent enable re-emitted events");
Check(AsJson(sim.Dispatch("GET", "/ShadowPlay/v.1.0/Record/Running", empty)).GetProperty("body").GetProperty("running").GetBoolean(), "running state lost");
var recordState = AsJson(sim.Dispatch("GET", "/ShadowPlay/v.1.0/Capture/State", empty));
Check(B(recordState).GetProperty("captureMode").GetInt32() == 0 &&
      B(recordState).GetProperty("recordingState").GetInt32() == 1, "capture state parity lost");
var save = AsJson(sim.Dispatch("POST", "/ShadowPlay/v.1.0/Record/Save", empty));
Check(B(save).GetProperty("saved").GetBoolean(), "record save not saved");
Check(save.GetProperty("events").GetArrayLength() == 3, "record save event count changed");
Check(save.GetProperty("events")[2].GetProperty("data").GetProperty("notification").GetString() == "recordingSaved", "recordingSaved notification lost");
Check(!AsJson(sim.Dispatch("GET", "/ShadowPlay/v.1.0/Record/Running", empty)).GetProperty("body").GetProperty("running").GetBoolean(), "record save did not stop recording");

// --- Validation errors keep the dispatch error envelope ---
var badEnable = AsJson(sim.Dispatch("POST", "/ShadowPlay/v.1.0/Record/Enable", empty));
Check(badEnable.GetProperty("statusCode").GetInt32() == 400, "missing status not 400");
Check(B(badEnable).GetProperty("codeText").GetString() == "ET_INVALID_DATA" &&
      B(badEnable).GetProperty("code").GetInt32() == 4, "error envelope shape changed");

// --- Instant Replay: enable -> captureMode 1 -> save event -> disable ---
var ir = AsJson(sim.Dispatch("POST", "/ShadowPlay/v.1.0/InstantReplay/Enable", statusOn));
Check(ir.GetProperty("events").GetArrayLength() == 2, "IR enable event count changed");
var irState = AsJson(sim.Dispatch("GET", "/ShadowPlay/v.1.0/Capture/State", empty));
Check(B(irState).GetProperty("captureMode").GetInt32() == 1, "IR captureMode parity lost");
var irSave = AsJson(sim.Dispatch("POST", "/ShadowPlay/v.1.0/InstantReplay/Save", empty));
Check(irSave.GetProperty("events")[0].GetProperty("name").GetString() == "/ShadowPlay/v.1.0/InstantReplay/Save", "IR save event changed");
var irOff = AsJson(sim.Dispatch("POST", "/ShadowPlay/v.1.0/InstantReplay/Enable", JsonSerializer.SerializeToElement(new { status = false })));
Check(irOff.GetProperty("events").GetArrayLength() == 2, "IR disable event count changed");

// --- Broadcast: enable -> captureMode 2 -> pause -> validation ---
var bc = AsJson(sim.Dispatch("POST", "/ShadowPlay/v.1.0/Broadcast/Enable", statusOn));
Check(bc.GetProperty("events").GetArrayLength() == 1, "broadcast enable event count changed");
var bcState = AsJson(sim.Dispatch("GET", "/ShadowPlay/v.1.0/Capture/State", empty));
Check(B(bcState).GetProperty("captureMode").GetInt32() == 2, "broadcast captureMode parity lost");
var pause = AsJson(sim.Dispatch("POST", "/ShadowPlay/v.1.0/Broadcast/Pause", statusOn));
Check(B(pause).GetProperty("paused").GetBoolean() &&
      pause.GetProperty("events").GetArrayLength() == 1, "broadcast pause parity lost");
var pauseRepeat = AsJson(sim.Dispatch("POST", "/ShadowPlay/v.1.0/Broadcast/Pause", statusOn));
Check(pauseRepeat.GetProperty("events").GetArrayLength() == 0, "idempotent pause re-emitted events");
var pauseBad = AsJson(sim.Dispatch("POST", "/ShadowPlay/v.1.0/Broadcast/Pause", empty));
Check(pauseBad.GetProperty("statusCode").GetInt32() == 400, "broadcast pause validation lost");

// --- Screenshot capture keeps its notification event ---
var shot = AsJson(sim.Dispatch("POST", "/ShadowPlay/v.1.0/Screenshot/Capture", empty));
Check(B(shot).GetProperty("captured").GetBoolean(), "screenshot not captured");
Check(shot.GetProperty("events")[0].GetProperty("data").GetProperty("notification").GetString() == "screenshot", "screenshot notification lost");

// --- Menu support (enabled): marks present, GetAvailable still notifies ---
var compat = AsJson(sim.Dispatch("GET", "/NvCamera/v.1.0/Compatible", empty));
Check(B(compat).GetProperty("compatible").GetBoolean() &&
      B(compat).GetProperty("testMode").GetBoolean(), "menu support Compatible parity lost");
var support = AsJson(sim.Dispatch("GET", "/ShadowPlay/v.1.0/Screenshot/Support", empty));
Check(B(support).GetProperty("support").GetBoolean() &&
      B(support).GetProperty("testMode").GetBoolean(), "Screenshot/Support menu parity lost");
var getAvailable = AsJson(sim.Dispatch("POST", "/NvCamera/v.1.0/GetAvailable", empty));
Check(B(getAvailable).GetProperty("available").GetBoolean(), "GetAvailable parity lost");
Check(getAvailable.GetProperty("events")[0].GetProperty("data").GetProperty("type").GetString() == "available", "GetAvailable notification lost");
var modsOff = AsJson(sim.Dispatch("POST", "/NvCamera/v.1.0/EnableMods", JsonSerializer.SerializeToElement(new { enabled = false })));
Check(B(modsOff).GetProperty("success").GetBoolean() &&
      !B(modsOff).GetProperty("enabled").GetBoolean(), "EnableMods parity lost");
// Menu-support EnableMods writes the same state GameFilter's config reads.
var filterCfg = AsJson(sim.Dispatch("GET", "/NvCamera/v.1.2/SomeGame/GetNvCameraConfig", empty));
Check(!B(filterCfg).GetProperty("enabled").GetBoolean(), "mods state not shared between dispatchers");

// --- GameFilter: capture control NVCAMERA_STATUS parity and fallbacks ---
var captureOff = JsonSerializer.SerializeToElement(new { capture = false });
var control = AsJson(sim.Dispatch("POST", "/NvCamera/v.1.2/SomeGame/Capture/Control", captureOff));
Check(B(control).GetProperty("success").GetBoolean() &&
      !B(control).GetProperty("capture").GetBoolean(), "capture control parity lost");
Check(control.GetProperty("events")[0].GetProperty("data").GetProperty("capture").GetInt32() == 1, "NVCAMERA_STATUS parity lost");
var filters = AsJson(sim.Dispatch("GET", "/NvCamera/v.1.2/SomeGame/GetFilters", empty));
Check(filters.GetProperty("body").GetProperty("filters").GetArrayLength() == 0, "filters parity lost");
var controlBad = AsJson(sim.Dispatch("POST", "/NvCamera/v.1.2/SomeGame/Capture/Control", empty));
Check(controlBad.GetProperty("statusCode").GetInt32() == 400, "capture control validation lost");
var fallback = AsJson(sim.Dispatch("GET", "/NvCamera/v.1.2/SomeGame/AnythingUnknown", empty));
Check(B(fallback).GetProperty("success").GetBoolean() &&
      B(fallback).GetProperty("supported").GetBoolean(), "GameFilter fallback parity lost");
var modsViaFilter = AsJson(sim.Dispatch("POST", "/NvCamera/v.1.2/Game/EnableMods", JsonSerializer.SerializeToElement(new { enable = true })));
Check(B(modsViaFilter).GetProperty("enabled").GetBoolean(), "GameFilter EnableMods parity lost");

// --- Duluka simulation: state reply and actual-rejection gate ---
var duluka = AsJson(sim.Dispatch("GET", "/Duluka/v.1.0/State", empty));
Check(B(duluka).GetProperty("recordState").GetString() == "Idle" &&
      B(duluka).GetProperty("irState").GetString() == "Idle" &&
      B(duluka).GetProperty("testMode").GetBoolean(), "Duluka state parity lost");
var actual = AsJson(sim.Dispatch("POST", "/Duluka/v.1.0/Actual", empty));
Check(actual.GetProperty("statusCode").GetInt32() == 409, "Duluka actual gate lost");

// --- Unknown routes stay unhandled ---
Check(!AsJson(sim.Dispatch("GET", "/ShadowPlay/v.1.0/Unknown", empty)).GetProperty("handled").GetBoolean(), "unknown ShadowPlay route handled");
Check(!AsJson(sim.Dispatch("POST", "/Duluka/v.1.0/State", empty)).GetProperty("handled").GetBoolean(), "unknown Duluka method handled");

// --- Disabled simulation: gate must keep ShadowPlay/NvCamera/Duluka closed,
//     but menu-support routes keep answering without a testMode mark ---
var off = new ContainerSimulatedDispatch(false);
Check(!AsJson(off.Dispatch("POST", "/ShadowPlay/v.1.0/Record/Enable", statusOn)).GetProperty("handled").GetBoolean(), "disabled simulation handled ShadowPlay route");
Check(!AsJson(off.Dispatch("GET", "/ShadowPlay/v.1.0/Capture/State", empty)).GetProperty("handled").GetBoolean(), "disabled simulation handled capture state");
Check(!AsJson(off.Dispatch("POST", "/NvCamera/v.1.2/SomeGame/Capture/Control", captureOff)).GetProperty("handled").GetBoolean(), "disabled simulation handled NvCamera route");
Check(!AsJson(off.Dispatch("GET", "/Duluka/v.1.0/State", empty)).GetProperty("handled").GetBoolean(), "disabled simulation handled Duluka route");
var offCompat = AsJson(off.Dispatch("GET", "/NvCamera/v.1.0/Compatible", empty));
Check(offCompat.GetProperty("handled").GetBoolean() &&
      B(offCompat).GetProperty("compatible").GetBoolean() &&
      !B(offCompat).TryGetProperty("testMode", out _), "disabled menu-support gate changed");
Check(AsJson(off.Dispatch("POST", "/NvCamera/v.1.0/GetAvailable", empty)).GetProperty("handled").GetBoolean(), "disabled GetAvailable gate changed");
var offMods = AsJson(off.Dispatch("POST", "/NvCamera/v.1.0/EnableMods", JsonSerializer.SerializeToElement(new { enabled = true })));
Check(B(offMods).GetProperty("enabled").GetBoolean(), "disabled EnableMods parity lost");
var offCfg = AsJson(off.Dispatch("GET", "/NvCamera/v.1.0/GetNvCameraConfig", empty));
Check(B(offCfg).GetProperty("enabled").GetBoolean() &&
      !B(offCfg).TryGetProperty("testMode", out _), "disabled config parity lost");

// --- Hotkey mapping table parity (exact original switch) ---
string[,] map = {
    {"openshare","OSC"},{"overlaytoggle","OSC"},{"screenshot","Screenshot"},{"recordtoggle","Manual"},
    {"recordsave","DVR"},{"dvrtoggle","DVRToggle"},{"instantreplaytoggle","DVRToggle"},{"broadcasttoggle","GameCast"},
    {"broadcastpausetoggle","PauseResume"},{"cameratoggle","Camera"},{"mictoggle","MicToggle"},{"fps","FPS"},
    {"nvcameraui","NvCameraUI"},{"modsui","ModsUI"},{"modstoggle","ModsToggle"},{"modspreset1","ModsPreset1"},
    {"modspreset2","ModsPreset2"},{"modspreset3","ModsPreset3"},{"modspresetcycle","ModsPresetCycle"},
    {"commentstoggle","CommentsToggle"},{"overlayaswitch","CustomOverlayA"},{"overlaybswitch","CustomOverlayB"},
    {"overlaycswitch","CustomOverlayC"},{"pmocoverlay","PMOCOverlay"},{"pmocoverlaycycle","PMOCOverlayCycle"},
    {"pmocresetaveragemetrics","PMOCResetAverageMetrics"},{"pmocloggingtoggle","PMOCLoggingToggle"}
};
for (var i = 0; i < map.GetLength(0); i++)
    Check(ContainerSimulatedDispatch.HotkeyId(map[i, 0]) == map[i, 1], "hotkey mapping changed for " + map[i, 0]);
Check(ContainerSimulatedDispatch.HotkeyId("OpenShare") == "OSC", "hotkey mapping lost case-insensitivity");
Check(ContainerSimulatedDispatch.HotkeyId("unknown-hotkey") == null, "unknown hotkey must stay unmapped");

Console.WriteLine("PASS: " + checks + " simulated dispatch route parity assertions (no sockets, no live services)");
