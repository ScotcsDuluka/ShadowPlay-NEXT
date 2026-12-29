// Cooperative validation target; the actual NEXT OSC128 Host creates this child
// with a single inherited read-only frame handle. Never inspect another process.
#include "NextHookOwnedD3D11.h"
#include <wrl/client.h>
#include <dxgi1_2.h>
#include <chrono>
#include <thread>
#include <cstdlib>
#include <cstdio>
using Microsoft::WRL::ComPtr;
static LRESULT CALLBACK WindowProc(HWND w,UINT m,WPARAM a,LPARAM b){return DefWindowProcW(w,m,a,b);}
int wmain(int argc,wchar_t** argv){
    if(argc!=8||wcscmp(argv[1],L"--owned-host-frame"))return 1;
    HANDLE frame=(HANDLE)(uintptr_t)_wcstoui64(argv[2],nullptr,10);
    UINT width=wcstoul(argv[3],nullptr,10),height=wcstoul(argv[4],nullptr,10);
    uint64_t gen=_wcstoui64(argv[5],nullptr,10),seq=_wcstoui64(argv[6],nullptr,10),luid=_wcstoui64(argv[7],nullptr,10);
    if(!frame||!width||!height||uint64_t(width)*height>16777216||!gen||!seq)return 2;
    ComPtr<IDXGIFactory1> factory; if(FAILED(CreateDXGIFactory1(IID_PPV_ARGS(&factory))))return 3;
    ComPtr<IDXGIAdapter1> adapter;
    for(UINT i=0;factory->EnumAdapters1(i,&adapter)!=DXGI_ERROR_NOT_FOUND;++i){DXGI_ADAPTER_DESC1 desc{};if(FAILED(adapter->GetDesc1(&desc)))return 4;
        uint64_t id=(uint64_t(uint32_t(desc.AdapterLuid.HighPart))<<32)|desc.AdapterLuid.LowPart;if(id==luid)break;adapter.Reset();}
    if(!adapter)return 5;
    WNDCLASSW wc{};wc.hInstance=GetModuleHandleW(nullptr);wc.lpfnWndProc=WindowProc;wc.lpszClassName=L"NEXT_Owned_HostFrame_Proof";
    if(!RegisterClassW(&wc))return 6;
    HWND w=CreateWindowExW(WS_EX_NOACTIVATE|WS_EX_TOOLWINDOW,wc.lpszClassName,L"NEXT host frame validation",WS_POPUP,0,0,64,64,nullptr,nullptr,wc.hInstance,nullptr);
    if(!w)return 7;
    DXGI_SWAP_CHAIN_DESC desc{};desc.BufferDesc.Width=64;desc.BufferDesc.Height=64;desc.BufferDesc.Format=DXGI_FORMAT_B8G8R8A8_UNORM;
    desc.SampleDesc.Count=1;desc.BufferUsage=DXGI_USAGE_RENDER_TARGET_OUTPUT;desc.BufferCount=1;desc.OutputWindow=w;desc.Windowed=TRUE;desc.SwapEffect=DXGI_SWAP_EFFECT_DISCARD;
    ComPtr<ID3D11Device> device;ComPtr<ID3D11DeviceContext> context;ComPtr<IDXGISwapChain> swap;
    if(FAILED(D3D11CreateDeviceAndSwapChain(adapter.Get(),D3D_DRIVER_TYPE_UNKNOWN,nullptr,D3D11_CREATE_DEVICE_BGRA_SUPPORT,nullptr,0,D3D11_SDK_VERSION,&desc,&swap,&device,nullptr,&context)))return 8;
    ComPtr<ID3D11Texture2D> buffer;ComPtr<ID3D11RenderTargetView> target;
    if(FAILED(swap->GetBuffer(0,IID_PPV_ARGS(&buffer)))||FAILED(device->CreateRenderTargetView(buffer.Get(),nullptr,&target)))return 9;
    NEXT_HOOK_D3D11_SESSION* session=nullptr;
    if(FAILED(NextHookD3D11_Create(&session)))return 10;
    HRESULT bind=NextHookD3D11_BindHandle(session,device.Get(),frame,width,height,gen);CloseHandle(frame);
    if(FAILED(bind)){NextHookD3D11_Destroy(session);return 11;}
    if(FAILED(NextHookOwnedD3D11_Start(session,swap.Get()))){NextHookD3D11_Destroy(session);return 12;}
    HRESULT publication=NextHookOwnedD3D11_Publish(gen,seq,TRUE);NEXT_OWNED_D3D11_STATUS status{};
    auto until=std::chrono::steady_clock::now()+std::chrono::seconds(5);
    while(SUCCEEDED(publication)&&std::chrono::steady_clock::now()<until){
        MSG msg;while(PeekMessageW(&msg,nullptr,0,0,PM_REMOVE)){TranslateMessage(&msg);DispatchMessageW(&msg);}
        const float clear[]={0,0,0,1};context->ClearRenderTargetView(target.Get(),clear);swap->Present(0,0);
        if(SUCCEEDED(NextHookOwnedD3D11_Status(&status))&&status.active&&status.drawn&&status.callbackCount&&status.lastRender==S_OK)break;
        std::this_thread::sleep_for(std::chrono::milliseconds(10));
    }
    bool proven=status.active&&status.drawn&&status.callbackCount&&status.lastRender==S_OK;
    NextHookOwnedD3D11_Stop();swap->Present(0,0);NextHookD3D11_Destroy(session);DestroyWindow(w);
    // No pixel readback or file output; proof is a real draw in our swapchain.
    std::printf("owned Host frame gen=%llu seq=%llu drawn=%d callbacks=%llu\n",(unsigned long long)gen,(unsigned long long)seq,proven,(unsigned long long)status.callbackCount);
    return proven?0:13;
}