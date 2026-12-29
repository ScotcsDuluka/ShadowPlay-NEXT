#pragma once
#include "NextVisualFrameBroker.h"
// Build-flag-gated owned visual proof only: launches the exact bundled child,
// starts the local pipe broker, and publishes real Host-owned CEF textures.
namespace next_visual_host_proof {
static bool enabled=false,attempted=false;static osc::next_visual::FrameBroker broker;static HANDLE child=nullptr;static DWORD childPid=0;static std::thread waiter;static std::atomic<bool> finished{false};
static bool ConsumeOneShot(){wchar_t path[32768];auto n=GetModuleFileNameW(nullptr,path,32768);if(!n||n>=32768)return false;auto flag=std::filesystem::path(path).parent_path()/L"next-visual-host-proof.once";return DeleteFileW(flag.c_str())!=0;}
static bool Start(ID3D11Device* device){Microsoft::WRL::ComPtr<IDXGIDevice> dx;Microsoft::WRL::ComPtr<IDXGIAdapter> a;DXGI_ADAPTER_DESC i{};if(!device||FAILED(device->QueryInterface(IID_PPV_ARGS(&dx)))||FAILED(dx->GetAdapter(&a))||FAILED(a->GetDesc(&i)))return false;
 wchar_t path[32768];auto n=GetModuleFileNameW(nullptr,path,32768);if(!n||n>=32768)return false;auto exe=std::filesystem::path(path).parent_path()/L"Validation"/L"next_visual_host_consumer.exe";if(!std::filesystem::is_regular_file(exe))return false;
 auto args=L"\""+exe.wstring()+L"\" "+std::to_wstring(i.AdapterLuid.LowPart)+L" "+std::to_wstring(i.AdapterLuid.HighPart);STARTUPINFOW si{};si.cb=sizeof(si);PROCESS_INFORMATION pi{};if(!CreateProcessW(exe.c_str(),args.data(),nullptr,nullptr,FALSE,CREATE_NO_WINDOW,nullptr,exe.parent_path().c_str(),&si,&pi))return false;CloseHandle(pi.hThread);child=pi.hProcess;childPid=pi.dwProcessId;if(!broker.Begin(childPid)){TerminateProcess(child,90);CloseHandle(child);child=nullptr;return false;}
 try{waiter=std::thread([]{DWORD code=99;auto result=WaitForSingleObject(child,15000);if(result==WAIT_OBJECT_0)GetExitCodeProcess(child,&code);else {TerminateProcess(child,91);WaitForSingleObject(child,1000);}finished=true;Log(std::string("[next-visual-host-proof] actual CEF -> named texture -> local-load auto Present ")+(code==0?"PASS":"FAIL")+" exit="+std::to_string(code));});}catch(...){broker.Stop();TerminateProcess(child,92);CloseHandle(child);child=nullptr;return false;}return true;}
 static void Observe(ID3D11Device* d,ID3D11Texture2D* frame,bool visible){if(!enabled||finished||!d||!frame||!visible)return;if(!attempted){attempted=true;if(!Start(d)){Log("[next-visual-host-proof] start failed");return;}}if(broker.Active())broker.Publish(d,frame,true);}
 static void Stop(){broker.Stop();if(waiter.joinable())waiter.join();if(child){CloseHandle(child);child=nullptr;}}
}