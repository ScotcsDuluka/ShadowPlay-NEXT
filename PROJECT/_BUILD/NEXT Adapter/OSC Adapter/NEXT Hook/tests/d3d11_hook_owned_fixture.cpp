#include "SharedFrameReceiver.h"
#include "OverlayCompositor.h"
#include <uih.h>
#include <cstdio>
#include <chrono>
#include <thread>
using Microsoft::WRL::ComPtr;
using namespace next_hook;
namespace {
ComPtr<ID3D11Device> device;
ComPtr<ID3D11DeviceContext> context;
ComPtr<ID3D11Texture2D> source,buffer,read;
ComPtr<ID3D11RenderTargetView> target;
SharedFrameReceiver receiver;
OverlayCompositor compositor;
unsigned calls=0;bool matched=false;HRESULT drawResult=E_FAIL;
void RenderOwnedFixture(){
    ++calls;
    if(matched)return;
    drawResult=compositor.Draw(context.Get(),receiver.Texture(),target.Get(),64,64);
    if(FAILED(drawResult))return;
    context->CopyResource(read.Get(),buffer.Get());
    D3D11_MAPPED_SUBRESOURCE m{};
    if(FAILED(context->Map(read.Get(),0,D3D11_MAP_READ,0,&m)))return;
    auto* p=static_cast<unsigned char*>(m.pData)+32*m.RowPitch+32*4;
    matched=p[0]>=126&&p[0]<=128&&p[1]==0&&p[2]>=127&&p[2]<=129&&p[3]==255;
    context->Unmap(read.Get(),0);
}
LRESULT CALLBACK Proc(HWND w,UINT msg,WPARAM wp,LPARAM lp){return DefWindowProcW(w,msg,wp,lp);}
}
int main(){
    // Self-owned, hidden, nonactivating host. No foreign process operations.
    WNDCLASSW wc{};wc.hInstance=GetModuleHandleW(nullptr);wc.lpfnWndProc=Proc;wc.lpszClassName=L"NEXT_Hook_SelfFixture";
    if(!RegisterClassW(&wc))return 1;
    HWND w=CreateWindowExW(WS_EX_NOACTIVATE|WS_EX_TOOLWINDOW,wc.lpszClassName,L"NEXT owned hook fixture",WS_POPUP,0,0,64,64,nullptr,nullptr,wc.hInstance,nullptr);
    if(!w)return 2;
    DXGI_SWAP_CHAIN_DESC sc{};sc.BufferDesc.Width=64;sc.BufferDesc.Height=64;sc.BufferDesc.Format=DXGI_FORMAT_B8G8R8A8_UNORM;
    sc.SampleDesc.Count=1;sc.BufferUsage=DXGI_USAGE_RENDER_TARGET_OUTPUT;sc.BufferCount=1;sc.OutputWindow=w;sc.Windowed=TRUE;sc.SwapEffect=DXGI_SWAP_EFFECT_DISCARD;
    ComPtr<IDXGISwapChain> swap;
    if(FAILED(D3D11CreateDeviceAndSwapChain(nullptr,D3D_DRIVER_TYPE_HARDWARE,nullptr,D3D11_CREATE_DEVICE_BGRA_SUPPORT,nullptr,0,D3D11_SDK_VERSION,&sc,&swap,&device,nullptr,&context)))return 3;
    if(FAILED(swap->GetBuffer(0,IID_PPV_ARGS(&buffer)))||FAILED(device->CreateRenderTargetView(buffer.Get(),nullptr,&target)))return 4;
    D3D11_TEXTURE2D_DESC d{};d.Width=64;d.Height=64;d.Format=DXGI_FORMAT_B8G8R8A8_UNORM;d.SampleDesc.Count=1;d.MipLevels=1;d.ArraySize=1;d.Usage=D3D11_USAGE_DEFAULT;d.BindFlags=D3D11_BIND_SHADER_RESOURCE;
    d.MiscFlags=D3D11_RESOURCE_MISC_SHARED_NTHANDLE|D3D11_RESOURCE_MISC_SHARED_KEYEDMUTEX;
    if(FAILED(device->CreateTexture2D(&d,nullptr,&source)))return 5;
    ComPtr<IDXGIKeyedMutex> key;ComPtr<IDXGIResource1> res;
    if(FAILED(source.As(&key))||FAILED(source.As(&res)))return 6;
    HANDLE h=nullptr;if(FAILED(res->CreateSharedHandle(nullptr,DXGI_SHARED_RESOURCE_READ,nullptr,&h)))return 7;
    if(key->AcquireSync(0,1000)!=S_OK)return 8;
    unsigned color[4096];for(auto& pixel:color)pixel=0x80800000u;
    context->UpdateSubresource(source.Get(),0,nullptr,color,64*4,0);context->Flush();
    if(key->ReleaseSync(0)!=S_OK)return 9;
    HRESULT attached=receiver.Attach(device.Get(),h,64,64,1);CloseHandle(h);
    if(FAILED(attached)||receiver.Receive(1,1,true)!=FrameResult::Copied)return 10;
    d.BindFlags=0;d.MiscFlags=0;d.Usage=D3D11_USAGE_STAGING;d.CPUAccessFlags=D3D11_CPU_ACCESS_READ;
    if(FAILED(device->CreateTexture2D(&d,nullptr,&read))||FAILED(compositor.Initialize(device.Get())))return 11;
    uih::Config config{};config.backend=uih::Backend::D3D11;config.module=nullptr;config.menuKey=0;config.unloadKey=0;config.render=RenderOwnedFixture;
    uih::Start(config);
    const auto end=std::chrono::steady_clock::now()+std::chrono::seconds(6);
    while(!matched&&std::chrono::steady_clock::now()<end){
        MSG msg;while(PeekMessageW(&msg,nullptr,0,0,PM_REMOVE)){TranslateMessage(&msg);DispatchMessageW(&msg);}
        const float blue[]={0,0,1,1};context->ClearRenderTargetView(target.Get(),blue);
        swap->Present(0,0);std::this_thread::sleep_for(std::chrono::milliseconds(10));
    }
    const bool active=uih::ActiveBackend()==uih::Backend::D3D11;
    uih::Stop();
    unsigned prior=calls;swap->Present(0,0);bool detached=calls==prior;
    std::printf("owned D3D11 Present callback count=%u active=%d composed_pixel=%d detached=%d hr=0x%08lX\n",calls,active,matched,detached,(unsigned long)drawResult);
    receiver.Reset();target.Reset();buffer.Reset();swap.Reset();DestroyWindow(w);
    return active&&matched&&detached?0:12;
}
