// osc_shared_storage.h — shared key/value store + appdata flag files
//
// Defragment step 4a: extracted from osc_main.cpp as a behavior-preserving move.
// Ownership of this unit:
//   - <app data>\sharedstorage.kv persistence (async write on its own worker thread)
//   - <app data>\<name> flag files (boot-fallback / opt-in test toggles)
// The app data folder is the "OSC" folder of the host's local data root
// (OscDataPaths.h), set once by InitBuildPaths before anything here is used;
// until then the folder is "appdata" under the working directory.
// Callers (osc_main.cpp query handlers) keep using the original names — the
// map is touched on the CEF UI thread exactly as before; the worker thread
// only writes the snapshot taken by StoreSaveAsync().
#ifndef OSC_SHARED_STORAGE_H
#define OSC_SHARED_STORAGE_H

#include <map>
#include <string>

// shared store: key = path join '/', value = raw JSON
extern std::map<std::string, std::string> g_store;

void SetAppDataDir(const std::wstring& dir);  // once, from InitBuildPaths
void StoreLoad();          // lazy-load from disk (idempotent)
void StoreSaveAsync();     // snapshot now, write on the worker thread
std::wstring StorePath();  // <app data>\sharedstorage.kv

// appdata flag files (boot-fallback / opt-in test toggles)
std::wstring AppFlagPath(const wchar_t* name);
void TouchFlag(const wchar_t* name);
void ClearFlag(const wchar_t* name);
bool HasFlag(const wchar_t* name);

#endif // OSC_SHARED_STORAGE_H
