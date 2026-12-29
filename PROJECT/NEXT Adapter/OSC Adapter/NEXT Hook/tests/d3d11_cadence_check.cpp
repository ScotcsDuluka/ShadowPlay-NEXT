#include "SharedFrameReceiver.h"
#include <chrono>
#include <thread>
#include <cstdio>
#include <cstdlib>
#include <algorithm>
#include <vector>
#include <cmath>
using Microsoft::WRL::ComPtr;
using namespace next_hook;
using Clock=std::chrono::steady_clock;
static void check(bool ok,const char* msg) {
    if(!ok){std::fprintf(stderr,"FAIL %s\n",msg); std::exit(1);}
}
int main(){
    ComPtr<ID3D11Device> p,c; ComPtr<ID3D11DeviceContext> pc,cc;
    check(SUCCEEDED(D3D11CreateDevice(nullptr,D3D_DRIVER_TYPE_HARDWARE,nullptr,D3D11_CREATE_DEVICE_BGRA_SUPPORT,nullptr,0,D3D11_SDK_VERSION,&p,nullptr,&pc)),"producer");
    ComPtr<IDXGIDevice> dx; ComPtr<IDXGIAdapter> ad;
    check(SUCCEEDED(p.As(&dx))&&SUCCEEDED(dx->GetAdapter(&ad)),"adapter");
    check(SUCCEEDED(D3D11CreateDevice(ad.Get(),D3D_DRIVER_TYPE_UNKNOWN,nullptr,D3D11_CREATE_DEVICE_BGRA_SUPPORT,nullptr,0,D3D11_SDK_VERSION,&c,nullptr,&cc)),"consumer");
    DXGI_ADAPTER_DESC ai{}; ad->GetDesc(&ai); std::wprintf(L"1080p owned fixture on %ls\n",ai.Description);
    D3D11_TEXTURE2D_DESC d{}; d.Width=1920; d.Height=1080; d.MipLevels=1; d.ArraySize=1;
    d.Format=DXGI_FORMAT_B8G8R8A8_UNORM; d.SampleDesc.Count=1; d.Usage=D3D11_USAGE_DEFAULT;
    d.BindFlags=D3D11_BIND_RENDER_TARGET|D3D11_BIND_SHADER_RESOURCE;
    ComPtr<ID3D11Texture2D> src,shared;
    check(SUCCEEDED(p->CreateTexture2D(&d,nullptr,&src)),"source");
    ComPtr<ID3D11RenderTargetView> rtv; check(SUCCEEDED(p->CreateRenderTargetView(src.Get(),nullptr,&rtv)),"target");
    d.BindFlags=D3D11_BIND_SHADER_RESOURCE; d.MiscFlags=D3D11_RESOURCE_MISC_SHARED_NTHANDLE|D3D11_RESOURCE_MISC_SHARED_KEYEDMUTEX;
    check(SUCCEEDED(p->CreateTexture2D(&d,nullptr,&shared)),"shared");
    ComPtr<IDXGIResource1> res; ComPtr<IDXGIKeyedMutex> key;
    check(SUCCEEDED(shared.As(&res))&&SUCCEEDED(shared.As(&key)),"sharing");
    HANDLE h=nullptr; check(SUCCEEDED(res->CreateSharedHandle(nullptr,DXGI_SHARED_RESOURCE_READ,nullptr,&h)),"handle");
    SharedFrameReceiver receiver; check(SUCCEEDED(receiver.Attach(c.Get(),h,1920,1080,1)),"receiver"); CloseHandle(h);
    constexpr unsigned frames=150;
    unsigned busy=0,copied=0,producerBusy=0,overBudget=0; std::uint64_t serial=0;
    std::vector<double> cpu; cpu.reserve(frames);
    const auto begin=Clock::now();
    for(unsigned i=0;i<frames;++i){
        const auto deadline=begin+std::chrono::microseconds((1000000ull*i)/75);
        std::this_thread::sleep_until(deadline);
        const auto start=Clock::now();
        if(key->AcquireSync(0,0)==S_OK){
            const float color[]={float(i%2)*0.25f,0.5f,0.125f,1.0f};
            pc->ClearRenderTargetView(rtv.Get(),color); pc->CopyResource(shared.Get(),src.Get()); pc->Flush();
            check(key->ReleaseSync(0)==S_OK,"release"); ++serial;
        }else ++producerBusy;
        if(serial){
            auto result=receiver.Receive(1,serial,true);
            if(result==FrameResult::Copied)++copied;
            else if(result==FrameResult::Busy)++busy;
            else check(result==FrameResult::Unchanged,"unexpected receiver status");
        }
        const double ms=std::chrono::duration<double,std::milli>(Clock::now()-start).count();
        cpu.push_back(ms); if(ms>1000.0/75)++overBudget;
    }
    std::sort(cpu.begin(),cpu.end());
    std::printf("target=%u frames, copied=%u producer_busy=%u receiver_busy=%u over_budget=%u CPU_submit_p50=%.3fms p95=%.3fms max=%.3fms\n",frames,copied,producerBusy,busy,overBudget,cpu[frames/2],cpu[(frames*95)/100],cpu.back());
    check(copied>0&&receiver.Texture(),"no frame");
    // CPU readback only for final verification of this test-owned texture.
    d.BindFlags=0; d.MiscFlags=0; d.Usage=D3D11_USAGE_STAGING; d.CPUAccessFlags=D3D11_CPU_ACCESS_READ;
    ComPtr<ID3D11Texture2D> verify; check(SUCCEEDED(c->CreateTexture2D(&d,nullptr,&verify)),"verify");
    cc->CopyResource(verify.Get(),receiver.Texture());
    D3D11_MAPPED_SUBRESOURCE m{}; check(SUCCEEDED(cc->Map(verify.Get(),0,D3D11_MAP_READ,0,&m)),"map");
    auto pixel=static_cast<const unsigned char*>(m.pData);
    check(std::abs(int(pixel[0])-32)<=1 && std::abs(int(pixel[1])-128)<=1 && (pixel[2]==0||std::abs(int(pixel[2])-64)<=1)&&pixel[3]==255,"final pixel");
    cc->Unmap(verify.Get(),0);
    std::puts("Final test pixel verified. Timings are CPU submit costs, not GPU completion or game FPS.");
}
