#include "NextHookRuntime.h"
#include "NextHookOwnedD3D11.h"
#include <wrl/client.h>
#include <mutex>
namespace {
std::mutex gate; NEXT_HOOK_D3D11_SESSION* renderer=nullptr;
Microsoft::WRL::ComPtr<IDXGISwapChain> ownedSwap;
uint64_t gen=0,seq=0;
bool started=false;
void StopLocked(){if(started){NextHookOwnedD3D11_Stop();started=false;ownedSwap.Reset();gen=seq=0;}if(renderer)NextHookD3D11_Reset(renderer);}
}
uint32_t WINAPI NextHookRuntime_GetAbiVersion(void){return 1;}
HRESULT WINAPI NextHookRuntime_Initialize(uint32_t abi){
    if(abi!=NextHookRuntime_GetAbiVersion())return E_INVALIDARG;
    std::lock_guard<std::mutex> lock(gate);if(renderer)return S_FALSE;return NextHookD3D11_Create(&renderer);
}
HRESULT WINAPI NextHookRuntime_StartPresent(IDXGISwapChain* swap,HANDLE frame,UINT w,UINT h,uint64_t generation,uint64_t sequence){
    if(!swap||!frame||!w||!h||!generation||!sequence)return E_INVALIDARG;
    std::lock_guard<std::mutex> lock(gate);if(!renderer)return E_UNEXPECTED;if(started)return HRESULT_FROM_WIN32(ERROR_BUSY);
    DXGI_SWAP_CHAIN_DESC desc{};if(FAILED(swap->GetDesc(&desc))||!desc.OutputWindow)return E_INVALIDARG;
    DWORD pid=0;if(!GetWindowThreadProcessId(desc.OutputWindow,&pid)||pid!=GetCurrentProcessId())return E_ACCESSDENIED;
    Microsoft::WRL::ComPtr<ID3D11Device> device;auto hr=swap->GetDevice(IID_PPV_ARGS(&device));if(FAILED(hr))return hr;
    hr=NextHookD3D11_BindHandle(renderer,device.Get(),frame,w,h,generation);if(FAILED(hr))return hr;
    hr=NextHookOwnedD3D11_Start(renderer,swap);if(FAILED(hr)){NextHookD3D11_Reset(renderer);return hr;}
    started=true;ownedSwap=swap;gen=generation;seq=sequence;
    hr=NextHookOwnedD3D11_Publish(gen,seq,TRUE);if(FAILED(hr))StopLocked();return hr;
}
HRESULT WINAPI NextHookRuntime_Publish(uint64_t generation,uint64_t sequence,BOOL visible){
    std::lock_guard<std::mutex> lock(gate);if(!started||generation!=gen||sequence<seq||!sequence)return E_INVALIDARG;
    const auto hr=NextHookOwnedD3D11_Publish(generation,sequence,visible);if(SUCCEEDED(hr))seq=sequence;return hr;
}
HRESULT WINAPI NextHookRuntime_StopPresent(void){std::lock_guard<std::mutex> lock(gate);if(!started)return S_FALSE;StopLocked();return S_OK;}
HRESULT WINAPI NextHookRuntime_GetStatus(NEXT_RUNTIME_STATUS* out){
    if(!out)return E_POINTER;std::lock_guard<std::mutex> lock(gate);
    NEXT_OWNED_D3D11_STATUS s{};const bool proved=started&&SUCCEEDED(NextHookOwnedD3D11_Status(&s))&&s.active&&s.drawn&&s.callbackCount>0&&s.lastRender==S_OK;
    *out={1,GetCurrentProcessId(),renderer?TRUE:FALSE,proved?TRUE:FALSE};return S_OK;
}
HRESULT WINAPI NextHookRuntime_Shutdown(void){
    std::lock_guard<std::mutex> lock(gate);if(!renderer)return S_FALSE;
    StopLocked();NextHookD3D11_Destroy(renderer);renderer=nullptr;return S_OK;
}