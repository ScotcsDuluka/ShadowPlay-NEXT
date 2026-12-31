// launcher_util.h - shared primitives of the Launcher CEF lane: UTF-8
// helpers, layout paths (AppLayout.vb root contract), a small line logger,
// Win32 process plumbing and the config.json read/patch API (the C++
// counterpart of Common\AppConfigShared.vb WriteBool — read-modify-write
// on the CURRENT file content so keys owned by other processes survive).
#ifndef LAUNCHER_UTIL_H_
#define LAUNCHER_UTIL_H_

#include <string>

#include "launcher_json.h"

namespace launcherutil {

// ── strings / paths ─────────────────────────────────────────────────────
std::string WideToUtf8(const std::wstring& in);
std::wstring Utf8ToWide(const std::string& in);
std::string LowerAscii(std::string s);
std::wstring GetExeDir();      // directory of the running .exe (process-wide)
std::wstring GetDllDir();      // directory of Launcher.dll (host body owner)
// Product layout root: the folder holding NEXT Launcher\, NEXT Container\,
// Overlay On-Screen Control\, Runtime\,... The bootstrap exe sits at the root;
// the body DLL sits in NEXT Launcher\, while CEF runtime files live beside
// NEXT OSC.exe. Both resolve to the same root.
std::wstring GetRootDir();
std::wstring JoinPath(const std::wstring& a, const std::wstring& b);
std::string WidePathUtf8(const std::wstring& p);
bool FileExists(const std::wstring& path);
void EnsureParentDir(const std::wstring& path);

// ── runtime data (outside the app tree) ─────────────────────────────────
// The same three roots and the same folder rule as the container, the OSC
// host and the NodeAPI shims. The folder is "ShadowPlay NEXT DEV" for a
// development tree such as Build-DEV, "ShadowPlay NEXT TEST" for ...-TEST and
// plain "ShadowPlay NEXT" for the Product layouts, so the Launcher of a DEV
// tree never touches Product data. SHADOWPLAY_NEXT_DATA=<dir> replaces the
// system roots with <dir>\ProgramData, <dir>\Roaming and <dir>\Local (tests
// and sandboxes). An empty result means Windows did not answer for the root.
std::wstring GetDataFolder();
std::wstring DataFolderForTree(const std::wstring& root);  // the rule, for a given app root (tests)
std::wstring GetSharedDataDir();   // %ProgramData%\<folder>: Launcher.config.json (the service reads it), the control token
std::wstring GetRoamingDataDir();  // %APPDATA%\<folder>: user settings
std::wstring GetLocalDataDir();    // %LOCALAPPDATA%\<folder>: logs, caches
std::wstring ConfigPath();         // <shared>\Launcher.config.json
// Pre-flight for the shared CEF runtime payload staged beside NVIDIA
// OSC.exe (resources_dir_path / locales_dir_path of both CEF hosts).
// Appends comma-separated relative paths that are absent to
// |missing_required| (icudtl.dat, locales\en-US.pak — without them
// CefInitialize fails or renders nothing) and |missing_optional|
// (resource paks — degraded UI resources only). Returns true only when
// every required file exists. Null list pointers are allowed.
bool CefRuntimePayloadCheck(const std::wstring& runtime_dir,
                            std::string* missing_required,
                            std::string* missing_optional);

// ── logging ─────────────────────────────────────────────────────────────
// Appends one timestamped line to Logs\Launcher.log under the local data
// folder; empty (nothing written) while Logging.Enabled is false.
// Safe on any thread; never throws; a logging failure is silently dropped.
void LogInit();
void LogLine(const std::string& line);
std::wstring LogPath();  // the file LogLine appends to; empty when logging is off

// ── processes ───────────────────────────────────────────────────────────
bool ProcessRunning(const wchar_t* name);  // name WITHOUT .exe
// True when a process named |name| runs FROM |exe_path| (path dedupe —
// Main.vb StartCefOverlay contract: the WinForm overlay is also named
// "NVIDIA Share"; only the exact NvLauncher\Cef exe counts).
bool ProcessRunningFromPath(const wchar_t* name, const std::wstring& exe_path);
bool StartProcess(const std::wstring& exe_path, const std::wstring& args);
// TerminateProcess on every process named |name| (except our own PID).
void KillProcessByName(const wchar_t* name);
// TerminateProcess only on instances of |name| running FROM |exe_path|
// (exact image-path match, StartCefOverlay dedupe contract).
void KillProcessFromPath(const wchar_t* name, const std::wstring& exe_path);
// EXIT ALL only: exact path+name verification, bounded graceful window close,
// then targeted force fallback. Never matches another vendor's installation.
void StopOwnedProcessFromPath(const wchar_t* name,
                              const std::wstring& exe_path);
bool IsTcpPortOpen(unsigned port);
bool WaitForTcpPort(unsigned port, unsigned timeout_ms);
// One-shot loopback send to the NVIDIA API hub (:5001). Frame parity with
// TcpClientHelper.Send: "[Send] <app>|<cmd>\r\n". Best effort.
bool SendHubLine(const std::string& line);
// One-shot loopback HTTP POST (CEF lane OPEN OVERLAY: Hotkey/Toggle makes
// the node broadcast WindowState and the genuine page opens). Minimal
// HTTP/1.1 over raw TCP, SendHubLine plumbing class. Best effort.
bool HttpPostLocal(unsigned port, const std::wstring& path);
// HTTP 200 for a product-owned local service's static landing page, NOT
// hardware/recording readiness. Bounded connect/send/response deadlines.
bool HttpGetLocal(unsigned port, const std::wstring& path);

// ── config.json (AppConfigShared.vb contract) ───────────────────────────
bool ReadConfigBool(const wchar_t* section, const wchar_t* key,
                    bool fallback);
bool WriteConfigBool(const wchar_t* section, const wchar_t* key, bool value);
std::string ReadConfigString(const wchar_t* section, const wchar_t* key);
bool WriteConfigString(const wchar_t* section, const wchar_t* key, const std::string& value);

}  // namespace launcherutil

#endif  // LAUNCHER_UTIL_H_
