#include "NextD3D11FramePublisher.h"
#include <limits>
#include <chrono>
#include "../../OscDesktopFps.h"
#include <atomic>
#include <mutex>
using Microsoft::WRL::ComPtr;
namespace osc::next_frame_publisher {
void Publisher::Reset() noexcept {
    if(ticket_.readHandle) CloseHandle(ticket_.readHandle);
    ticket_={};
    mutex_.Reset();texture_.Reset();context_.Reset();device_.Reset();
    lastFailure_=nullptr;lastError_=S_OK;
}
HRESULT Publisher::Initialize(ID3D11Device* device) {
    Reset();
    auto fail=[this](const char* stage,HRESULT hr){lastFailure_=stage;lastError_=hr;return hr;};
    if(!device) return fail("initialize.null_device",E_INVALIDARG);
    ComPtr<IDXGIDevice> dxgi; auto hr=device->QueryInterface(IID_PPV_ARGS(&dxgi));
    if(FAILED(hr))return fail("initialize.query_dxgi_device",hr);
    ComPtr<IDXGIAdapter> adapter;hr=dxgi->GetAdapter(&adapter);if(FAILED(hr))return fail("initialize.get_adapter",hr);
    DXGI_ADAPTER_DESC info{};hr=adapter->GetDesc(&info);if(FAILED(hr))return fail("initialize.get_adapter_desc",hr);
    device_=device;device_->GetImmediateContext(&context_);
    ticket_.adapter=info.AdapterLuid;
    return context_?S_OK:fail("initialize.get_immediate_context",E_FAIL);
}
HRESULT Publisher::Reallocate(UINT width,UINT height) {
    if(!device_||!width||!height||std::uint64_t(width)*height>64ull*1024*1024/4||
       generationCounter_==std::numeric_limits<std::uint64_t>::max()){
        lastFailure_="reallocate.invalid_extent";lastError_=E_INVALIDARG;return E_INVALIDARG;
    }
    D3D11_TEXTURE2D_DESC desc{};
    desc.Width=width;desc.Height=height;desc.MipLevels=1;desc.ArraySize=1;
    desc.Format=DXGI_FORMAT_B8G8R8A8_UNORM;desc.SampleDesc.Count=1;
    desc.Usage=D3D11_USAGE_DEFAULT;desc.BindFlags=D3D11_BIND_SHADER_RESOURCE;
    desc.MiscFlags=D3D11_RESOURCE_MISC_SHARED_NTHANDLE|D3D11_RESOURCE_MISC_SHARED_KEYEDMUTEX;
    ComPtr<ID3D11Texture2D> next;HRESULT hr=device_->CreateTexture2D(&desc,nullptr,&next);
    if(FAILED(hr)){lastFailure_="reallocate.create_texture";lastError_=hr;return hr;}
    ComPtr<IDXGIKeyedMutex> lock;hr=next.As(&lock);if(FAILED(hr)){lastFailure_="reallocate.query_keyed_mutex";lastError_=hr;return hr;}
    ComPtr<IDXGIResource1> resource;hr=next.As(&resource);if(FAILED(hr)){lastFailure_="reallocate.query_dxgi_resource";lastError_=hr;return hr;}
    HANDLE handle=nullptr;
    // No public or legacy global name. Only the read access needed by the
    // explicitly authorized consumer is exported.
    wchar_t name[128]{};
    if(namedResource_ && swprintf_s(name,L"NVIDIAOSC.CEFTexture.NEXT.Visual.%lu.%llu.%llu",GetCurrentProcessId(),GetTickCount64(),generationCounter_+1)<0){
        lastFailure_="reallocate.format_name";lastError_=E_INVALIDARG;return E_INVALIDARG;
    }
    hr=resource->CreateSharedHandle(nullptr,DXGI_SHARED_RESOURCE_READ,namedResource_?name:nullptr,&handle);
    if(FAILED(hr)){lastFailure_="reallocate.create_shared_handle";lastError_=hr;return hr;}
    if(ticket_.readHandle)CloseHandle(ticket_.readHandle);
    texture_=next;mutex_=lock;
    ticket_.readHandle=handle;ticket_.width=width;ticket_.height=height;
    wcscpy_s(ticket_.resourceName,name);
    ticket_.generation=++generationCounter_;ticket_.sequence=0;ticket_.visible=false;
    lastFailure_=nullptr;lastError_=S_OK;
    return S_OK;
}
PublishResult Publisher::Publish(ID3D11Texture2D* source) {
    if(!source||!device_||!context_){
        Hide();lastFailure_="publish.missing_source_or_device";lastError_=E_INVALIDARG;return PublishResult::Invalid;
    }
    ComPtr<ID3D11Device> origin;source->GetDevice(&origin);
    D3D11_TEXTURE2D_DESC desc{};source->GetDesc(&desc);
    if(origin.Get()!=device_.Get()){
        Hide();lastFailure_="publish.source_device_mismatch";lastError_=E_INVALIDARG;return PublishResult::Invalid;
    }
    if(desc.ArraySize!=1||desc.MipLevels!=1||desc.SampleDesc.Count!=1||
       !desc.Width||!desc.Height||std::uint64_t(desc.Width)*desc.Height>64ull*1024*1024/4||
       (desc.Format!=DXGI_FORMAT_B8G8R8A8_UNORM&&desc.Format!=DXGI_FORMAT_B8G8R8A8_TYPELESS)){
        Hide();lastFailure_="publish.unsupported_texture_desc";lastError_=E_INVALIDARG;return PublishResult::Invalid;
    }
    if(!texture_||ticket_.width!=desc.Width||ticket_.height!=desc.Height){
        Hide();
        const HRESULT hr=Reallocate(desc.Width,desc.Height);
        if(FAILED(hr)){const char* failure=lastFailure_;Reset();lastFailure_=failure;lastError_=hr;return PublishResult::DeviceError;}
    }
    if(ticket_.sequence==std::numeric_limits<std::uint64_t>::max()){
        const HRESULT hr=Reallocate(desc.Width,desc.Height);
        if(FAILED(hr)){const char* failure=lastFailure_;Reset();lastFailure_=failure;lastError_=hr;return PublishResult::DeviceError;}
    }
    const HRESULT acquire=mutex_->AcquireSync(0,0);
    if(acquire==WAIT_TIMEOUT){lastFailure_="publish.keyed_mutex_busy";lastError_=acquire;return PublishResult::Busy;}
    if(acquire!=S_OK){Reset();lastFailure_="publish.acquire_keyed_mutex";lastError_=acquire;return PublishResult::DeviceError;}
    // CEF input must be consumed within the accelerated paint callback,
    // or passed by the Host as its own durable texture. No staging/readback.
    context_->CopyResource(texture_.Get(),source);
    context_->Flush();
    const HRESULT release=mutex_->ReleaseSync(0);
    const HRESULT removed=device_->GetDeviceRemovedReason();
    if(release!=S_OK||FAILED(removed)){
        Reset();
        lastFailure_=release!=S_OK?"publish.release_keyed_mutex":"publish.device_removed";
        lastError_=release!=S_OK?release:removed;
        return PublishResult::DeviceError;
    }
    ++ticket_.sequence;ticket_.visible=true;
    lastFailure_=nullptr;lastError_=S_OK;
    return PublishResult::Copied;
}

namespace {
std::mutex laneMutex;
std::atomic<bool> laneActive{false};
std::uint64_t laneCapability=0,lanePendingGeneration=0,lanePendingSequence=0;
Publisher lanePublisher;
int laneFps=60;osc::DesktopFpsLimiter lanePacer;
std::uint64_t NowUs(){return static_cast<std::uint64_t>(std::chrono::duration_cast<std::chrono::microseconds>(std::chrono::steady_clock::now().time_since_epoch()).count());}
}
HRESULT BeginOwnedLane(ID3D11Device* device,std::uint64_t capability) {
    if(!device||!capability)return E_INVALIDARG;
    std::lock_guard<std::mutex> lock(laneMutex);
    if(laneActive.load(std::memory_order_acquire))return HRESULT_FROM_WIN32(ERROR_BUSY);
    const auto hr=lanePublisher.Initialize(device);
    if(FAILED(hr))return hr;
    laneCapability=capability;lanePendingGeneration=lanePendingSequence=0;lanePacer=osc::DesktopFpsLimiter{};laneActive.store(true,std::memory_order_release);return S_OK;
}
bool OwnedLaneActive() noexcept {return laneActive.load(std::memory_order_acquire);}
void SetOwnedLaneFpsLimit(int fps){if(!osc::IsValidHookFps(fps))return;std::lock_guard<std::mutex> lock(laneMutex);laneFps=fps;lanePacer=osc::DesktopFpsLimiter{};}
PublishResult PublishOwnedLaneIfActive(ID3D11Texture2D* source,bool visible){
    if(!OwnedLaneActive())return PublishResult::Invalid;
    std::lock_guard<std::mutex> lock(laneMutex);
    if(!OwnedLaneActive())return PublishResult::Invalid;
    if(!visible){lanePublisher.Hide();lanePacer=osc::DesktopFpsLimiter{};return PublishResult::Invalid;}
    // Never overwrite the pixels referred to by an outstanding consumer ticket.
    if(lanePendingSequence)return PublishResult::Busy;
    const auto now=NowUs();
    const auto tolerance=static_cast<std::uint64_t>(1000000/(laneFps*10));
    if(lanePacer.RemainingUs(now)>tolerance)return PublishResult::RateLimited;
    auto result=lanePublisher.Publish(source);
    if(result==PublishResult::Copied)lanePacer.MarkPresented(now,laneFps);
    if(result==PublishResult::DeviceError){lanePublisher.Reset();laneCapability=lanePendingGeneration=lanePendingSequence=0;laneActive.store(false,std::memory_order_release);}
    return result;
}
HRESULT AcquireOwnedLaneTicket(std::uint64_t capability,FrameTicket* result){
    if(!result)return E_POINTER;
    *result={};
    std::lock_guard<std::mutex> lock(laneMutex);
    if(!OwnedLaneActive()||!capability||capability!=laneCapability)return E_ACCESSDENIED;
    auto ticket=lanePublisher.Snapshot();
    if(!ticket.readHandle)return S_FALSE;
    if(!ticket.visible){ticket.readHandle=nullptr;*result=ticket;return S_OK;}
    if(lanePendingSequence)return HRESULT_FROM_WIN32(ERROR_BUSY);
    HANDLE owned=nullptr;
    if(!DuplicateHandle(GetCurrentProcess(),ticket.readHandle,GetCurrentProcess(),&owned,0,FALSE,DUPLICATE_SAME_ACCESS))return HRESULT_FROM_WIN32(GetLastError());
    ticket.readHandle=owned;lanePendingGeneration=ticket.generation;lanePendingSequence=ticket.sequence;*result=ticket;return S_OK;
}
HRESULT AcknowledgeOwnedLaneTicket(std::uint64_t capability,std::uint64_t generation,std::uint64_t sequence){
    std::lock_guard<std::mutex> lock(laneMutex);
    if(!OwnedLaneActive()||!capability||capability!=laneCapability)return E_ACCESSDENIED;
    if(!sequence||generation!=lanePendingGeneration||sequence!=lanePendingSequence)return E_INVALIDARG;
    lanePendingGeneration=lanePendingSequence=0;return S_OK;
}
void EndOwnedLane(std::uint64_t capability){
    std::lock_guard<std::mutex> lock(laneMutex);
    if(!capability||capability!=laneCapability)return;
    laneActive.store(false,std::memory_order_release);laneCapability=lanePendingGeneration=lanePendingSequence=0;lanePublisher.Reset();
}
void StopOwnedLaneForHostShutdown(){
    std::lock_guard<std::mutex> lock(laneMutex);
    laneActive.store(false,std::memory_order_release);laneCapability=lanePendingGeneration=lanePendingSequence=0;lanePublisher.Reset();
}
}