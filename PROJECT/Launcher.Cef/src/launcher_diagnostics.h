#pragma once
#include <string>
#include <windows.h>
namespace launchdiag {
void Start(bool permit);
void Stop();
std::string Status();
std::string Set(HWND owner, bool value);
}
