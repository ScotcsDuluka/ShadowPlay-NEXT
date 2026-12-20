// data_paths_test.cpp - offline check of the runtime data locations in the real
// launcher_util.cpp (no CEF headers): the data folder rule that the container,
// the OSC host and the NodeAPI shims share, and the SHADOWPLAY_NEXT_DATA
// sandbox. Compiles like preflight_test.cpp (see run-data-paths-tests.ps1) and
// runs inside %TEMP%; it reads no live configuration and writes no file.
#include <windows.h>

#include <cassert>
#include <cstdio>
#include <string>

#include "launcher_util.h"

int main() {
  using launcherutil::DataFolderForTree;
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
                              L"C:\\X\\Manager-Launcher-20261221-003000", L"C:\\"}) {
    assert(DataFolderForTree(root) == L"ShadowPlay NEXT DEV");
  }
  assert(DataFolderForTree(L"C:\\Build\\Build-TEST") == L"ShadowPlay NEXT TEST");

  // This test runs from a folder of its own under %TEMP%, a development tree.
  const std::wstring folder = DataFolderForTree(launcherutil::GetRootDir());
  assert(folder == L"ShadowPlay NEXT DEV");

  // The sandbox replaces the three system roots; nothing is read from them.
  wchar_t temp[MAX_PATH] = {};
  GetTempPathW(MAX_PATH, temp);
  const std::wstring sandbox = launcherutil::JoinPath(
      temp, L"ShadowPlayLauncherDataPaths-" + std::to_wstring(GetCurrentProcessId()));
  SetEnvironmentVariableW(L"SHADOWPLAY_NEXT_DATA", sandbox.c_str());
  const auto under = [&sandbox, &folder](const wchar_t* name) {
    return launcherutil::JoinPath(launcherutil::JoinPath(sandbox, name), folder);
  };
  assert(launcherutil::GetSharedDataDir() == under(L"ProgramData"));
  assert(launcherutil::GetRoamingDataDir() == under(L"Roaming"));
  assert(launcherutil::GetLocalDataDir() == under(L"Local"));
  assert(launcherutil::ConfigPath() ==
         launcherutil::JoinPath(under(L"ProgramData"), L"Launcher.config.json"));
  // A relative sandbox is ignored, like the container refuses to start on one.
  SetEnvironmentVariableW(L"SHADOWPLAY_NEXT_DATA", L"relative\\path");
  assert(launcherutil::GetLocalDataDir() != under(L"Local"));
  // Without a sandbox every root is an absolute Windows folder of this tree.
  const auto absolute = [](const std::wstring& p) {
    return p.size() > 3 && p[1] == L':' && p[2] == L'\\';
  };
  for (const std::wstring& p : {launcherutil::GetSharedDataDir(),
                                launcherutil::GetRoamingDataDir(),
                                launcherutil::GetLocalDataDir()}) {
    assert(absolute(p));
    assert(p.size() > folder.size() &&
           p.compare(p.size() - folder.size(), folder.size(), folder) == 0);
  }
  SetEnvironmentVariableW(L"SHADOWPLAY_NEXT_DATA", nullptr);
  assert(launcherutil::GetLocalDataDir().compare(0, sandbox.size(), sandbox) != 0);
  // The three roots differ from each other.
  assert(launcherutil::GetSharedDataDir() != launcherutil::GetLocalDataDir());
  assert(launcherutil::GetRoamingDataDir() != launcherutil::GetLocalDataDir());
  std::puts("data_paths_test: all assertions passed");
  return 0;
}
