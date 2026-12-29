#pragma once
#include "SharedFrameReceiver.h"
#include "OverlayCompositor.h"
#include <memory>
namespace next_hook {
// Explicitly supplied local renderer and producer-owned texture. No process
// discovery, interception installation, or input hooks live in this session.
struct PresentResult {FrameResult frame; HRESULT renderStatus; bool drawn;};
class D3D11OverlaySession final {
public:
    HRESULT Bind(ID3D11Device* device,HANDLE trustedHandle,UINT width,UINT height,std::uint64_t generation);
    HRESULT BindNamedTrusted(ID3D11Device* device,const wchar_t* name,LUID adapter,UINT width,UINT height,std::uint64_t generation);
    PresentResult Render(ID3D11DeviceContext* immediate,ID3D11RenderTargetView* target,UINT width,UINT height,
                         std::uint64_t generation,std::uint64_t sequence,bool visible);
    void Reset() noexcept;
    bool HasFrame() const noexcept {return receiver_.Texture()!=nullptr;}
private:
    SharedFrameReceiver receiver_;
    std::unique_ptr<OverlayCompositor> compositor_;
    std::uint64_t generation_=0;
};
}
