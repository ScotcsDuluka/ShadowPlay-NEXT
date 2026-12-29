#pragma once
#include <windows.h>
#include <d3d11.h>
#include <stdint.h>
#ifdef NEXT_HOOK_MODULE_EXPORTS
#define NEXT_HOOK_API __declspec(dllexport)
#else
#define NEXT_HOOK_API __declspec(dllimport)
#endif
#ifdef __cplusplus
extern "C" {
#endif
// ABI 1. Cooperative in-process consumer; only use an application-owned D3D11
// device/context/render target and an explicitly authenticated producer session.
// No automatic hook installation, process discovery, remote loading or capture.
typedef struct NEXT_HOOK_D3D11_SESSION NEXT_HOOK_D3D11_SESSION;
typedef enum NEXT_HOOK_FRAME_STATUS {
 NEXT_HOOK_FRAME_COPIED=0,NEXT_HOOK_FRAME_UNCHANGED=1,NEXT_HOOK_FRAME_BUSY=2,
 NEXT_HOOK_FRAME_HIDDEN=3,NEXT_HOOK_FRAME_INVALID=4,NEXT_HOOK_FRAME_DEVICE_ERROR=5
} NEXT_HOOK_FRAME_STATUS;
NEXT_HOOK_API uint32_t WINAPI NextHookD3D11_GetAbiVersion(void);
NEXT_HOOK_API HRESULT WINAPI NextHookD3D11_Create(NEXT_HOOK_D3D11_SESSION** session);
NEXT_HOOK_API HRESULT WINAPI NextHookD3D11_BindHandle(NEXT_HOOK_D3D11_SESSION* session,ID3D11Device* device,HANDLE trustedReadHandle,UINT width,UINT height,uint64_t generation);
NEXT_HOOK_API HRESULT WINAPI NextHookD3D11_BindNamed(NEXT_HOOK_D3D11_SESSION* session,ID3D11Device* device,const wchar_t* trustedName,LUID adapter,UINT width,UINT height,uint64_t generation);
NEXT_HOOK_API HRESULT WINAPI NextHookD3D11_Render(NEXT_HOOK_D3D11_SESSION* session,ID3D11DeviceContext* context,ID3D11RenderTargetView* target,UINT width,UINT height,uint64_t generation,uint64_t sequence,BOOL visible,NEXT_HOOK_FRAME_STATUS* status,BOOL* drawn);
NEXT_HOOK_API void WINAPI NextHookD3D11_Reset(NEXT_HOOK_D3D11_SESSION* session);
NEXT_HOOK_API void WINAPI NextHookD3D11_Destroy(NEXT_HOOK_D3D11_SESSION* session);
#ifdef __cplusplus
}
#endif
