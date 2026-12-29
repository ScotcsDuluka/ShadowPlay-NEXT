#pragma once
#include <windows.h>
#include <d3d11_1.h>
#include <dxgi1_2.h>
#include <wrl/client.h>
#include <cstdint>

namespace next_hook {
enum class FrameResult { Copied, Unchanged, Busy, Hidden, Invalid, DeviceError };
// Explicit, trusted producer-owned handle only; no process discovery or injection.
// Calls are serialized on the owning D3D11 render thread.
class SharedFrameReceiver {
public:
    HRESULT Attach(ID3D11Device* device, HANDLE sharedHandle, UINT width, UINT height,
                   std::uint64_t generation);
    // Caller must bind this descriptor to a trusted, authenticated producer
    // session. No enumeration of applications or resources is performed.
    HRESULT AttachNamedTrusted(ID3D11Device* device,const wchar_t* name,LUID expectedAdapter,
                               UINT width,UINT height,std::uint64_t generation);
    FrameResult Receive(std::uint64_t generation, std::uint64_t sequence, bool visible);
    void Reset() noexcept;
    ID3D11Texture2D* Texture() const noexcept { return visible_ ? local_.Get() : nullptr; }
private:
    HRESULT AttachResource(ID3D11Device*, ID3D11Texture2D*, UINT,UINT,std::uint64_t);
    Microsoft::WRL::ComPtr<ID3D11Device> device_;
    Microsoft::WRL::ComPtr<ID3D11DeviceContext> context_;
    Microsoft::WRL::ComPtr<ID3D11Texture2D> shared_, local_;
    Microsoft::WRL::ComPtr<IDXGIKeyedMutex> mutex_;
    std::uint64_t generation_ = 0, sequence_ = 0;
    bool visible_ = false;
};
}
