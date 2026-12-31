#ifndef LAUNCHER_INTRO_H_
#define LAUNCHER_INTRO_H_

#include <windows.h>
#include <string>

namespace launcherintro {
// UI thread only. A native child renders the original local MP4 above CEF.
// Failure leaves the existing browser visible and usable.
bool Start(HWND host, HWND browser, const std::wstring& mp4_path);
// Call on the UI thread after the browser's main page has loaded.
void PageReady(HWND host);
void Resize(HWND host);
}

#endif
