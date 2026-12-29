#include "OscPanelInput.h"
#include "OscDesktopPointer.h"
#include "OscFrameVisibility.h"
// osc_main.cpp — NEXT OSC (ของเรา): host C++ เหมือน NVIDIA Share.exe
//
// เฟส B+C: OSR (offscreen) + layered compositor per-pixel alpha + input forwarding
// + page server :3000 + toggle :59003 + อ่าน OSC.json จากโฟลเดอร์ข้อมูลผู้ใช้ (OscDataPaths.h) — ใช้แทน CefSharp
//
// เลียนแบบของแท้ (จาก import table ของ Share.exe จริง):
//   CEF OnPaint (BGRA) → premultiply → UpdateLayeredWindow (WS_EX_LAYERED)
//   = Layered Window + AlphaBlend + GDI แบบเดียวกับ offscreen_window.cpp ของ NVIDIA
//
// ★ หน้าต่าง/หน้า CEF ค้างตลอดอายุโปรเซสและ HWND topmost เสมอ.
//   Keep the full window region in both states so DComp content remains visible.
//   Closed-state cross-process click-through requires a per-pixel layered surface.
#ifndef NOMINMAX
#define NOMINMAX            // ก่อนทุก header — CEF ดึง windows.h เข้ามาเอง
#endif
#ifndef WIN32_LEAN_AND_MEAN
#define WIN32_LEAN_AND_MEAN
#endif
#include <winsock2.h>
#include "include/cef_app.h"
#include "include/cef_client.h"
#include "include/cef_browser.h"
#if defined(OSC_DIAG_CPU_PROFILE)
#include "include/cef_devtools_message_observer.h"
#include "include/cef_registration.h"
#endif
#include "include/cef_parser.h"
#include "include/cef_keyboard_handler.h"
#include "include/wrapper/cef_helpers.h"
#include "include/wrapper/cef_message_router.h"
#include "include/base/cef_logging.h"

#include <windows.h>
#include <imm.h>
#pragma comment(lib, "imm32.lib")
#ifdef SHADOWPLAY_CBT1
#include <delayimp.h>
#include <winhttp.h>
#include "include/cef_version.h"
#endif
#include <psapi.h>
#include "osc_shared_storage.h"
#include <windowsx.h>      // GET_X_LPARAM / GET_Y_LPARAM
#include <string>
#include <filesystem>
#include <atomic>
#include <algorithm>
#include <shlwapi.h>
#include <cmath>
#include <vector>
#include <functional>
#include <mutex>
#include <thread>
#include <condition_variable>
#include <chrono>
#include <memory>
// ★ GPU compositor ทั้งสายแบบของแท้ (offscreen_renderer_d3d11.cpp):
//   CEF shared texture (D3D11) → shader premultiply → swapchain alpha → DComp
//   ไม่มีพิกเซลแตะ CPU เลย (เดิม: premultiply 7MB/เฟรมใน C++ = กระตุก + กิน CPU)
#include <d3d11.h>
#include <d3d11_4.h>   // [FIX-D] ID3D11Multithread (SetMultithreadProtected)
#include <d3d11_3.h>   // ID3D11Device1 + OpenSharedResource1 (NT handle ของ CEF)
#include <dxgi1_2.h>
#include <dxgi1_3.h>
#include <dcomp.h>
#include <d3dcompiler.h>
#include <cstring>
#include "../../../NEXT Adapter/OSC Adapter/Duluka Hook/include/osc_frame_bridge.h"
#include "OscFramePublisher/OscD3D9FramePublisher/OscD3D9FramePublisher.h"
#include "OscFramePublisher/OscD3D11FramePublisher/OscD3D11FramePublisher.h"
#include "OscFramePublisher/NextD3D11FramePublisher/NextD3D11FramePublisher.h"
#include "OscFramePublisher/Common/OscFrameUtilities.h"
#include "OscFramePublisher/Common/OscHookTransportPolicy.h"
#include "OscDesktopFrameQueue.h"
#include "OscDesktopFps.h"
#include "OscAtomicConfigFile.h"
#include "OscDataPaths.h"
#include "OscRendererPolicy.h"
#pragma comment(lib, "d3d11.lib")
#pragma comment(lib, "dxgi.lib")
#pragma comment(lib, "dcomp.lib")
#pragma comment(lib, "d3dcompiler.lib")
#pragma comment(lib, "psapi.lib")
#pragma comment(lib, "winmm.lib")
#include <mmsystem.h>

#include "Rendering/OscRenderBackend.h"
#include "Base/OscHostAssembly.inc"
