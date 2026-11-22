// launcher_preflight_test.cpp - offline proof for the shared CEF runtime
// payload pre-flight. Compiles the REAL src/launcher_util.cpp (no CEF
// headers needed) against a fixture directory tree and asserts the
// required/optional classification of CefRuntimePayloadCheck.
// Part of tests/run-launcher-preflight-tests.ps1 (cl.exe, /W4 /WX); it
// never opens the Launcher, touches config.json, or writes outside its
// own temporary directory.
#include "launcher_util.h"

#include <windows.h>

#include <fstream>
#include <iostream>
#include <string>

namespace {

bool MakeFile(const std::wstring& dir, const std::wstring& rel) {
  const std::wstring full = launcherutil::JoinPath(dir, rel);
  launcherutil::EnsureParentDir(full);
  std::ofstream f(full.c_str(), std::ios::binary | std::ios::trunc);
  f << 'x';
  return static_cast<bool>(f);
}

bool Contains(const std::string& list, const std::string& item) {
  return list.find(item) != std::string::npos;
}

}  // namespace

int main() {
  int failures = 0;
  auto fail = [&failures](const std::string& what) {
    std::cout << "FAIL: " << what << "\n";
    ++failures;
  };

  const wchar_t* dir = L"cef-runtime-preflight-fixture";
  CreateDirectoryW(dir, NULL);

  // Case 1: empty runtime dir -> required check fails, lists everything.
  std::string required, optional;
  if (launcherutil::CefRuntimePayloadCheck(dir, &required, &optional)) {
    fail("empty runtime dir passed the required-file check");
  }
  if (!Contains(required, "icudtl.dat") ||
      !Contains(required, "locales\\en-US.pak")) {
    fail("required list did not name icudtl.dat and locales\\en-US.pak: " +
         required);
  }
  if (!Contains(optional, "cef.pak") ||
      !Contains(optional, "cef_100_percent.pak") ||
      !Contains(optional, "cef_200_percent.pak")) {
    fail("optional list did not name all three resource paks: " + optional);
  }

  // Case 2: complete payload -> ok, both lists empty.
  for (const wchar_t* rel :
       {L"icudtl.dat", L"locales\\en-US.pak", L"cef.pak",
        L"cef_100_percent.pak", L"cef_200_percent.pak"}) {
    if (!MakeFile(dir, rel)) fail("fixture file creation failed");
  }
  if (!launcherutil::CefRuntimePayloadCheck(dir, &required, &optional)) {
    fail("complete runtime dir failed the check");
  }
  if (!required.empty() || !optional.empty()) {
    fail("complete runtime dir reported missing files: " + required + " | " +
         optional);
  }

  // Case 3: only resource paks missing -> ok=true, degraded list named.
  const wchar_t* dir2 = L"cef-runtime-preflight-paks-missing";
  CreateDirectoryW(dir2, NULL);
  MakeFile(dir2, L"icudtl.dat");
  MakeFile(dir2, L"locales\\en-US.pak");
  if (!launcherutil::CefRuntimePayloadCheck(dir2, &required, &optional)) {
    fail("missing paks alone must not fail the required check");
  }
  if (optional.find("cef.pak") == std::string::npos) {
    fail("degraded list did not name the missing paks: " + optional);
  }

  // Case 4: null list pointers are accepted (verdict unchanged).
  if (!launcherutil::CefRuntimePayloadCheck(dir, nullptr, nullptr)) {
    fail("null list pointers changed the required-file verdict");
  }
  const wchar_t* dir3 = L"cef-runtime-preflight-required-missing";
  CreateDirectoryW(dir3, NULL);
  if (launcherutil::CefRuntimePayloadCheck(dir3, nullptr, nullptr)) {
    fail("null list pointers hid a required-file failure");
  }

  // Case 5: a directory named like a payload file must NOT count as the
  // file (FileExists contract excludes FILE_ATTRIBUTE_DIRECTORY).
  const wchar_t* dir4 = L"cef-runtime-preflight-dir-trap";
  CreateDirectoryW(dir4, NULL);
  MakeFile(dir4, L"icudtl.dat");
  CreateDirectoryW(launcherutil::JoinPath(dir4, L"locales").c_str(), NULL);
  CreateDirectoryW(
      launcherutil::JoinPath(dir4, L"locales\\en-US.pak").c_str(), NULL);
  if (launcherutil::CefRuntimePayloadCheck(dir4, &required, &optional)) {
    fail("directory in place of locales\\en-US.pak passed the check");
  }

  if (failures == 0) std::cout << "launcher preflight test: PASS (5 cases)\n";
  return failures ? 1 : 0;
}
