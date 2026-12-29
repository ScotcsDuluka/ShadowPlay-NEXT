#pragma once
// Included by actual Host only in opt-in validation builds. The consumer is
// a bundled owned test application, never a game or a caller-selected target.
namespace next_host_proof {
using namespace osc::next_frame_publisher;
static bool enabled=false,attempted=false;
static std::thread worker;
static constexpr uint64_t capability=0x4e45585450524f46ull;
// Used only for a developer-authorized, one-shot runtime test of this opt-in build.
static bool ConsumeOneShot(){
    wchar_t path[32768];auto len=GetModuleFileNameW(nullptr,path,32768);if(!len||len>=32768)return false;
    const auto flag=std::filesystem::path(path).parent_path()/L"next-owned-host-proof.once";
    return DeleteFileW(flag.c_str())!=0;
}
static bool Launch(FrameTicket ticket){
    struct LocalHandle {HANDLE v=nullptr;~LocalHandle(){if(v)CloseHandle(v);}} source{ticket.readHandle}, inherited;
    if(!DuplicateHandle(GetCurrentProcess(),source.v,GetCurrentProcess(),&inherited.v,0,TRUE,DUPLICATE_SAME_ACCESS))return false;
    wchar_t path[32768];auto len=GetModuleFileNameW(nullptr,path,32768);if(!len||len>=32768)return false;
    auto exe=std::filesystem::path(path).parent_path()/L"Validation"/L"next_host_live_consumer.exe";
    if(!std::filesystem::is_regular_file(exe))return false;
    SIZE_T bytes=0;InitializeProcThreadAttributeList(nullptr,1,0,&bytes);
    std::vector<unsigned char> storage(bytes);auto attrs=reinterpret_cast<LPPROC_THREAD_ATTRIBUTE_LIST>(storage.data());
    if(!InitializeProcThreadAttributeList(attrs,1,0,&bytes))return false;
    struct AttrGuard {LPPROC_THREAD_ATTRIBUTE_LIST value;~AttrGuard(){DeleteProcThreadAttributeList(value);}} guard{attrs};
    HANDLE handles[]={inherited.v};if(!UpdateProcThreadAttribute(attrs,0,PROC_THREAD_ATTRIBUTE_HANDLE_LIST,handles,sizeof(handles),nullptr,nullptr))return false;
    auto luid=(uint64_t(uint32_t(ticket.adapter.HighPart))<<32)|ticket.adapter.LowPart;
    auto args=L"\""+exe.wstring()+L"\" --owned-host-frame "+std::to_wstring((uintptr_t)inherited.v)+L" "+std::to_wstring(ticket.width)+L" "+std::to_wstring(ticket.height)+L" "+std::to_wstring(ticket.generation)+L" "+std::to_wstring(ticket.sequence)+L" "+std::to_wstring(luid);
    STARTUPINFOEXW si{};si.StartupInfo.cb=sizeof(si);si.lpAttributeList=attrs;PROCESS_INFORMATION pi{};
    if(!CreateProcessW(exe.c_str(),args.data(),nullptr,nullptr,TRUE,EXTENDED_STARTUPINFO_PRESENT|CREATE_NO_WINDOW,nullptr,exe.parent_path().c_str(),&si.StartupInfo,&pi))return false;
    LocalHandle process{pi.hProcess}, thread{pi.hThread};
    auto wait=WaitForSingleObject(process.v,8000);if(wait!=WAIT_OBJECT_0){TerminateProcess(process.v,90);WaitForSingleObject(process.v,1000);return false;}
    DWORD exit=1;return GetExitCodeProcess(process.v,&exit)&&exit==0;
}
static void Observe(ID3D11Device* device,ID3D11Texture2D* frame,bool valid){
    if(!enabled||attempted||!device||!frame||!valid)return;
    attempted=true;
    if(FAILED(BeginOwnedLane(device,capability))){Log("[next-owned-host-proof] begin failed");return;}
    auto copied=PublishOwnedLaneIfActive(frame,true);FrameTicket ticket{};
    if(copied!=PublishResult::Copied||AcquireOwnedLaneTicket(capability,&ticket)!=S_OK||!ticket.readHandle){EndOwnedLane(capability);Log("[next-owned-host-proof] frame publication failed");return;}
    try{worker=std::thread([ticket]{bool rendered=false;try{rendered=Launch(ticket);}catch(...){ }
        const auto ack=rendered?AcknowledgeOwnedLaneTicket(capability,ticket.generation,ticket.sequence):E_FAIL;
        EndOwnedLane(capability);Log(std::string("[next-owned-host-proof] actual CEF frame gen=")+std::to_string(ticket.generation)+" seq="+std::to_string(ticket.sequence)+" width="+std::to_string(ticket.width)+" height="+std::to_string(ticket.height)+" ownedHookDraw="+(rendered&&ack==S_OK?"1":"0"));});}
    catch(...){CloseHandle(ticket.readHandle);EndOwnedLane(capability);Log("[next-owned-host-proof] worker launch failed");}
}
static void Stop(){if(worker.joinable())worker.join();}
}