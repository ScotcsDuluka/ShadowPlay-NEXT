#pragma once
#include <windows.h>
#include <stdint.h>
#include <dxgi.h>
#ifdef NEXT_HOOK_RUNTIME_EXPORTS
#define NEXT_RUNTIME_API __declspec(dllexport)
#else
#define NEXT_RUNTIME_API __declspec(dllimport)
#endif
#ifdef __cplusplus
extern "C" {
#endif
// A cooperating application's approved local plugin loader calls Initialize
// after loading the module. No work is executed in DllMain. No process target
// or remote operation exists in this API. Present attachment is a later step.
typedef struct NEXT_RUNTIME_STATUS {
    uint32_t abiVersion;
    uint32_t processId;
    BOOL initialized;
    BOOL presentReady;
} NEXT_RUNTIME_STATUS;
NEXT_RUNTIME_API uint32_t WINAPI NextHookRuntime_GetAbiVersion(void);
NEXT_RUNTIME_API HRESULT WINAPI NextHookRuntime_Initialize(uint32_t abiVersion);
// Explicitly supplied, current-process swapchain and authenticated local read handle.
// A successful attach does not promise a rendered frame; GetStatus is authoritative.
NEXT_RUNTIME_API HRESULT WINAPI NextHookRuntime_StartPresent(IDXGISwapChain* swap,HANDLE frame,UINT width,UINT height,uint64_t generation,uint64_t sequence);
NEXT_RUNTIME_API HRESULT WINAPI NextHookRuntime_Publish(uint64_t generation,uint64_t sequence,BOOL visible);
NEXT_RUNTIME_API HRESULT WINAPI NextHookRuntime_StopPresent(void);
NEXT_RUNTIME_API HRESULT WINAPI NextHookRuntime_GetStatus(NEXT_RUNTIME_STATUS* out);
NEXT_RUNTIME_API HRESULT WINAPI NextHookRuntime_Shutdown(void);
#ifdef __cplusplus
}
#endif