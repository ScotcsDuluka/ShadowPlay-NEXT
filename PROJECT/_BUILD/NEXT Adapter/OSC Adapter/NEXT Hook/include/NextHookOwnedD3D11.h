#pragma once
#include "NextHookD3D11.h"
#include <dxgi.h>
#ifdef NEXT_OWNED_HOOK_EXPORTS
#define NEXT_OWNED_API __declspec(dllexport)
#else
#define NEXT_OWNED_API __declspec(dllimport)
#endif
#ifdef __cplusplus
extern "C" {
#endif
// Cooperative host supplies its own exact swap chain and bound renderer session.
// One owned session per process; caller keeps session and swap chain alive until Stop.
// Importing or loading this module alone never installs a hook.
typedef struct NEXT_OWNED_D3D11_STATUS {
 uint32_t abiVersion;
 BOOL requested;
 BOOL active;
 BOOL drawn;
 uint64_t callbackCount;
 HRESULT lastRender;
} NEXT_OWNED_D3D11_STATUS;
NEXT_OWNED_API HRESULT WINAPI NextHookOwnedD3D11_Start(NEXT_HOOK_D3D11_SESSION*,IDXGISwapChain*);
NEXT_OWNED_API HRESULT WINAPI NextHookOwnedD3D11_Publish(uint64_t generation,uint64_t sequence,BOOL visible);
NEXT_OWNED_API HRESULT WINAPI NextHookOwnedD3D11_Status(NEXT_OWNED_D3D11_STATUS*);
NEXT_OWNED_API void WINAPI NextHookOwnedD3D11_Stop(void);
#ifdef __cplusplus
}
#endif
