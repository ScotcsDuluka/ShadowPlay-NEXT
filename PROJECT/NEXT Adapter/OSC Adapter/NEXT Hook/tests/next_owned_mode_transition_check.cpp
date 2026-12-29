#include "NextOwnedModeController.h"
#include "NextD3D11FramePublisher.h"
#include "NextHookD3D11.h"
#include <cstdio>
#include <memory>
using Microsoft::WRL::ComPtr;
using namespace osc::next_mode;
using namespace osc::next_frame_publisher;
#define CHECK(x) do{if(!(x)){std::printf("FAIL %d %s\n",__LINE__,#x);return 1;}}while(false)
static bool Pixel(ID3D11Device*d,ID3D11DeviceContext*c,ID3D11Texture2D*t){
 D3D11_TEXTURE2D_DESC a{};t->GetDesc(&a);a.Usage=D3D11_USAGE_STAGING;a.BindFlags=0;a.MiscFlags=0;a.CPUAccessFlags=D3D11_CPU_ACCESS_READ;
 ComPtr<ID3D11Texture2D>stage;if(FAILED(d->CreateTexture2D(&a,nullptr,&stage)))return false;c->CopyResource(stage.Get(),t);
 D3D11_MAPPED_SUBRESOURCE m{};if(FAILED(c->Map(stage.Get(),0,D3D11_MAP_READ,0,&m)))return false;
 auto row=static_cast<const unsigned*>(m.pData);bool ok=row[0]==0xffa06030u;c->Unmap(stage.Get(),0);return ok;
}
int main(){
 ComPtr<ID3D11Device>d;ComPtr<ID3D11DeviceContext>c;CHECK(SUCCEEDED(D3D11CreateDevice(nullptr,D3D_DRIVER_TYPE_HARDWARE,nullptr,D3D11_CREATE_DEVICE_BGRA_SUPPORT,nullptr,0,D3D11_SDK_VERSION,&d,nullptr,&c)));
 D3D11_TEXTURE2D_DESC a{};a.Width=16;a.Height=16;a.MipLevels=a.ArraySize=1;a.SampleDesc.Count=1;a.Format=DXGI_FORMAT_B8G8R8A8_UNORM;a.Usage=D3D11_USAGE_DEFAULT;a.BindFlags=D3D11_BIND_RENDER_TARGET|D3D11_BIND_SHADER_RESOURCE;
 ComPtr<ID3D11Texture2D>src,desktop,hook;ComPtr<ID3D11RenderTargetView>sv,hv;
 CHECK(SUCCEEDED(d->CreateTexture2D(&a,nullptr,&src))&&SUCCEEDED(d->CreateRenderTargetView(src.Get(),nullptr,&sv))&&SUCCEEDED(d->CreateTexture2D(&a,nullptr,&desktop))&&SUCCEEDED(d->CreateTexture2D(&a,nullptr,&hook))&&SUCCEEDED(d->CreateRenderTargetView(hook.Get(),nullptr,&hv)));
 const float color[]={160.0f/255,96.0f/255,48.0f/255,1},clear[]={0,0,0,1};c->ClearRenderTargetView(sv.Get(),color);c->CopyResource(desktop.Get(),src.Get());
 Publisher p;CHECK(SUCCEEDED(p.Initialize(d.Get()))&&p.Publish(src.Get())==PublishResult::Copied);auto f=p.Snapshot();
 NEXT_HOOK_D3D11_SESSION* raw=nullptr;CHECK(SUCCEEDED(NextHookD3D11_Create(&raw)));std::unique_ptr<NEXT_HOOK_D3D11_SESSION,decltype(&NextHookD3D11_Destroy)>session(raw,&NextHookD3D11_Destroy);
 CHECK(SUCCEEDED(NextHookD3D11_BindHandle(session.get(),d.Get(),f.readHandle,f.width,f.height,f.generation)));
 Controller state;
 auto visibleProof=[&](){auto o=state.State();if(!o.requestDesktop&&!o.requestHook)return false;
   return (o.requestDesktop&&o.desktopConfirmed&&Pixel(d.Get(),c.Get(),desktop.Get()))||
          (o.requestHook&&o.hookConfirmed&&Pixel(d.Get(),c.Get(),hook.Get()));};
 Ticket t{7,f.generation};Ticket bad{8,f.generation};
 CHECK(visibleProof());CHECK(state.RequestHook(t));CHECK(visibleProof()&&!state.State().requestHook);
 CHECK(!state.HookVisible(t,f.sequence,true)&&!state.HookProof(bad,f.sequence,true));
 c->ClearRenderTargetView(hv.Get(),clear);NEXT_HOOK_FRAME_STATUS status{};BOOL drawn=FALSE;
 CHECK(SUCCEEDED(NextHookD3D11_Render(session.get(),c.Get(),hv.Get(),16,16,f.generation,f.sequence,TRUE,&status,&drawn))&&drawn&&Pixel(d.Get(),c.Get(),hook.Get()));
 CHECK(state.HookProof(t,f.sequence,drawn)&&visibleProof()&&state.State().requestDesktop&&state.State().requestHook);
 CHECK(!state.HookVisible(t,f.sequence+1,true));CHECK(state.HookVisible(t,f.sequence,true)&&visibleProof()&&!state.State().requestDesktop);
 CHECK(state.RequestDesktop()&&visibleProof()&&state.State().requestHook&&state.State().requestDesktop);
 auto transition=state.State().transition;CHECK(!state.DesktopPresented(transition-1,true));
 c->CopyResource(desktop.Get(),src.Get());CHECK(Pixel(d.Get(),c.Get(),desktop.Get()));
 CHECK(state.DesktopPresented(transition,true)&&visibleProof()&&!state.State().requestHook);
 // Cancel a partially completed transition; the original Desktop never hides.
 CHECK(state.RequestHook(t)&&state.HookProof(t,f.sequence,true)&&state.RequestDesktop());
 CHECK(visibleProof()&&!state.HookVisible(t,f.sequence,true));
 // Timeout before visible acknowledgement also keeps Desktop confirmed.
 CHECK(state.RequestHook(t)&&state.HookProof(t,f.sequence,true));CHECK(state.Timeout(state.State().transition)&&visibleProof());
 // Actual abrupt Hook failure is explicitly "recovering": request Desktop
 // immediately and wait for a fresh desktop frame, never fabricate readiness.
 CHECK(state.RequestHook(t)&&state.HookProof(t,f.sequence,true)&&state.HookVisible(t,f.sequence,true)&&visibleProof());
 CHECK(state.HookLost(t)&&state.State().phase==Phase::RecoverDesktop&&state.State().requestDesktop&&!state.State().hookConfirmed&&!state.State().desktopConfirmed);
 c->CopyResource(desktop.Get(),src.Get());CHECK(state.DesktopPresented(state.State().transition,Pixel(d.Get(),c.Get(),desktop.Get()))&&visibleProof());
 std::puts("PASS owned desktop/hook surfaces: exact GPU pixels, make-before-break both directions, stale ack, cancellation, timeout and honest recovery. No production visibility changed.");return 0;
}
