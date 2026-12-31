#include "SharedFrameReceiver.h"
#include <cstdio>
#include <cstdlib>
#include <string>
#include <array>
#include <cstring>
using Microsoft::WRL::ComPtr;using namespace next_hook;
static void check(bool b,const char* why){if(!b){std::fprintf(stderr,"FAIL %s\n",why);std::exit(1);}}
static void makeDevice(ComPtr<ID3D11Device>& d,ComPtr<ID3D11DeviceContext>& ctx, LUID* luid=nullptr){
 if(!luid){check(SUCCEEDED(D3D11CreateDevice(nullptr,D3D_DRIVER_TYPE_HARDWARE,nullptr,D3D11_CREATE_DEVICE_BGRA_SUPPORT,nullptr,0,D3D11_SDK_VERSION,&d,nullptr,&ctx)),"default device");return;}
 ComPtr<IDXGIFactory1> factory;check(SUCCEEDED(CreateDXGIFactory1(IID_PPV_ARGS(&factory))),"factory");
 for(UINT i=0;;++i){ComPtr<IDXGIAdapter1> a;if(factory->EnumAdapters1(i,&a)==DXGI_ERROR_NOT_FOUND)break;if(!a)break;DXGI_ADAPTER_DESC1 desc{};a->GetDesc1(&desc);if(desc.AdapterLuid.LowPart!=luid->LowPart||desc.AdapterLuid.HighPart!=luid->HighPart)continue;check(SUCCEEDED(D3D11CreateDevice(a.Get(),D3D_DRIVER_TYPE_UNKNOWN,nullptr,D3D11_CREATE_DEVICE_BGRA_SUPPORT,nullptr,0,D3D11_SDK_VERSION,&d,nullptr,&ctx)),"matching device");return;}check(false,"adapter not found");
}
int wmain(int argc,wchar_t** argv){
 if(argc==5&&std::wstring(argv[1])==L"--owned-child"){
  LUID luid{static_cast<DWORD>(std::wcstoul(argv[3],nullptr,10)),static_cast<LONG>(std::wcstol(argv[4],nullptr,10))};ComPtr<ID3D11Device>d;ComPtr<ID3D11DeviceContext>ctx;makeDevice(d,ctx,&luid);
  SharedFrameReceiver r;LUID bad=luid;bad.LowPart^=1;check(r.AttachNamedTrusted(d.Get(),argv[2],bad,4,4,1)==E_INVALIDARG,"wrong LUID rejected");
  check(SUCCEEDED(r.AttachNamedTrusted(d.Get(),argv[2],luid,4,4,1)),"named trusted attach");check(r.Receive(1,1,true)==FrameResult::Copied,"copied child");
  D3D11_TEXTURE2D_DESC desc{};r.Texture()->GetDesc(&desc);desc.BindFlags=0;desc.Usage=D3D11_USAGE_STAGING;desc.CPUAccessFlags=D3D11_CPU_ACCESS_READ;
  ComPtr<ID3D11Texture2D> stage;check(SUCCEEDED(d->CreateTexture2D(&desc,nullptr,&stage)),"staging");ctx->CopyResource(stage.Get(),r.Texture());
  D3D11_MAPPED_SUBRESOURCE m{};check(SUCCEEDED(ctx->Map(stage.Get(),0,D3D11_MAP_READ,0,&m)),"map");
  for(unsigned y=0;y<4;++y){auto row=reinterpret_cast<const unsigned*>(static_cast<const char*>(m.pData)+m.RowPitch*y);for(unsigned x=0;x<4;++x)check(row[x]==0xff123400u+y*4+x,"cross-process pixel");}
  ctx->Unmap(stage.Get(),0);r.Reset();return 0;
 }
 check(argc==1,"fixture args");ComPtr<ID3D11Device>d;ComPtr<ID3D11DeviceContext>ctx;makeDevice(d,ctx);
 ComPtr<IDXGIDevice> dx;ComPtr<IDXGIAdapter> ad;check(SUCCEEDED(d.As(&dx))&&SUCCEEDED(dx->GetAdapter(&ad)),"adapter");
 DXGI_ADAPTER_DESC ai{};ad->GetDesc(&ai);
 D3D11_TEXTURE2D_DESC desc{};desc.Width=4;desc.Height=4;desc.MipLevels=1;desc.ArraySize=1;desc.Format=DXGI_FORMAT_B8G8R8A8_UNORM;desc.SampleDesc.Count=1;desc.Usage=D3D11_USAGE_DEFAULT;desc.BindFlags=D3D11_BIND_SHADER_RESOURCE;desc.MiscFlags=D3D11_RESOURCE_MISC_SHARED_NTHANDLE|D3D11_RESOURCE_MISC_SHARED_KEYEDMUTEX;
 ComPtr<ID3D11Texture2D> tex;check(SUCCEEDED(d->CreateTexture2D(&desc,nullptr,&tex)),"texture");
 ComPtr<IDXGIResource1> res;ComPtr<IDXGIKeyedMutex> key;check(SUCCEEDED(tex.As(&res))&&SUCCEEDED(tex.As(&key)),"interfaces");
 std::wstring name=L"Local\\NEXT.Hook.Test."+std::to_wstring(GetCurrentProcessId())+L"."+std::to_wstring(GetTickCount64());
 HANDLE h=nullptr;check(SUCCEEDED(res->CreateSharedHandle(nullptr,DXGI_SHARED_RESOURCE_READ,name.c_str(),&h)),"named resource");
 check(key->AcquireSync(0,1000)==S_OK,"producer lock");std::array<unsigned,16> pixels{};for(unsigned i=0;i<16;++i)pixels[i]=0xff123400u+i;ctx->UpdateSubresource(tex.Get(),0,nullptr,pixels.data(),16,0);ctx->Flush();check(key->ReleaseSync(0)==S_OK,"producer release");
 wchar_t self[MAX_PATH]{};check(GetModuleFileNameW(nullptr,self,MAX_PATH)>0,"self path");
 std::wstring cmd=L"\""+std::wstring(self)+L"\" --owned-child \""+name+L"\" "+std::to_wstring(ai.AdapterLuid.LowPart)+L" "+std::to_wstring(ai.AdapterLuid.HighPart);
 STARTUPINFOW si{};si.cb=sizeof(si);PROCESS_INFORMATION child{};
 check(CreateProcessW(self,cmd.data(),nullptr,nullptr,FALSE,CREATE_NO_WINDOW,nullptr,nullptr,&si,&child)!=0,"start self-owned child");
 CloseHandle(child.hThread);DWORD wait=WaitForSingleObject(child.hProcess,10000);if(wait!=WAIT_OBJECT_0)TerminateProcess(child.hProcess,1);
 DWORD code=1;GetExitCodeProcess(child.hProcess,&code);CloseHandle(child.hProcess);CloseHandle(h);
 check(wait==WAIT_OBJECT_0&&code==0,"child exact pixels");
 std::puts("PASS: independently launched owned child opened read-only named D3D11 resource, rejected wrong LUID, verified 16 shared pixels.");
}
