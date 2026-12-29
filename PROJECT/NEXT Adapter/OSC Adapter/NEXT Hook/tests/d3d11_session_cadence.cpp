#include "OverlaySession.h"
#include <cstdio>
#include <cstdlib>
#include <chrono>
#include <thread>
#include <algorithm>
#include <vector>
#include <cmath>
using Microsoft::WRL::ComPtr;using namespace next_hook;using Clock=std::chrono::steady_clock;
static void check(bool ok,const char* why){if(!ok){std::fprintf(stderr,"FAIL: %s\n",why);std::exit(1);}}
int main(){
 ComPtr<ID3D11Device> p,c;ComPtr<ID3D11DeviceContext> pc,cc;
 check(SUCCEEDED(D3D11CreateDevice(nullptr,D3D_DRIVER_TYPE_HARDWARE,nullptr,D3D11_CREATE_DEVICE_BGRA_SUPPORT,nullptr,0,D3D11_SDK_VERSION,&p,nullptr,&pc)),"producer");
 ComPtr<IDXGIDevice> dx;ComPtr<IDXGIAdapter> adapter;check(SUCCEEDED(p.As(&dx))&&SUCCEEDED(dx->GetAdapter(&adapter)),"adapter");
 check(SUCCEEDED(D3D11CreateDevice(adapter.Get(),D3D_DRIVER_TYPE_UNKNOWN,nullptr,D3D11_CREATE_DEVICE_BGRA_SUPPORT,nullptr,0,D3D11_SDK_VERSION,&c,nullptr,&cc)),"consumer");
 D3D11_TEXTURE2D_DESC d{};d.Width=1920;d.Height=1080;d.MipLevels=1;d.ArraySize=1;d.Format=DXGI_FORMAT_B8G8R8A8_UNORM;d.SampleDesc.Count=1;d.Usage=D3D11_USAGE_DEFAULT;d.BindFlags=D3D11_BIND_RENDER_TARGET|D3D11_BIND_SHADER_RESOURCE;
 ComPtr<ID3D11Texture2D> synthetic,shared,output;check(SUCCEEDED(p->CreateTexture2D(&d,nullptr,&synthetic)),"source");
 ComPtr<ID3D11RenderTargetView> srcView,outView;check(SUCCEEDED(p->CreateRenderTargetView(synthetic.Get(),nullptr,&srcView)),"source rtv");
 check(SUCCEEDED(c->CreateTexture2D(&d,nullptr,&output))&&SUCCEEDED(c->CreateRenderTargetView(output.Get(),nullptr,&outView)),"owned target");
 d.BindFlags=D3D11_BIND_SHADER_RESOURCE;d.MiscFlags=D3D11_RESOURCE_MISC_SHARED_NTHANDLE|D3D11_RESOURCE_MISC_SHARED_KEYEDMUTEX;
 check(SUCCEEDED(p->CreateTexture2D(&d,nullptr,&shared)),"shared");
 ComPtr<IDXGIResource1> resource;ComPtr<IDXGIKeyedMutex> key;check(SUCCEEDED(shared.As(&resource))&&SUCCEEDED(shared.As(&key)),"share interfaces");
 HANDLE handle=nullptr;check(SUCCEEDED(resource->CreateSharedHandle(nullptr,DXGI_SHARED_RESOURCE_READ,nullptr,&handle)),"handle");
 D3D11OverlaySession session;check(SUCCEEDED(session.Bind(c.Get(),handle,1920,1080,1)),"bind");
 const float blue[]={0,0,1,1};const float redPremul[]={0.5f,0,0,0.5f};
 constexpr unsigned frameCount=225;unsigned drawn=0,copied=0,busy=0,producerBusy=0,over=0;std::uint64_t seq=0;
 std::vector<double> costs;costs.reserve(frameCount);
 auto begin=Clock::now();
 for(unsigned i=0;i<frameCount;++i){
  std::this_thread::sleep_until(begin+std::chrono::microseconds(1000000ull*i/75));auto start=Clock::now();
  if(key->AcquireSync(0,0)==S_OK){pc->ClearRenderTargetView(srcView.Get(),redPremul);pc->CopyResource(shared.Get(),synthetic.Get());pc->Flush();check(key->ReleaseSync(0)==S_OK,"release");++seq;}else ++producerBusy;
  cc->ClearRenderTargetView(outView.Get(),blue);
  if(seq){auto r=session.Render(cc.Get(),outView.Get(),1920,1080,1,seq,true);check(SUCCEEDED(r.renderStatus),"session render");if(r.drawn)++drawn;if(r.frame==FrameResult::Copied)++copied;if(r.frame==FrameResult::Busy)++busy;}
  double ms=std::chrono::duration<double,std::milli>(Clock::now()-start).count();costs.push_back(ms);if(ms>1000.0/75)++over;
 }
 std::sort(costs.begin(),costs.end());
 std::printf("1080p 75Hz full session: requested=%u copied=%u drawn=%u producer_busy=%u receiver_busy=%u over_budget=%u CPU_submit_p95=%.3fms max=%.3fms\n",frameCount,copied,drawn,producerBusy,busy,over,costs[frameCount*95/100],costs.back());
 check(drawn>0&&session.HasFrame(),"no rendered frame");
 // Inspect the fixture-owned rendered pixel only.
 d.MiscFlags=0;d.BindFlags=0;d.Usage=D3D11_USAGE_STAGING;d.CPUAccessFlags=D3D11_CPU_ACCESS_READ;
 ComPtr<ID3D11Texture2D> read;check(SUCCEEDED(c->CreateTexture2D(&d,nullptr,&read)),"read");
 cc->CopyResource(read.Get(),output.Get());D3D11_MAPPED_SUBRESOURCE m{};check(SUCCEEDED(cc->Map(read.Get(),0,D3D11_MAP_READ,0,&m)),"map");
 auto* pixel=static_cast<unsigned char*>(m.pData)+540*m.RowPitch+960*4;
 check(std::abs(int(pixel[0])-127)<=2&&pixel[1]==0&&std::abs(int(pixel[2])-128)<=2&&pixel[3]==255,"alpha blend");
 cc->Unmap(read.Get(),0);
 check(!session.Render(cc.Get(),outView.Get(),1920,1080,1,seq,false).drawn&&!session.HasFrame(),"hidden");
 check(!session.Render(cc.Get(),outView.Get(),1920,1080,2,seq,true).drawn&&!session.HasFrame(),"stale generation");
 check(SUCCEEDED(session.Bind(c.Get(),handle,1920,1080,2)),"rebind");CloseHandle(handle);
 auto recovered=session.Render(cc.Get(),outView.Get(),1920,1080,2,1,true);check(recovered.drawn,"recovery");
 session.Reset();check(!session.HasFrame(),"reset");
 std::puts("PASS: actual composed pixel, hide, stale generation, rebind, reset. CPU submission only, not a game FPS benchmark.");
}
