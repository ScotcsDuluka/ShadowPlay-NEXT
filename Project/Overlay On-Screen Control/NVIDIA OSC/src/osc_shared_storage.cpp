// osc_shared_storage.cpp — shared key/value store + appdata flag files
//
// Defragment step 4a: moved verbatim from osc_main.cpp (lines 2319-2425).
// Behavior contract unchanged: same files, same locking, same async save
// worker; the CEF UI thread is freed from file I/O (see 2026-10-19 note).
#include <windows.h>

#include <atomic>
#include <condition_variable>
#include <map>
#include <mutex>
#include <string>
#include <thread>

// Host logger (defined in osc_main.cpp).
void Log(const char* msg);

// ---- shared storage จริง: key=path join '/' value=JSON ดิบ (ไฟล์ .kv คู่กันแก้ไข) ----
std::map<std::string, std::string> g_store;
static std::atomic<bool> g_store_dirty{ false };

// ★ auto-fallback: เกม exclusive fullscreen → GPU process ของ CEF CHECK ตาย
//   boot-pending.flag ค้าง = บูตก่อนพังตอนสร้าง browser → บูตนี้ใช้ --disable-gpu
//   ล้าง sw-render.flag เมื่อ UI เปิดได้จริง (WIN_OPEN_OSC) = บูตหน้าลอง GPU ใหม่
std::wstring AppFlagPath(const wchar_t* name) {
    wchar_t exe[MAX_PATH]; GetModuleFileNameW(nullptr, exe, MAX_PATH);
    std::wstring dir(exe); dir.resize(dir.find_last_of(L'\\'));
    return dir + L"\\appdata\\\\" + name;
}
void TouchFlag(const wchar_t* name) {
    std::wstring p = AppFlagPath(name);
    CreateDirectoryW(p.substr(0, p.find_last_of(L'\\')).c_str(), nullptr);
    HANDLE f = CreateFileW(p.c_str(), GENERIC_WRITE, 0, nullptr,
        CREATE_ALWAYS, 0, nullptr);
    if (f != INVALID_HANDLE_VALUE) CloseHandle(f);
}
void ClearFlag(const wchar_t* name) { DeleteFileW(AppFlagPath(name).c_str()); }
bool HasFlag(const wchar_t* name) {
    return GetFileAttributesW(AppFlagPath(name).c_str()) != INVALID_FILE_ATTRIBUTES;
}

std::wstring StorePath() {
    // appdata คู่กับตัว exe (build tree — runtime data ไม่ไปกองใน Project)
    wchar_t exe[MAX_PATH]; GetModuleFileNameW(nullptr, exe, MAX_PATH);
    std::wstring dir(exe); dir.resize(dir.find_last_of(L'\\'));
    return dir + L"\\appdata\\sharedstorage.kv";
}
static bool g_store_loaded = false;
void StoreLoad() {
    if (g_store_loaded) return;
    g_store_loaded = true;
    HANDLE f = CreateFileW(StorePath().c_str(), GENERIC_READ, FILE_SHARE_READ,
        nullptr, OPEN_ALWAYS, 0, nullptr);
    if (f != INVALID_HANDLE_VALUE) {
        LARGE_INTEGER sz{}; GetFileSizeEx(f, &sz);
        std::string raw((size_t)sz.QuadPart, 0);
        DWORD rd = 0; ReadFile(f, raw.data(), (DWORD)raw.size(), &rd, nullptr);
        CloseHandle(f);
        size_t pos = 0;
        while (pos < raw.size()) {
            size_t eol = raw.find('\n', pos);
            if (eol == std::string::npos) eol = raw.size();
            std::string line = raw.substr(pos, eol - pos);
            pos = eol + 1;
            size_t tab = line.find('\t');
            if (tab != std::string::npos)
                g_store[line.substr(0, tab)] = line.substr(tab + 1);
        }
    }
}
static void StoreWriteFileRaw(const std::string& out) {
    std::wstring dir = StorePath(); dir.resize(dir.find_last_of(L'\\'));
    CreateDirectoryW(dir.c_str(), nullptr);   // idempotent
    HANDLE f = CreateFileW(StorePath().c_str(), GENERIC_WRITE, FILE_SHARE_READ,
        nullptr, CREATE_ALWAYS, 0, nullptr);
    if (f != INVALID_HANDLE_VALUE) {
        DWORD w = 0; WriteFile(f, out.data(), (DWORD)out.size(), &w, nullptr);
        CloseHandle(f);
    }
}
// ★ 2026-10-19 แก้ Desktop Mode หน่วง: เดิม StoreSave() เขียนไฟล์ซิงก์บนเธรด UI
//   ของ CEF ทุกครั้งที่หน้าเว็บเซฟ state (log พิสูจน์ ~1-2 ครั้ง/วินาที) — ดิสก์/
//   Defender สะดุดช่วงหนึ่ง = เธรด UI ค้าง >100ms = begin-frame หลุดจังหวะ
//   (rhythm >100:3) = ภาพกระตุกเป็นจังหวะ · snapshot บน UI (เร็ว) + เขียนจริง
//   ในเธรดหลังบ้าน
static std::mutex g_store_snap_mutex;
static std::string g_store_snap;
static std::condition_variable g_store_cv;
static std::mutex g_store_cv_mutex;
static std::thread g_store_worker;
static void StoreWorkerLoop() {
    for (;;) {
        std::unique_lock<std::mutex> lk(g_store_cv_mutex);
        g_store_cv.wait(lk, [] {
            return g_store_dirty.load(std::memory_order_acquire); });
        std::string out;
        {
            std::lock_guard<std::mutex> s(g_store_snap_mutex);
            out = g_store_snap;
        }
        g_store_dirty.store(false, std::memory_order_release);
        lk.unlock();
        StoreWriteFileRaw(out);
        lk.lock();
    }
}
void StoreSaveAsync() {
    {
        std::lock_guard<std::mutex> s(g_store_snap_mutex);
        g_store_snap.clear();
        for (auto& kv : g_store) g_store_snap += kv.first + "\t" + kv.second + "\n";
    }
    {
        std::lock_guard<std::mutex> lk(g_store_cv_mutex);
        g_store_dirty.store(true, std::memory_order_release);
    }
    if (!g_store_worker.joinable()) {
        static int once = 0;
        if (once++ == 0)
            Log("[store] async save worker started (UI thread freed from file I/O)");
        g_store_worker = std::thread(StoreWorkerLoop);
    }
    g_store_cv.notify_one();
}
