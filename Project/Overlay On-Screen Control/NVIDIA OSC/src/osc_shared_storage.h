// osc_shared_storage.h — shared key/value store + appdata flag files
//
// Defragment step 4a: extracted from osc_main.cpp as a behavior-preserving move.
// Ownership of this unit:
//   - appdata\sharedstorage.kv persistence (async write on its own worker thread)
//   - appdata\<name> flag files (boot-fallback / opt-in test toggles)
// Callers (osc_main.cpp query handlers) keep using the original names — the
// map is touched on the CEF UI thread exactly as before; the worker thread
// only writes the snapshot taken by StoreSaveAsync().
#ifndef OSC_SHARED_STORAGE_H
#define OSC_SHARED_STORAGE_H

#include <map>
#include <string>

// shared store: key = path join '/', value = raw JSON
extern std::map<std::string, std::string> g_store;

void StoreLoad();          // lazy-load from disk (idempotent)
void StoreSaveAsync();     // snapshot now, write on the worker thread
std::wstring StorePath();  // appdata\sharedstorage.kv next to the exe

// appdata flag files (boot-fallback / opt-in test toggles)
std::wstring AppFlagPath(const wchar_t* name);
void TouchFlag(const wchar_t* name);
void ClearFlag(const wchar_t* name);
bool HasFlag(const wchar_t* name);

#endif // OSC_SHARED_STORAGE_H
