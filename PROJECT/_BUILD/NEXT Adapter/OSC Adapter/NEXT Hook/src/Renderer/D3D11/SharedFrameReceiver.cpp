#include "SharedFrameReceiver.h"
#include <string_view>
using Microsoft::WRL::ComPtr;
namespace next_hook {
void SharedFrameReceiver::Reset() noexcept {
    visible_ = false; sequence_ = generation_ = 0;
    mutex_.Reset(); local_.Reset(); shared_.Reset(); context_.Reset(); device_.Reset();
}
HRESULT SharedFrameReceiver::Attach(ID3D11Device* device, HANDLE handle, UINT w, UINT h,
                                    std::uint64_t generation) {
    Reset();
    if (!device || !handle || !generation || !w || !h ||
        std::uint64_t(w) * h > 64ull * 1024 * 1024 / 4) return E_INVALIDARG;
    ComPtr<ID3D11Device1> device1;
    HRESULT hr = device->QueryInterface(IID_PPV_ARGS(&device1));
    if (FAILED(hr)) return hr;
    ComPtr<ID3D11Texture2D> shared;
    hr = device1->OpenSharedResource1(handle, IID_PPV_ARGS(&shared));
    if (FAILED(hr)) return hr;
    return AttachResource(device,shared.Get(),w,h,generation);
}
HRESULT SharedFrameReceiver::AttachNamedTrusted(ID3D11Device* device,const wchar_t* name,LUID expectedAdapter,
                                                UINT w,UINT h,std::uint64_t generation) {
    Reset();
    if(!device||!name||!generation||!w||!h||std::uint64_t(w)*h>64ull*1024*1024/4)return E_INVALIDARG;
    const std::wstring_view resource(name);
    if(resource.empty()||resource.size()>200||
       (resource.rfind(L"NVIDIAOSC.CEFTexture.",0)!=0&&resource.rfind(L"Local\\NEXT.Hook.Test.",0)!=0))return E_INVALIDARG;
    ComPtr<IDXGIDevice> dxgi;HRESULT hr=device->QueryInterface(IID_PPV_ARGS(&dxgi));if(FAILED(hr))return hr;
    ComPtr<IDXGIAdapter> adapter;hr=dxgi->GetAdapter(&adapter);if(FAILED(hr))return hr;
    DXGI_ADAPTER_DESC ad{};hr=adapter->GetDesc(&ad);if(FAILED(hr))return hr;
    if(ad.AdapterLuid.LowPart!=expectedAdapter.LowPart||ad.AdapterLuid.HighPart!=expectedAdapter.HighPart)return E_INVALIDARG;
    ComPtr<ID3D11Device1> device1;hr=device->QueryInterface(IID_PPV_ARGS(&device1));if(FAILED(hr))return hr;
    ComPtr<ID3D11Texture2D> shared;hr=device1->OpenSharedResourceByName(name,DXGI_SHARED_RESOURCE_READ,IID_PPV_ARGS(&shared));if(FAILED(hr))return hr;
    return AttachResource(device,shared.Get(),w,h,generation);
}
HRESULT SharedFrameReceiver::AttachResource(ID3D11Device* device,ID3D11Texture2D* shared,UINT w,UINT h,std::uint64_t generation){
    D3D11_TEXTURE2D_DESC desc{};
    shared->GetDesc(&desc);
    constexpr UINT required = D3D11_RESOURCE_MISC_SHARED_NTHANDLE |
                              D3D11_RESOURCE_MISC_SHARED_KEYEDMUTEX;
    if (desc.Width != w || desc.Height != h || desc.ArraySize != 1 ||
        desc.MipLevels != 1 || desc.SampleDesc.Count != 1 ||
        desc.Format != DXGI_FORMAT_B8G8R8A8_UNORM ||
        (desc.MiscFlags & required) != required) return E_INVALIDARG;
    ComPtr<IDXGIKeyedMutex> mutex;
    HRESULT hr = shared->QueryInterface(IID_PPV_ARGS(&mutex));
    if (FAILED(hr)) return hr;
    desc.MiscFlags = 0; desc.CPUAccessFlags = 0;
    desc.Usage = D3D11_USAGE_DEFAULT; desc.BindFlags = D3D11_BIND_SHADER_RESOURCE;
    ComPtr<ID3D11Texture2D> local;
    hr = device->CreateTexture2D(&desc, nullptr, &local);
    if (FAILED(hr)) return hr;
    device_ = device; device_->GetImmediateContext(&context_);
    shared_ = shared; local_ = local; mutex_ = mutex; generation_ = generation;
    return S_OK;
}
FrameResult SharedFrameReceiver::Receive(std::uint64_t generation, std::uint64_t sequence,
                                         bool visible) {
    if (!generation_ || generation != generation_) { visible_ = false; return FrameResult::Invalid; }
    if (!visible || !sequence) { visible_ = false; return FrameResult::Hidden; }
    if (sequence < sequence_) { visible_ = false; return FrameResult::Invalid; }
    if (sequence == sequence_) { visible_ = sequence_ != 0; return FrameResult::Unchanged; }
    const HRESULT acquire = mutex_->AcquireSync(0, 0);
    if (acquire == WAIT_TIMEOUT) return FrameResult::Busy;
    if (acquire != S_OK) { Reset(); return FrameResult::DeviceError; }
    context_->CopyResource(local_.Get(), shared_.Get());
    // Submit the copy before releasing the producer's key.
    context_->Flush();
    if (mutex_->ReleaseSync(0) != S_OK || FAILED(device_->GetDeviceRemovedReason())) {
        Reset(); return FrameResult::DeviceError;
    }
    sequence_ = sequence; visible_ = true;
    return FrameResult::Copied;
}
}
