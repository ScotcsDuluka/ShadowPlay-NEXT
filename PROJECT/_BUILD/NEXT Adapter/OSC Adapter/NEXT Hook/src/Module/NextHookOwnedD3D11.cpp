#include "NextHookOwnedD3D11.h"
#include <uih.h>
#include <mutex>
namespace {
std::mutex lifecycle, stateLock;
struct State{
 NEXT_HOOK_D3D11_SESSION* session=nullptr;IDXGISwapChain* swap=nullptr;
 uint64_t generation=0,sequence=0,calls=0;BOOL visible=FALSE,drawn=FALSE;
 HRESULT last=S_FALSE;
}state;
void RenderOwned(IDXGISwapChain* swap,ID3D11Device*,ID3D11DeviceContext* context,ID3D11RenderTargetView* target,UINT w,UINT h){
 std::unique_lock<std::mutex> lock(stateLock,std::try_to_lock);
 if(!lock.owns_lock()||!state.session||swap!=state.swap)return;
 ++state.calls;
 if(!state.generation){state.drawn=FALSE;state.last=S_FALSE;return;}
 NEXT_HOOK_FRAME_STATUS status=NEXT_HOOK_FRAME_INVALID;
 state.last=NextHookD3D11_Render(state.session,context,target,w,h,state.generation,state.sequence,state.visible,&status,&state.drawn);
}
}
HRESULT WINAPI NextHookOwnedD3D11_Start(NEXT_HOOK_D3D11_SESSION* session,IDXGISwapChain* swap){
 if(!session||!swap)return E_INVALIDARG;
 std::lock_guard<std::mutex> life(lifecycle);
 {std::lock_guard<std::mutex> lock(stateLock);if(state.session)return HRESULT_FROM_WIN32(ERROR_BUSY);state={};state.session=session;state.swap=swap;}
 uih::Config config{};config.module=nullptr;config.backend=uih::Backend::D3D11;config.menuKey=0;config.unloadKey=0;config.ownedD3D11SwapChain=swap;config.ownedD3D11Present=RenderOwned;
 uih::Start(config);return S_OK;
}
HRESULT WINAPI NextHookOwnedD3D11_Publish(uint64_t generation,uint64_t sequence,BOOL visible){
 std::lock_guard<std::mutex> lock(stateLock);if(!state.session||!generation)return E_INVALIDARG;
 if(generation<state.generation||(generation==state.generation&&sequence!=0&&sequence<state.sequence))return E_INVALIDARG;
 // A new exact generation/sequence or visibility change invalidates old draw proof.
 if(generation!=state.generation||sequence!=state.sequence||visible!=state.visible){state.drawn=FALSE;state.last=S_FALSE;}
 state.generation=generation;state.sequence=sequence;state.visible=visible;return S_OK;
}
HRESULT WINAPI NextHookOwnedD3D11_Status(NEXT_OWNED_D3D11_STATUS* out){
 if(!out)return E_POINTER;std::lock_guard<std::mutex> lock(stateLock);
 *out={1,state.session!=nullptr,uih::ActiveBackend()==uih::Backend::D3D11,state.drawn,state.calls,state.last};return S_OK;
}
void WINAPI NextHookOwnedD3D11_Stop(void){
 std::lock_guard<std::mutex> life(lifecycle);
 {std::lock_guard<std::mutex> lock(stateLock);if(!state.session)return;}
 uih::Stop();
 std::lock_guard<std::mutex> lock(stateLock);state={};
}
