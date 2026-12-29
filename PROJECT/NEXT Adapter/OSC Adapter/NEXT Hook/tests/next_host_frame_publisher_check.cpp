#include "NextD3D11FramePublisher.h"
#include "NextHookD3D11.h"
#include <d3d11_1.h>
#include <dxgi1_2.h>
#include <cstdio>
#include <memory>
using Microsoft::WRL::ComPtr;
using namespace osc::next_frame_publisher;
#define CHECK(x) do { if(!(x)){std::printf("FAIL line %d: %s\n",__LINE__,#x);return 1;} }while(false)
static HRESULT makeSource(ID3D11Device* d,UINT w,UINT h,ComPtr<ID3D11Texture2D>& t,ComPtr<ID3D11RenderTargetView>& v){
 D3D11_TEXTURE2D_DESC a{};a.Width=w;a.Height=h;a.MipLevels=a.ArraySize=1;a.SampleDesc.Count=1;
 a.Format=DXGI_FORMAT_B8G8R8A8_UNORM;a.Usage=D3D11_USAGE_DEFAULT;a.BindFlags=D3D11_BIND_RENDER_TARGET|D3D11_BIND_SHADER_RESOURCE;
 t.Reset();v.Reset();HRESULT hr=d->CreateTexture2D(&a,nullptr,&t);if(FAILED(hr))return hr;return d->CreateRenderTargetView(t.Get(),nullptr,&v);
}
static bool checkColor(ID3D11Device* d,ID3D11DeviceContext* c,ID3D11Texture2D* t,unsigned char blue,unsigned char green,unsigned char red){
 D3D11_TEXTURE2D_DESC a{};t->GetDesc(&a);a.Usage=D3D11_USAGE_STAGING;a.BindFlags=0;a.MiscFlags=0;a.CPUAccessFlags=D3D11_CPU_ACCESS_READ;
 ComPtr<ID3D11Texture2D> stage;if(FAILED(d->CreateTexture2D(&a,nullptr,&stage)))return false;
 c->CopyResource(stage.Get(),t);D3D11_MAPPED_SUBRESOURCE m{};if(FAILED(c->Map(stage.Get(),0,D3D11_MAP_READ,0,&m)))return false;
 auto b=static_cast<const unsigned char*>(m.pData);bool ok=b[0]==blue&&b[1]==green&&b[2]==red&&b[3]==255;c->Unmap(stage.Get(),0);return ok;
}
int main(){
 ComPtr<IDXGIFactory1> factory;CHECK(SUCCEEDED(CreateDXGIFactory1(IID_PPV_ARGS(&factory))));
 ComPtr<IDXGIAdapter1> adapter;ComPtr<ID3D11Device> host,consumer;ComPtr<ID3D11DeviceContext> hc,cc;
 for(UINT i=0;factory->EnumAdapters1(i,&adapter)!=DXGI_ERROR_NOT_FOUND;i++,adapter.Reset()){
  DXGI_ADAPTER_DESC1 info{};if(FAILED(adapter->GetDesc1(&info))||(info.Flags&DXGI_ADAPTER_FLAG_SOFTWARE))continue;
  if(SUCCEEDED(D3D11CreateDevice(adapter.Get(),D3D_DRIVER_TYPE_UNKNOWN,nullptr,D3D11_CREATE_DEVICE_BGRA_SUPPORT,nullptr,0,D3D11_SDK_VERSION,&host,nullptr,&hc))&&
     SUCCEEDED(D3D11CreateDevice(adapter.Get(),D3D_DRIVER_TYPE_UNKNOWN,nullptr,D3D11_CREATE_DEVICE_BGRA_SUPPORT,nullptr,0,D3D11_SDK_VERSION,&consumer,nullptr,&cc)))break;
  host.Reset();hc.Reset();consumer.Reset();cc.Reset();
 }
 CHECK(host&&consumer);
 Publisher p;CHECK(SUCCEEDED(p.Initialize(host.Get())));
 ComPtr<ID3D11Texture2D> src,out;ComPtr<ID3D11RenderTargetView> sv,ov;
 CHECK(SUCCEEDED(makeSource(host.Get(),64,32,src,sv)));CHECK(SUCCEEDED(makeSource(consumer.Get(),64,32,out,ov)));
 const float red[]{1,0,0,1},green[]{0,1,0,1},blue[]{0,0,1,1},clear[]{0,0,0,1};
 hc->ClearRenderTargetView(sv.Get(),red);CHECK(p.Publish(src.Get())==PublishResult::Copied);
 auto a=p.Snapshot();CHECK(a.visible&&a.sequence==1&&a.generation==1&&a.readHandle);
 NEXT_HOOK_D3D11_SESSION* raw=nullptr;CHECK(SUCCEEDED(NextHookD3D11_Create(&raw)));
 std::unique_ptr<NEXT_HOOK_D3D11_SESSION,decltype(&NextHookD3D11_Destroy)> session(raw,&NextHookD3D11_Destroy);
 CHECK(SUCCEEDED(NextHookD3D11_BindHandle(session.get(),consumer.Get(),a.readHandle,a.width,a.height,a.generation)));
 NEXT_HOOK_FRAME_STATUS status{};BOOL drawn=FALSE;
 cc->ClearRenderTargetView(ov.Get(),clear);
 CHECK(SUCCEEDED(NextHookD3D11_Render(session.get(),cc.Get(),ov.Get(),64,32,a.generation,a.sequence,TRUE,&status,&drawn))&&drawn&&status==NEXT_HOOK_FRAME_COPIED);
 CHECK(checkColor(consumer.Get(),cc.Get(),out.Get(),0,0,255));
 ComPtr<ID3D11Device1> c1;CHECK(SUCCEEDED(consumer.As(&c1)));
 ComPtr<ID3D11Texture2D> shared;CHECK(SUCCEEDED(c1->OpenSharedResource1(a.readHandle,IID_PPV_ARGS(&shared))));
 ComPtr<IDXGIKeyedMutex> mx;CHECK(SUCCEEDED(shared.As(&mx)));
 CHECK(mx->AcquireSync(0,0)==S_OK);hc->ClearRenderTargetView(sv.Get(),green);
 CHECK(p.Publish(src.Get())==PublishResult::Busy&&p.Snapshot().sequence==1);
 CHECK(mx->ReleaseSync(0)==S_OK);
 CHECK(p.Publish(src.Get())==PublishResult::Copied);auto b=p.Snapshot();CHECK(b.generation==a.generation&&b.sequence==2&&b.readHandle==a.readHandle);
 CHECK(SUCCEEDED(NextHookD3D11_Render(session.get(),cc.Get(),ov.Get(),64,32,b.generation,b.sequence,TRUE,&status,&drawn))&&drawn);
 CHECK(checkColor(consumer.Get(),cc.Get(),out.Get(),0,255,0));
 p.Hide();auto hidden=p.Snapshot();CHECK(!hidden.visible&&hidden.sequence==2);
 cc->ClearRenderTargetView(ov.Get(),blue);
 CHECK(SUCCEEDED(NextHookD3D11_Render(session.get(),cc.Get(),ov.Get(),64,32,hidden.generation,hidden.sequence,FALSE,&status,&drawn))&&!drawn);
 CHECK(checkColor(consumer.Get(),cc.Get(),out.Get(),255,0,0));
 CHECK(p.Publish(out.Get())==PublishResult::Invalid&&!p.Snapshot().visible);
 CHECK(SUCCEEDED(makeSource(host.Get(),80,40,src,sv)));CHECK(SUCCEEDED(makeSource(consumer.Get(),80,40,out,ov)));
 hc->ClearRenderTargetView(sv.Get(),blue);CHECK(p.Publish(src.Get())==PublishResult::Copied);
 auto resized=p.Snapshot();CHECK(resized.generation>a.generation&&resized.sequence==1&&resized.width==80);
 CHECK(SUCCEEDED(NextHookD3D11_BindHandle(session.get(),consumer.Get(),resized.readHandle,80,40,resized.generation)));
 CHECK(SUCCEEDED(NextHookD3D11_Render(session.get(),cc.Get(),ov.Get(),80,40,resized.generation,resized.sequence,TRUE,&status,&drawn))&&drawn);
 CHECK(checkColor(consumer.Get(),cc.Get(),out.Get(),255,0,0));
 p.Reset();CHECK(!p.Snapshot().readHandle&&!p.Snapshot().visible);
 CHECK(SUCCEEDED(p.Initialize(host.Get())));CHECK(p.Publish(src.Get())==PublishResult::Copied&&p.Snapshot().generation>resized.generation);
 NextHookD3D11_Reset(session.get());std::puts("PASS Host publisher -> actual NEXT Hook renderer: exact red/green/blue, busy no increment, hide, foreign-device reject, resize/rebind, monotonic generation.");
 return 0;
}