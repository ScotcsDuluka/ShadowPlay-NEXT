#include "NextD3D11FramePublisher.h"
#include "NextHookD3D11.h"
#include <dxgi1_2.h>
#include <cstdio>
#include <cstdlib>
#include <memory>
#include <string>
#include <vector>
#include <iostream>
using Microsoft::WRL::ComPtr;
using namespace osc::next_frame_publisher;
static void check(bool b,const char* what){if(!b){std::fprintf(stderr,"FAIL %s\n",what);std::exit(1);}}
static void device(ComPtr<ID3D11Device>& d,ComPtr<ID3D11DeviceContext>& c,const LUID* want=nullptr){
 ComPtr<IDXGIFactory1> f;check(SUCCEEDED(CreateDXGIFactory1(IID_PPV_ARGS(&f))),"factory");
 for(UINT i=0;;++i){ComPtr<IDXGIAdapter1>a;if(f->EnumAdapters1(i,&a)==DXGI_ERROR_NOT_FOUND)break;if(!a)break;
  DXGI_ADAPTER_DESC1 x{};if(FAILED(a->GetDesc1(&x))||(x.Flags&DXGI_ADAPTER_FLAG_SOFTWARE))continue;
  if(want&&(want->LowPart!=x.AdapterLuid.LowPart||want->HighPart!=x.AdapterLuid.HighPart))continue;
  if(SUCCEEDED(D3D11CreateDevice(a.Get(),D3D_DRIVER_TYPE_UNKNOWN,nullptr,D3D11_CREATE_DEVICE_BGRA_SUPPORT,nullptr,0,D3D11_SDK_VERSION,&d,nullptr,&c)))return;
 } check(false,"hardware adapter");
}
static D3D11_TEXTURE2D_DESC desc(){
 D3D11_TEXTURE2D_DESC a{};a.Width=4;a.Height=4;a.MipLevels=a.ArraySize=1;a.SampleDesc.Count=1;
 a.Format=DXGI_FORMAT_B8G8R8A8_UNORM;a.Usage=D3D11_USAGE_DEFAULT;a.BindFlags=D3D11_BIND_RENDER_TARGET|D3D11_BIND_SHADER_RESOURCE;return a;
}
static int child(wchar_t** argv){
 const auto handle=reinterpret_cast<HANDLE>(static_cast<uintptr_t>(std::wcstoull(argv[2],nullptr,10)));
 LUID luid{static_cast<DWORD>(std::wcstoul(argv[3],nullptr,10)),static_cast<LONG>(std::wcstol(argv[4],nullptr,10))};
 const auto generation=std::wcstoull(argv[5],nullptr,10), sequence=std::wcstoull(argv[6],nullptr,10);
 check(handle&&generation&&sequence,"valid cooperative ticket");
 check(SetHandleInformation(handle,HANDLE_FLAG_INHERIT,0)!=0,"disable further inheritance");
 ComPtr<ID3D11Device>d;ComPtr<ID3D11DeviceContext>c;device(d,c,&luid);
 NEXT_HOOK_D3D11_SESSION* raw=nullptr;check(SUCCEEDED(NextHookD3D11_Create(&raw)),"create consumer");
 std::unique_ptr<NEXT_HOOK_D3D11_SESSION,decltype(&NextHookD3D11_Destroy)> session(raw,&NextHookD3D11_Destroy);
 check(SUCCEEDED(NextHookD3D11_BindHandle(session.get(),d.Get(),handle,4,4,generation)),"bind inherited read-only handle");CloseHandle(handle);
 auto a=desc();ComPtr<ID3D11Texture2D> out;ComPtr<ID3D11RenderTargetView> view;
 check(SUCCEEDED(d->CreateTexture2D(&a,nullptr,&out))&&SUCCEEDED(d->CreateRenderTargetView(out.Get(),nullptr,&view)),"own target");
 const float clear[]{0,0,0,1};c->ClearRenderTargetView(view.Get(),clear);
 NEXT_HOOK_FRAME_STATUS status{};BOOL drawn=FALSE;
 check(SUCCEEDED(NextHookD3D11_Render(session.get(),c.Get(),view.Get(),4,4,generation,sequence,TRUE,&status,&drawn))&&status==NEXT_HOOK_FRAME_COPIED&&drawn,"actual Hook module renders");
 a.Usage=D3D11_USAGE_STAGING;a.BindFlags=0;a.CPUAccessFlags=D3D11_CPU_ACCESS_READ;
 ComPtr<ID3D11Texture2D> stage;check(SUCCEEDED(d->CreateTexture2D(&a,nullptr,&stage)),"stage own target");
 c->CopyResource(stage.Get(),out.Get());D3D11_MAPPED_SUBRESOURCE m{};check(SUCCEEDED(c->Map(stage.Get(),0,D3D11_MAP_READ,0,&m)),"map");
 for(UINT y=0;y<4;y++){auto row=reinterpret_cast<const unsigned*>(static_cast<const unsigned char*>(m.pData)+m.RowPitch*y);for(UINT x=0;x<4;x++)check(row[x]==0xff123400u+y*4+x,"exact pixel");}
 c->Unmap(stage.Get(),0);return 0;
}
int wmain(int argc,wchar_t** argv){
 if(argc==7&&std::wstring(argv[1])==L"--owned-child")return child(argv);
 const bool adapterSession=argc==2&&std::wstring(argv[1])==L"--adapter-session";check(argc==1||adapterSession,"parent fixture only");std::string sessionId;
 ComPtr<ID3D11Device>d;ComPtr<ID3D11DeviceContext>c;device(d,c);
 if(adapterSession){
    ComPtr<IDXGIDevice> dx;ComPtr<IDXGIAdapter> gpu;DXGI_ADAPTER_DESC ad{};
    check(SUCCEEDED(d.As(&dx))&&SUCCEEDED(dx->GetAdapter(&gpu))&&SUCCEEDED(gpu->GetDesc(&ad)),"adapter announcement");
    std::printf("{\"kind\":\"adapter\",\"low\":%lu,\"high\":%ld}\n",ad.AdapterLuid.LowPart,ad.AdapterLuid.HighPart);std::fflush(stdout);
    check(bool(std::getline(std::cin,sessionId))&&sessionId.size()==36,"adapter session handshake");
    for(size_t i=0;i<sessionId.size();i++){char ch=sessionId[i];bool dash=i==8||i==13||i==18||i==23;check(dash?ch=='-':((ch>='0'&&ch<='9')||(ch>='a'&&ch<='f')),"session id format");}
 }
 auto a=desc();std::uint32_t pixels[16]{};for(unsigned i=0;i<16;i++)pixels[i]=0xff123400u+i;
 D3D11_SUBRESOURCE_DATA initial{pixels,16,0};ComPtr<ID3D11Texture2D> src;
 check(SUCCEEDED(d->CreateTexture2D(&a,&initial,&src)),"synthetic texture");
 const std::uint64_t capability=0x484f53543132ull;check(!OwnedLaneActive()&&SUCCEEDED(BeginOwnedLane(d.Get(),capability))&&PublishOwnedLaneIfActive(src.Get(),true)==PublishResult::Copied,"actual Host owned lane");
 FrameTicket t{};check(AcquireOwnedLaneTicket(capability+1,&t)==E_ACCESSDENIED,"reject wrong capability");check(AcquireOwnedLaneTicket(capability,&t)==S_OK&&t.visible,"acquire owned ticket");HANDLE inherited=nullptr;
 if(adapterSession){std::printf("{\"kind\":\"host-offer\",\"sessionId\":\"%s\",\"generation\":%llu,\"sequence\":%llu,\"width\":%u,\"height\":%u,\"low\":%lu,\"high\":%ld,\"visible\":true}\n",sessionId.c_str(),(unsigned long long)t.generation,(unsigned long long)t.sequence,t.width,t.height,t.adapter.LowPart,t.adapter.HighPart);std::fflush(stdout);}
 check(PublishOwnedLaneIfActive(src.Get(),true)==PublishResult::Busy,"do not overwrite outstanding pixels");FrameTicket retry{};check(AcquireOwnedLaneTicket(capability,&retry)==HRESULT_FROM_WIN32(ERROR_BUSY),"single outstanding frame");check(AcknowledgeOwnedLaneTicket(capability,t.generation,t.sequence+1)==E_INVALIDARG,"reject stale acknowledgement");
 // Duplicate only within this parent, with inheritance enabled for the
 // explicit child handle list. Never open an arbitrary process.
 check(DuplicateHandle(GetCurrentProcess(),t.readHandle,GetCurrentProcess(),&inherited,0,TRUE,DUPLICATE_SAME_ACCESS)!=0,"inherit read-only handle");
 SIZE_T bytes=0;InitializeProcThreadAttributeList(nullptr,1,0,&bytes);check(bytes>0,"handle-list bytes");
 std::vector<unsigned char> buffer(bytes);auto list=reinterpret_cast<LPPROC_THREAD_ATTRIBUTE_LIST>(buffer.data());
 check(InitializeProcThreadAttributeList(list,1,0,&bytes)!=0,"handle-list init");
 check(UpdateProcThreadAttribute(list,0,PROC_THREAD_ATTRIBUTE_HANDLE_LIST,&inherited,sizeof(inherited),nullptr,nullptr)!=0,"only one inherited handle");
 wchar_t self[MAX_PATH]{};check(GetModuleFileNameW(nullptr,self,MAX_PATH)>0,"self path");
 std::wstring cmd=L"\""+std::wstring(self)+L"\" --owned-child "+std::to_wstring(reinterpret_cast<uintptr_t>(inherited))+
 L" "+std::to_wstring(t.adapter.LowPart)+L" "+std::to_wstring(t.adapter.HighPart)+L" "+std::to_wstring(t.generation)+L" "+std::to_wstring(t.sequence);
 STARTUPINFOEXW si{};si.StartupInfo.cb=sizeof(si);si.lpAttributeList=list;PROCESS_INFORMATION process{};
 BOOL ok=CreateProcessW(self,cmd.data(),nullptr,nullptr,TRUE,EXTENDED_STARTUPINFO_PRESENT|CREATE_NO_WINDOW,nullptr,nullptr,&si.StartupInfo,&process);
 DeleteProcThreadAttributeList(list);CloseHandle(inherited);CloseHandle(t.readHandle);check(ok!=0,"start test-owned child");
 CloseHandle(process.hThread);DWORD wait=WaitForSingleObject(process.hProcess,10000);
 if(wait!=WAIT_OBJECT_0)TerminateProcess(process.hProcess,1);DWORD exit=1;GetExitCodeProcess(process.hProcess,&exit);CloseHandle(process.hProcess);
 check(wait==WAIT_OBJECT_0&&exit==0,"owned child exact pixels");
 if(adapterSession){
   // These proofs are emitted only after the independently launched owned
   // consumer has successfully bound, drawn, and verified all 16 pixels.
   std::printf("{\"kind\":\"consumer-bound\",\"sessionId\":\"%s\",\"generation\":%llu,\"width\":%u,\"height\":%u,\"low\":%lu,\"high\":%ld}\n",sessionId.c_str(),(unsigned long long)t.generation,t.width,t.height,t.adapter.LowPart,t.adapter.HighPart);
   std::printf("{\"kind\":\"present-ack\",\"sessionId\":\"%s\",\"generation\":%llu,\"sequence\":%llu,\"drawn\":true}\n",sessionId.c_str(),(unsigned long long)t.generation,(unsigned long long)t.sequence);std::fflush(stdout);
 }check(AcknowledgeOwnedLaneTicket(capability+1,t.generation,t.sequence)==E_ACCESSDENIED,"reject foreign acknowledgement");check(AcknowledgeOwnedLaneTicket(capability,t.generation,t.sequence)==S_OK,"ack exact consumed frame");check(PublishOwnedLaneIfActive(src.Get(),true)==PublishResult::Copied,"next paint after ack");EndOwnedLane(capability);check(!OwnedLaneActive(),"owned lane stopped");
 std::puts("PASS actual Host Publisher -> one explicitly inherited read-only handle -> independent owned child NEXT Hook DLL -> 16 exact pixels.");return 0;
}