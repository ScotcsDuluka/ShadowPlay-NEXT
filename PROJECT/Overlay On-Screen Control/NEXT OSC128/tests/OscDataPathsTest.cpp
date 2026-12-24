// OscDataPathsTest.cpp - offline check of the OSC host's data locations in the
// real src/OscDataPaths.h (no CEF): the app root fixed three folders above the
// executable, the data folder rule every module shares, and the
// SHADOWPLAY_NEXT_DATA sandbox. Runs from %TEMP%; it reads no live data and
// writes no file (SHGetFolderPathW is asked for folders that already exist).
#include "OscDataPaths.h"

#include <cassert>
#include <cstdio>
#include <string>

int main() {
    using osc::DataFolderForTree;
    // Product layouts use the plain folder: a promoted DEV snapshot needs no rebuild.
    for (const wchar_t* root : {L"C:\\Program Files\\Duluka Studios\\ShadowPlay NEXT",
                                L"C:\\X\\shadowplay next",
                                L"C:\\Build\\Build-Product\\4.10.1002.1 [CBT1]",
                                L"C:\\X\\0.0.0.1 [OBT1]\\"}) {
        assert(DataFolderForTree(root) == L"ShadowPlay NEXT");
    }
    // A development tree never touches Product data, whatever it is called.
    for (const wchar_t* root : {L"A:\\ShadowPlay-NEXT\\Production\\Build\\Build-DEV",
                                L"C:\\X\\ShadowPlay NEXT dev", L"C:\\X\\4.10.1002.1",
                                L"C:\\X\\4.10.1002.1 CBT1", L"C:\\X\\4.10.1002.1 []",
                                L"C:\\X\\4.10.1 [CBT1]", L"C:\\X\\Build-Test",
                                L"C:\\X\\Manager-OSC-20261221-003000", L"C:\\"}) {
        assert(DataFolderForTree(root) == L"ShadowPlay NEXT DEV");
    }
    assert(DataFolderForTree(L"C:\\Build\\Build-TEST") == L"ShadowPlay NEXT TEST");

    // The app root is fixed: two folders above the OSC folder, never guessed
    // from a configuration file.
    const std::filesystem::path dev_exe_dir =
        L"A:\\ShadowPlay-NEXT\\Production\\Build\\Build-DEV\\Overlay On-Screen Control\\NEXT OSC128";
    const std::filesystem::path product_exe_dir =
        L"D:\\Build\\Build-Product\\4.10.1002.1 [CBT1]\\Overlay On-Screen Control\\NEXT OSC128";
    const auto absolute = [](const std::wstring& p) {
        return p.size() > 3 && p[1] == L':' && p[2] == L'\\';
    };
    const auto endsWith = [](const std::wstring& p, const std::wstring& tail) {
        return p.size() > tail.size() &&
               p.compare(p.size() - tail.size(), tail.size(), tail) == 0;
    };

    // Without a sandbox every root is an absolute Windows folder, named after
    // the tree the program runs from.
    SetEnvironmentVariableW(L"SHADOWPLAY_NEXT_DATA", nullptr);
    const osc::DataPaths dev = osc::ResolveDataPaths(dev_exe_dir);
    const osc::DataPaths product = osc::ResolveDataPaths(product_exe_dir);
    assert(dev.app_root == L"A:\\ShadowPlay-NEXT\\Production\\Build\\Build-DEV");
    assert(product.app_root == L"D:\\Build\\Build-Product\\4.10.1002.1 [CBT1]");
    for (const std::wstring* p : {&dev.shared, &dev.roaming, &dev.local}) {
        assert(absolute(*p) && endsWith(*p, L"\\ShadowPlay NEXT DEV"));
    }
    for (const std::wstring* p : {&product.shared, &product.roaming, &product.local}) {
        assert(absolute(*p) && endsWith(*p, L"\\ShadowPlay NEXT"));
    }
    assert(dev.shared != dev.roaming && dev.roaming != dev.local && dev.shared != dev.local);

    // The sandbox replaces the three system roots; nothing is read from them.
    wchar_t temp[MAX_PATH] = {};
    GetTempPathW(MAX_PATH, temp);
    const std::wstring sandbox = osc::JoinPath(
        temp, L"ShadowPlayOscDataPaths-" + std::to_wstring(GetCurrentProcessId()));
    SetEnvironmentVariableW(L"SHADOWPLAY_NEXT_DATA", sandbox.c_str());
    const osc::DataPaths boxed = osc::ResolveDataPaths(dev_exe_dir);
    assert(boxed.shared == osc::JoinPath(osc::JoinPath(sandbox, L"ProgramData"), L"ShadowPlay NEXT DEV"));
    assert(boxed.roaming == osc::JoinPath(osc::JoinPath(sandbox, L"Roaming"), L"ShadowPlay NEXT DEV"));
    assert(boxed.local == osc::JoinPath(osc::JoinPath(sandbox, L"Local"), L"ShadowPlay NEXT DEV"));

    // A relative sandbox is ignored, as the container refuses to start on one.
    SetEnvironmentVariableW(L"SHADOWPLAY_NEXT_DATA", L"relative\\path");
    const osc::DataPaths ignored = osc::ResolveDataPaths(dev_exe_dir);
    assert(absolute(ignored.local) &&
           ignored.local.compare(0, sandbox.size(), sandbox) != 0);
    SetEnvironmentVariableW(L"SHADOWPLAY_NEXT_DATA", nullptr);
    std::puts("OscDataPathsTest: all assertions passed");
    return 0;
}
