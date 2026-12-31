#include "NextHookRuntime.h"
#include <filesystem>
#include <cstdio>
#include <d3d11.h>
#include <dxgi1_2.h>
#include <wrl/client.h>
#include <chrono>
#include <thread>
using Microsoft::WRL::ComPtr;
static LRESULT CALLBACK Proc(HWND w,UINT m,WPARAM a,LPARAM b){return DefWindowProcW(w,m,a,b);}
int wmain(){
    wchar_t path[32768];auto len=GetModuleFileNameW(nullptr,path,32768);if(!len||len>=32768)return 1;
#if defined(NEXT_SINGLE_DLL_FIXTURE)
    auto module=std::filesystem::path(path).parent_path()/L"OSC Adapter Hook.dll";
#else
    auto module=std::filesystem::path(path).parent_path()/L"NEXT Hook D3D11 Runtime.dll";
#endif
    // Load the product DLL only within this explicitly owned test process.
    auto h=LoadLibraryExW(module.c_str(),nullptr,LOAD_LIBRARY_SEARCH_DLL_LOAD_DIR|LOAD_LIBRARY_SEARCH_SYSTEM32);if(!h)return 2;
    auto abi=reinterpret_cast<decltype(&NextHookRuntime_GetAbiVersion)>(GetProcAddress(h,"NextHookRuntime_GetAbiVersion"));
    auto init=reinterpret_cast<decltype(&NextHookRuntime_Initialize)>(GetProcAddress(h,"NextHookRuntime_Initialize"));
    auto status=reinterpret_cast<decltype(&NextHookRuntime_GetStatus)>(GetProcAddress(h,"NextHookRuntime_GetStatus"));
    auto stop=reinterpret_cast<decltype(&NextHookRuntime_Shutdown)>(GetProcAddress(h,"NextHookRuntime_Shutdown"));
    NEXT_RUNTIME_STATUS s{};
    if(!abi||!init||!status||!stop||abi()!=1||status(&s)!=S_OK||s.initialized||s.presentReady||s.processId!=GetCurrentProcessId())return 3;
    if(init(99)!=E_INVALIDARG||status(&s)!=S_OK||s.initialized)return 4;
    for(int i=0;i<3;i++){
        if(init(1)!=S_OK||init(1)!=S_FALSE||status(&s)!=S_OK||!s.initialized||s.presentReady)return 5;
        if(stop()!=S_OK||stop()!=S_FALSE||status(&s)!=S_OK||s.initialized||s.presentReady)return 6;
    }
    auto start=reinterpret_cast<decltype(&NextHookRuntime_StartPresent)>(GetProcAddress(h,"NextHookRuntime_StartPresent"));
    auto publish=reinterpret_cast<decltype(&NextHookRuntime_Publish)>(GetProcAddress(h,"NextHookRuntime_Publish"));
    auto detach=reinterpret_cast<decltype(&NextHookRuntime_StopPresent)>(GetProcAddress(h,"NextHookRuntime_StopPresent"));
    if(!start||!publish||!detach||init(1)!=S_OK||start(nullptr,nullptr,0,0,0,0)!=E_INVALIDARG)return 8;
    WNDCLASSW wc{};wc.hInstance=GetModuleHandleW(nullptr);wc.lpfnWndProc=Proc;wc.lpszClassName=L"NEXT_Runtime_Owned_Test";
    if(!RegisterClassW(&wc))return 9;
    auto w=CreateWindowExW(WS_EX_NOACTIVATE|WS_EX_TOOLWINDOW,wc.lpszClassName,L"NEXT owned runtime test",WS_POPUP,0,0,64,64,nullptr,nullptr,wc.hInstance,nullptr);if(!w)return 10;
    DXGI_SWAP_CHAIN_DESC sd{};sd.BufferDesc.Width=64;sd.BufferDesc.Height=64;sd.BufferDesc.Format=DXGI_FORMAT_B8G8R8A8_UNORM;sd.SampleDesc.Count=1;sd.BufferUsage=DXGI_USAGE_RENDER_TARGET_OUTPUT;sd.BufferCount=1;sd.OutputWindow=w;sd.Windowed=TRUE;sd.SwapEffect=DXGI_SWAP_EFFECT_DISCARD;
    ComPtr<ID3D11Device> d;ComPtr<ID3D11DeviceContext> ctx;ComPtr<IDXGISwapChain> swap;
    if(FAILED(D3D11CreateDeviceAndSwapChain(nullptr,D3D_DRIVER_TYPE_HARDWARE,nullptr,D3D11_CREATE_DEVICE_BGRA_SUPPORT,nullptr,0,D3D11_SDK_VERSION,&sd,&swap,&d,nullptr,&ctx)))return 11;
    D3D11_TEXTURE2D_DESC td{};td.Width=64;td.Height=64;td.MipLevels=1;td.ArraySize=1;td.Format=DXGI_FORMAT_B8G8R8A8_UNORM;td.SampleDesc.Count=1;td.Usage=D3D11_USAGE_DEFAULT;td.BindFlags=D3D11_BIND_SHADER_RESOURCE;td.MiscFlags=D3D11_RESOURCE_MISC_SHARED_NTHANDLE|D3D11_RESOURCE_MISC_SHARED_KEYEDMUTEX;
    ComPtr<ID3D11Texture2D> frame;ComPtr<IDXGIResource1> res;ComPtr<IDXGIKeyedMutex> key;
    if(FAILED(d->CreateTexture2D(&td,nullptr,&frame))||FAILED(frame.As(&res))||FAILED(frame.As(&key)))return 12;
    HANDLE handle=nullptr;if(FAILED(res->CreateSharedHandle(nullptr,DXGI_SHARED_RESOURCE_READ,nullptr,&handle)))return 13;
    if(key->AcquireSync(0,1000)!=S_OK)return 14;unsigned pixels[4096];for(auto& p:pixels)p=0xff2020ff;ctx->UpdateSubresource(frame.Get(),0,nullptr,pixels,64*4,0);ctx->Flush();if(key->ReleaseSync(0)!=S_OK)return 15;
    auto hr=start(swap.Get(),handle,64,64,1,1);CloseHandle(handle);if(FAILED(hr))return 16;
    if(publish(2,1,TRUE)!=E_INVALIDARG||publish(1,0,TRUE)!=E_INVALIDARG)return 17;
    auto deadline=std::chrono::steady_clock::now()+std::chrono::seconds(5);
    while(std::chrono::steady_clock::now()<deadline){swap->Present(0,0);if(status(&s)==S_OK&&s.presentReady)break;std::this_thread::sleep_for(std::chrono::milliseconds(10));}
    if(!s.presentReady)return 18;
    if(publish(1,1,FALSE)!=S_OK||status(&s)!=S_OK||s.presentReady)return 20;
    if(publish(1,2,TRUE)!=S_OK||status(&s)!=S_OK||s.presentReady)return 21;
    deadline=std::chrono::steady_clock::now()+std::chrono::seconds(3);
    while(std::chrono::steady_clock::now()<deadline){swap->Present(0,0);if(status(&s)==S_OK&&s.presentReady)break;std::this_thread::sleep_for(std::chrono::milliseconds(10));}
    if(!s.presentReady)return 22;
    if(detach()!=S_OK||status(&s)!=S_OK||s.presentReady||!s.initialized||stop()!=S_OK)return 19;
    swap->Present(0,0);DestroyWindow(w);
    if(!FreeLibrary(h))return 7;
    std::printf("PASS local module load, ABI, explicit init, 3 shutdown cycles; own Present draw and detach; no game attached.\n");return 0;
}