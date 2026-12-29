#include "NextHookD3D11.h"
#include "OverlaySession.h"
#include <new>
struct NEXT_HOOK_D3D11_SESSION {next_hook::D3D11OverlaySession renderer;};
using next_hook::FrameResult;
static NEXT_HOOK_FRAME_STATUS code(FrameResult f) noexcept{
 switch(f){
 case FrameResult::Copied:return NEXT_HOOK_FRAME_COPIED;
 case FrameResult::Unchanged:return NEXT_HOOK_FRAME_UNCHANGED;
 case FrameResult::Busy:return NEXT_HOOK_FRAME_BUSY;
 case FrameResult::Hidden:return NEXT_HOOK_FRAME_HIDDEN;
 case FrameResult::Invalid:return NEXT_HOOK_FRAME_INVALID;
 default:return NEXT_HOOK_FRAME_DEVICE_ERROR;
 }
}
uint32_t WINAPI NextHookD3D11_GetAbiVersion(void){return 1;}
HRESULT WINAPI NextHookD3D11_Create(NEXT_HOOK_D3D11_SESSION** out){
 if(!out)return E_POINTER;*out=nullptr;try{*out=new NEXT_HOOK_D3D11_SESSION;return S_OK;}catch(...){return E_OUTOFMEMORY;}
}
HRESULT WINAPI NextHookD3D11_BindHandle(NEXT_HOOK_D3D11_SESSION* s,ID3D11Device* d,HANDLE h,UINT w,UINT y,uint64_t g){
 if(!s)return E_POINTER;try{return s->renderer.Bind(d,h,w,y,g);}catch(...){s->renderer.Reset();return E_FAIL;}
}
HRESULT WINAPI NextHookD3D11_BindNamed(NEXT_HOOK_D3D11_SESSION* s,ID3D11Device* d,const wchar_t* name,LUID adapter,UINT w,UINT h,uint64_t g){
 if(!s)return E_POINTER;try{return s->renderer.BindNamedTrusted(d,name,adapter,w,h,g);}catch(...){s->renderer.Reset();return E_FAIL;}
}
HRESULT WINAPI NextHookD3D11_Render(NEXT_HOOK_D3D11_SESSION* s,ID3D11DeviceContext* c,ID3D11RenderTargetView* t,UINT w,UINT h,uint64_t g,uint64_t q,BOOL visible,NEXT_HOOK_FRAME_STATUS* status,BOOL* drawn){
 if(!s||!status||!drawn)return E_POINTER;*status=NEXT_HOOK_FRAME_INVALID;*drawn=FALSE;
 try{auto r=s->renderer.Render(c,t,w,h,g,q,visible!=FALSE);*status=code(r.frame);*drawn=r.drawn?TRUE:FALSE;return r.renderStatus;}
 catch(...){s->renderer.Reset();return E_FAIL;}
}
void WINAPI NextHookD3D11_Reset(NEXT_HOOK_D3D11_SESSION* s){if(s)s->renderer.Reset();}
void WINAPI NextHookD3D11_Destroy(NEXT_HOOK_D3D11_SESSION* s){delete s;}
