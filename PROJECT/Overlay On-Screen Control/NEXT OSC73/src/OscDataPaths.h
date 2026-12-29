#pragma once
// OscDataPaths.h - where the OSC host keeps runtime data: outside the app tree,
// in the same three roots and under the same folder rule as the container
// (NEXT Container core/paths.rs), the Launcher (launcher_util.cpp) and the
// NodeAPI shims (shims/data-paths.js). Header-only and free of CEF so the native
// test compiles it alone (tests/OscDataPathsTest.cpp).
#ifndef NOMINMAX
#define NOMINMAX
#endif
#include <windows.h>
#include <shlobj.h>

#include <algorithm>
#include <filesystem>
#include <string>

namespace osc {

struct DataPaths {
    std::wstring app_root;  // the tree NEXT OSC.exe runs from: three folders above it
    std::wstring shared;    // %ProgramData%\<data folder>: the container service reads this too
    std::wstring roaming;   // %APPDATA%\<data folder>: user settings (OSC.json)
    std::wstring local;     // %LOCALAPPDATA%\<data folder>: logs, cache, host state
};

inline std::wstring JoinPath(const std::wstring& a, const std::wstring& b) {
    if (a.empty()) return b;
    if (b.empty()) return a;
    if (a.back() == L'\\') return a + b;
    return a + L"\\" + b;
}

// Product layouts (the installed "ShadowPlay NEXT" and the Build-Product folder
// "4.10.1002.1 [CBT1]") use the plain folder, so a promoted DEV snapshot needs no
// rebuild. A tree named ...-TEST gets " TEST"; every other tree is a development
// tree and never touches Product data.
inline bool IsProductTree(const std::wstring& name) {
    if (_wcsicmp(name.c_str(), L"ShadowPlay NEXT") == 0) return true;
    const size_t space = name.find(L' ');
    if (space == std::wstring::npos) return false;
    const std::wstring version = name.substr(0, space);
    const std::wstring tag = name.substr(space + 1);
    size_t numbers = 0;
    size_t start = 0;
    for (;;) {
        const size_t dot = version.find(L'.', start);
        const std::wstring part =
            version.substr(start, dot == std::wstring::npos ? dot : dot - start);
        const bool digits = !part.empty() && std::all_of(part.begin(), part.end(),
            [](wchar_t c) { return c >= L'0' && c <= L'9'; });
        if (!digits) return false;
        ++numbers;
        if (dot == std::wstring::npos) break;
        start = dot + 1;
    }
    return numbers == 4 && tag.size() > 2 && tag.front() == L'[' && tag.back() == L']';
}

inline std::wstring DataFolderForTree(const std::filesystem::path& root) {
    const std::wstring text = root.wstring();
    size_t end = text.size();
    while (end > 0 && text[end - 1] == L'\\') --end;
    const std::wstring trimmed = text.substr(0, end);
    const size_t slash = trimmed.find_last_of(L"\\");
    const std::wstring name = slash == std::wstring::npos ? trimmed : trimmed.substr(slash + 1);
    if (IsProductTree(name)) return L"ShadowPlay NEXT";
    const bool test = name.size() >= 5 &&
        wcsncmp(name.c_str() + name.size() - 5, L"-TEST", 5) == 0;
    return test ? L"ShadowPlay NEXT TEST" : L"ShadowPlay NEXT DEV";
}

// SHADOWPLAY_NEXT_DATA=<dir> (tests and sandboxes) replaces the system root
// with <dir>\sandbox_name; a relative value is ignored, as the container refuses
// to start on one. Empty when Windows does not answer for the root.
inline std::wstring DataRoot(int csidl, const wchar_t* sandbox_name, const std::wstring& folder) {
    wchar_t value[1024] = {};
    const DWORD length = GetEnvironmentVariableW(L"SHADOWPLAY_NEXT_DATA", value, 1024);
    const bool absolute = (value[0] != L'\0' && value[1] == L':') ||
                          (value[0] == L'\\' && value[1] == L'\\');
    std::wstring base;
    if (length != 0 && length < 1024 && absolute) {
        base = JoinPath(value, sandbox_name);
    } else {
        wchar_t path[MAX_PATH] = {};
        if (FAILED(SHGetFolderPathW(nullptr, csidl | CSIDL_FLAG_CREATE, nullptr, 0, path)))
            return std::wstring();
        base = path;
    }
    return JoinPath(base, folder);
}

// executable_dir is the folder of NEXT OSC.exe; the app root is two folders up.
inline DataPaths ResolveDataPaths(const std::filesystem::path& executable_dir) {
    const auto root = executable_dir.parent_path().parent_path();
    const std::wstring folder = DataFolderForTree(root);
    DataPaths paths;
    paths.app_root = root.wstring();
    paths.shared = DataRoot(CSIDL_COMMON_APPDATA, L"ProgramData", folder);
    paths.roaming = DataRoot(CSIDL_APPDATA, L"Roaming", folder);
    paths.local = DataRoot(CSIDL_LOCAL_APPDATA, L"Local", folder);
    return paths;
}

} // namespace osc
