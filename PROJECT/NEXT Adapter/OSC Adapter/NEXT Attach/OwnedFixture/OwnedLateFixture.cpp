#include "VisualOffer.h"
#include <d3d11.h>
#include <dxgi1_2.h>
#include <wrl/client.h>
#include <cstdio>
#include <filesystem>
#include <string>
#include <thread>
#include <chrono>
using Microsoft::WRL::ComPtr;
static LRESULT CALLBACK Proc(HWND w,UINT m,WPARAM a,LPARAM b){return DefWindowProcW(w,m,a,b);}
static int fail(int i){std::printf("FAIL stage=%d\n",i);return i;}
int wmain(){
 WNDCLASSW wc{};wc.hInstance=GetModuleHandleW(nullptr);wc.lpfnWndProc=Proc;wc.lpszClassName=L"NEXT_Visual_Auto_Fixture";if(!RegisterClassW(&wc))return fail(1);
 auto w=CreateWindowExW(WS_EX_NOACTIVATE|WS_EX_TOOLWINDOW,wc.lpszClassName,L"NEXT owned auto load fixture",WS_POPUP,0,0,64,64,nullptr,nullptr,wc.hInstance,nullptr);if(!w)return fail(2);
 DXGI_SWAP_CHAIN_DESC sd{};sd.BufferDesc.Width=64;sd.BufferDesc.Height=64;sd.BufferDesc.Format=DXGI_FORMAT_B8G8R8A8_UNORM;sd.SampleDesc.Count=1;sd.BufferUsage=DXGI_USAGE_RENDER_TARGET_OUTPUT;sd.BufferCount=1;sd.OutputWindow=w;sd.Windowed=TRUE;sd.SwapEffect=DXGI_SWAP_EFFECT_SEQUENTIAL;
 ComPtr<ID3D11Device>d;ComPtr<ID3D11DeviceContext>c;ComPtr<IDXGISwapChain>sw;if(FAILED(D3D11CreateDeviceAndSwapChain(nullptr,D3D_DRIVER_TYPE_HARDWARE,nullptr,D3D11_CREATE_DEVICE_BGRA_SUPPORT,nullptr,0,D3D11_SDK_VERSION,&sd,&sw,&d,nullptr,&c)))return fail(3);
 ComPtr<IDXGIDevice>dx;ComPtr<IDXGIAdapter>ad;DXGI_ADAPTER_DESC ai{};if(FAILED(d.As(&dx))||FAILED(dx->GetAdapter(&ad))||FAILED(ad->GetDesc(&ai)))return fail(4);
 D3D11_TEXTURE2D_DESC td{};td.Width=64;td.Height=64;td.MipLevels=1;td.ArraySize=1;td.Format=DXGI_FORMAT_B8G8R8A8_UNORM;td.SampleDesc.Count=1;td.Usage=D3D11_USAGE_DEFAULT;td.BindFlags=D3D11_BIND_SHADER_RESOURCE;td.MiscFlags=D3D11_RESOURCE_MISC_SHARED_NTHANDLE|D3D11_RESOURCE_MISC_SHARED_KEYEDMUTEX;
 ComPtr<ID3D11Texture2D>frame;ComPtr<IDXGIResource1>res;ComPtr<IDXGIKeyedMutex>key;if(FAILED(d->CreateTexture2D(&td,nullptr,&frame))||FAILED(frame.As(&res))||FAILED(frame.As(&key)))return fail(5);
 auto name=L"Local\\NEXT.Hook.Test."+std::to_wstring(GetCurrentProcessId())+L"."+std::to_wstring(GetTickCount64());HANDLE sh=nullptr;if(FAILED(res->CreateSharedHandle(nullptr,DXGI_SHARED_RESOURCE_READ,name.c_str(),&sh)))return fail(6);
 if(key->AcquireSync(0,1000)!=S_OK)return fail(7);unsigned pixel[4096];for(auto& p:pixel)p=0xff2020ffu;c->UpdateSubresource(frame.Get(),0,nullptr,pixel,64*4,0);c->Flush();if(key->ReleaseSync(0)!=S_OK)return fail(8);
 auto pipeName=L"\\\\.\\pipe\\ShadowPlayNEXT.VisualOnly.DX11."+std::to_wstring(GetCurrentProcessId());HANDLE pipe=CreateNamedPipeW(pipeName.c_str(),PIPE_ACCESS_OUTBOUND|FILE_FLAG_FIRST_PIPE_INSTANCE,PIPE_TYPE_MESSAGE|PIPE_READMODE_MESSAGE|PIPE_WAIT|PIPE_REJECT_REMOTE_CLIENTS,1,4096,4096,0,nullptr);if(pipe==INVALID_HANDLE_VALUE)return fail(9);
 wchar_t p[32768];DWORD n=GetModuleFileNameW(nullptr,p,32768);if(!n||n>=32768)return fail(10);auto dll=std::filesystem::path(std::wstring(p,n)).parent_path()/L"OSC Adapter Hook.dll";
 // This is an ordinary LoadLibrary into this test application; no explicit start call.
 std::puts("READY: owned DX11 fixture running; awaiting ATTACH"); std::fflush(stdout); char command[32]{}; if(!std::fgets(command,sizeof(command),stdin)||std::string(command)!="ATTACH\n")return fail(14); HMODULE mod=LoadLibraryExW(dll.c_str(),nullptr,LOAD_LIBRARY_SEARCH_DLL_LOAD_DIR|LOAD_LIBRARY_SEARCH_SYSTEM32);if(!mod)return fail(11);
 using Status=BOOL(WINAPI*)(NextVisualStatus*);using Stop=BOOL(WINAPI*)();auto status=reinterpret_cast<Status>(GetProcAddress(mod,"NextVisual_GetStatus"));auto stop=reinterpret_cast<Stop>(GetProcAddress(mod,"NextVisual_Stop"));if(!status||!stop)return fail(12);
 bool sent=false;std::thread server([&]{bool ok=ConnectNamedPipe(pipe,nullptr)||GetLastError()==ERROR_PIPE_CONNECTED;if(ok){NextVisualOffer t{};t.consumerPid=t.producerPid=GetCurrentProcessId();t.low=ai.AdapterLuid.LowPart;t.high=ai.AdapterLuid.HighPart;t.width=t.height=64;t.generation=t.sequence=1;t.visible=TRUE;wcscpy_s(t.sharedName,name.c_str());DWORD bytes=0;sent=WriteFile(pipe,&t,sizeof(t),&bytes,nullptr)&&bytes==sizeof(t);}});
 NextVisualStatus s{};auto deadline=std::chrono::steady_clock::now()+std::chrono::seconds(8);while(std::chrono::steady_clock::now()<deadline){sw->Present(0,0);status(&s);if(s.drawn&&s.draws)break;std::this_thread::sleep_for(std::chrono::milliseconds(10));}
 if(!s.drawn){CancelSynchronousIo(server.native_handle());DisconnectNamedPipe(pipe);}server.join();std::printf("authorized=%d started=%d drawn=%d draws=%llu status=0x%08lx sent=%d\n",s.authorized,s.started,s.drawn,s.draws,s.last,sent);bool proof=s.authorized&&s.started&&s.drawn&&s.draws&&sent;
 // Verify the actual target pixels, not just a successful callback flag.
 ComPtr<ID3D11Texture2D> back,stage;if(proof&&SUCCEEDED(sw->GetBuffer(0,IID_PPV_ARGS(&back)))){D3D11_TEXTURE2D_DESC copy{};back->GetDesc(&copy);copy.Usage=D3D11_USAGE_STAGING;copy.BindFlags=0;copy.CPUAccessFlags=D3D11_CPU_ACCESS_READ;copy.MiscFlags=0;if(SUCCEEDED(d->CreateTexture2D(&copy,nullptr,&stage))){c->CopyResource(stage.Get(),back.Get());D3D11_MAPPED_SUBRESOURCE m{};if(SUCCEEDED(c->Map(stage.Get(),0,D3D11_MAP_READ,0,&m))){unsigned value=*reinterpret_cast<unsigned*>(static_cast<unsigned char*>(m.pData)+32*m.RowPitch+32*4);std::printf("targetPixel=0x%08x expected=0xff2020ff\n",value);proof=value==0xff2020ffu;c->Unmap(stage.Get(),0);}else proof=false;}else proof=false;}else proof=false;
 bool stopped=stop()!=FALSE;status(&s);CloseHandle(pipe);CloseHandle(sh);FreeLibrary(mod);DestroyWindow(w);if(!proof||!stopped||s.started||s.drawn)return fail(13);std::puts("PASS: plain local module load -> authenticated frame offer -> actual DX11 Present pixels -> stop; no third-party process opened.");return 0;
}