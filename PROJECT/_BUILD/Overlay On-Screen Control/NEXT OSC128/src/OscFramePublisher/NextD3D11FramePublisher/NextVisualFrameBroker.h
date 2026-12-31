#pragma once
#include "NextD3D11FramePublisher.h"
#include "../../../../../NEXT Adapter/OSC Adapter/NEXT Hook/AutoStart/VisualOffer.h"
#include <atomic>
#include <mutex>
#include <thread>
#include <string>
namespace osc::next_visual {
// Explicit authenticated local consumer only. No discovery, remote loading,
// capture, process memory access or blocking writes on the CEF paint lane.
class FrameBroker final {
public:
    ~FrameBroker(){Stop();}
    FrameBroker()=default;
    FrameBroker(const FrameBroker&)=delete;
    bool Begin(DWORD ownedConsumerPid){
        if(!ownedConsumerPid||active_||worker_.joinable())return false;
        stop_=CreateEventW(nullptr,TRUE,FALSE,nullptr);wake_=CreateEventW(nullptr,FALSE,FALSE,nullptr);
        if(!stop_||!wake_){Stop();return false;}
        pid_=ownedConsumerPid;name_=L"\\\\.\\pipe\\ShadowPlayNEXT.VisualOnly.DX11."+std::to_wstring(pid_);
        pipe_=CreateNamedPipeW(name_.c_str(),PIPE_ACCESS_OUTBOUND|FILE_FLAG_OVERLAPPED|FILE_FLAG_FIRST_PIPE_INSTANCE,PIPE_TYPE_MESSAGE|PIPE_READMODE_MESSAGE|PIPE_WAIT|PIPE_REJECT_REMOTE_CLIENTS,1,4096,4096,0,nullptr);
        if(pipe_==INVALID_HANDLE_VALUE){Stop();return false;}
        publisher_.EnableNamedResource();lastFailureCode_=0;offerLogged_=false;deliveredLogged_=false;active_=true;
        try{worker_=std::thread([this]{Run();});}catch(...){Stop();return false;}
        return true;
    }
    bool Active()const noexcept{return active_.load();}
    bool Delivered()const noexcept{return delivered_.load();}
    bool Drawn()const noexcept{return drawEvent_&&WaitForSingleObject(drawEvent_,0)==WAIT_OBJECT_0;}
    // GPU lane only; immediate-context work is unchanged and never waits on IPC.
    bool Publish(ID3D11Device* device,ID3D11Texture2D* frame,bool visible){
        if(!active_)return Fail(1,"broker.inactive",E_FAIL);
        if(!device)return Fail(2,"publish.null_device",E_POINTER);
        if(device!=device_.Get()){
            const HRESULT hr=publisher_.Initialize(device);
            if(FAILED(hr))return Fail(3,publisher_.LastFailure()?publisher_.LastFailure():"publisher.initialize",hr);
            device_=device;
        }
        if(visible&&frame){
            const auto result=publisher_.Publish(frame);
            if(result!=osc::next_frame_publisher::PublishResult::Copied){
                const int code=10+static_cast<int>(result);
                return Fail(code,publisher_.LastFailure()?publisher_.LastFailure():"publisher.copy",publisher_.LastError());
            }
        }else publisher_.Hide();
        auto t=publisher_.Snapshot();
        if(!t.readHandle)return Fail(20,"snapshot.missing_shared_handle",E_HANDLE);
        if(!t.sequence)return Fail(21,"snapshot.empty_sequence",E_PENDING);
        if(!t.resourceName[0])return Fail(22,"snapshot.empty_resource_name",E_INVALIDARG);
        if(ackGeneration_!=t.generation){
            if(drawEvent_)CloseHandle(drawEvent_);drawEvent_=nullptr;
            const auto name=L"Local\\"+std::wstring(t.resourceName)+L".DrawAck";
            SetLastError(ERROR_SUCCESS);
            auto event=CreateEventW(nullptr,TRUE,FALSE,name.c_str());
            const DWORD error=GetLastError();
            if(!event)return Fail(23,"draw_event.create",HRESULT_FROM_WIN32(error));
            if(error==ERROR_ALREADY_EXISTS){CloseHandle(event);return Fail(24,"draw_event.already_exists",HRESULT_FROM_WIN32(error));}
            drawEvent_=event;ackGeneration_=t.generation;
        }
        NextVisualOffer next{};next.consumerPid=pid_;next.producerPid=GetCurrentProcessId();next.low=t.adapter.LowPart;next.high=t.adapter.HighPart;next.width=t.width;next.height=t.height;next.generation=t.generation;next.sequence=t.sequence;next.visible=t.visible?TRUE:FALSE;wcscpy_s(next.sharedName,t.resourceName);
        {std::lock_guard<std::mutex> lock(gate_);latest_=next;hasOffer_=true;}
        if(!SetEvent(wake_))return Fail(25,"pipe.wake",HRESULT_FROM_WIN32(GetLastError()));
        lastFailureCode_=0;
        if(!offerLogged_){offerLogged_=true;Log("[next-visual-broker] first offer queued generation="+std::to_string(t.generation)+" sequence="+std::to_string(t.sequence)+" dimensions="+std::to_string(t.width)+"x"+std::to_string(t.height));}
        return true;
    }
    void Stop() noexcept{
        active_=false;if(stop_)SetEvent(stop_);if(worker_.joinable())worker_.join();
        if(pipe_!=INVALID_HANDLE_VALUE){DisconnectNamedPipe(pipe_);CloseHandle(pipe_);pipe_=INVALID_HANDLE_VALUE;}
        if(stop_)CloseHandle(stop_);if(wake_)CloseHandle(wake_);stop_=wake_=nullptr;
        publisher_.Reset();device_.Reset();pid_=0;hasOffer_=false;if(drawEvent_)CloseHandle(drawEvent_);drawEvent_=nullptr;ackGeneration_=0;
    }
private:
    bool Fail(int code,const char* stage,HRESULT hr){
        if(lastFailureCode_!=code){
            lastFailureCode_=code;
            char value[16]{};sprintf_s(value,"0x%08lX",static_cast<unsigned long>(hr));
            Log(std::string("[next-visual-broker] publish failed stage=")+stage+" hr="+value);
        }
        return false;
    }
    bool Complete(OVERLAPPED& ov,DWORD& bytes){HANDLE events[]={stop_,ov.hEvent};if(WaitForMultipleObjects(2,events,FALSE,INFINITE)!=WAIT_OBJECT_0+1){CancelIoEx(pipe_,&ov);GetOverlappedResult(pipe_,&ov,&bytes,TRUE);return false;}return GetOverlappedResult(pipe_,&ov,&bytes,FALSE)!=FALSE;}
    void Run(){
        HANDLE event=CreateEventW(nullptr,TRUE,FALSE,nullptr);
        if(!event){Log("[next-visual-broker] pipe worker event creation failed error="+std::to_string(GetLastError()));active_=false;return;}
        OVERLAPPED ov{};ov.hEvent=event;DWORD n=0;
        BOOL connected=ConnectNamedPipe(pipe_,&ov);
        if(!connected){
            const auto err=GetLastError();
            if(err==ERROR_PIPE_CONNECTED)connected=TRUE;
            else if(err==ERROR_IO_PENDING)connected=Complete(ov,n);
            else Log("[next-visual-broker] pipe connect failed error="+std::to_string(err));
        }
        ULONG client=0;
        if(connected&&GetNamedPipeClientProcessId(pipe_,&client)&&client==pid_){
            Log("[next-visual-broker] authenticated pipe client connected pid="+std::to_string(client));
            // Any new frame overwrites the previous unsent ticket; no queue growth.
            while(WaitForSingleObject(stop_,0)!=WAIT_OBJECT_0){
                NextVisualOffer offer{};bool has=false;{std::lock_guard<std::mutex> lock(gate_);has=hasOffer_;if(has){offer=latest_;hasOffer_=false;}}
                if(!has){HANDLE events[]={stop_,wake_};if(WaitForMultipleObjects(2,events,FALSE,INFINITE)!=WAIT_OBJECT_0+1)break;continue;}
                ov={};ov.hEvent=event;ResetEvent(event);n=0;BOOL ok=WriteFile(pipe_,&offer,sizeof(offer),&n,&ov);
                if(!ok&&GetLastError()==ERROR_IO_PENDING)ok=Complete(ov,n);
                if(!ok||n!=sizeof(offer)){Log("[next-visual-broker] offer write failed error="+std::to_string(GetLastError())+" bytes="+std::to_string(n));break;}
                delivered_=true;
                if(!deliveredLogged_){deliveredLogged_=true;Log("[next-visual-broker] first offer delivered generation="+std::to_string(offer.generation)+" sequence="+std::to_string(offer.sequence));}
            }
        }else if(connected){
            Log("[next-visual-broker] pipe client rejected pid="+std::to_string(client)+" expected="+std::to_string(pid_));
        }
        active_=false;CloseHandle(event);DisconnectNamedPipe(pipe_);
        Log("[next-visual-broker] pipe worker stopped");
    }
    osc::next_frame_publisher::Publisher publisher_;Microsoft::WRL::ComPtr<ID3D11Device> device_;
    std::atomic<bool> active_{false},delivered_{false};HANDLE stop_=nullptr,wake_=nullptr,pipe_=INVALID_HANDLE_VALUE;DWORD pid_=0;HANDLE drawEvent_=nullptr;uint64_t ackGeneration_=0;std::wstring name_;std::thread worker_;std::mutex gate_;bool hasOffer_=false;NextVisualOffer latest_{};int lastFailureCode_=0;bool offerLogged_=false,deliveredLogged_=false;
};
}