#include "OverlaySession.h"
namespace next_hook {
void D3D11OverlaySession::Reset() noexcept {
    compositor_.reset();receiver_.Reset();generation_=0;
}
HRESULT D3D11OverlaySession::Bind(ID3D11Device* device,HANDLE trustedHandle,UINT width,UINT height,std::uint64_t generation){
    Reset();
    auto hr=receiver_.Attach(device,trustedHandle,width,height,generation);
    if(FAILED(hr))return hr;
    auto compositor=std::make_unique<OverlayCompositor>();
    hr=compositor->Initialize(device);
    if(FAILED(hr)){Reset();return hr;}
    compositor_=std::move(compositor);generation_=generation;
    return S_OK;
}
HRESULT D3D11OverlaySession::BindNamedTrusted(ID3D11Device* device,const wchar_t* name,LUID adapter,UINT width,UINT height,std::uint64_t generation){
    Reset();
    auto hr=receiver_.AttachNamedTrusted(device,name,adapter,width,height,generation);
    if(FAILED(hr))return hr;
    auto compositor=std::make_unique<OverlayCompositor>();
    hr=compositor->Initialize(device);
    if(FAILED(hr)){Reset();return hr;}
    compositor_=std::move(compositor);generation_=generation;
    return S_OK;
}
PresentResult D3D11OverlaySession::Render(ID3D11DeviceContext* immediate,ID3D11RenderTargetView* target,UINT width,UINT height,
                                          std::uint64_t generation,std::uint64_t sequence,bool visible){
    if(!compositor_||!generation_||generation!=generation_){Reset();return {FrameResult::Invalid,E_INVALIDARG,false};}
    const auto result=receiver_.Receive(generation,sequence,visible);
    if(result==FrameResult::DeviceError){Reset();return {result,E_FAIL,false};}
    if(result==FrameResult::Invalid||result==FrameResult::Hidden)return {result,S_FALSE,false};
    auto* frame=receiver_.Texture();
    if(!frame)return {result,S_FALSE,false};
    auto hr=compositor_->Draw(immediate,frame,target,width,height);
    if(FAILED(hr)){Reset();return {result,hr,false};}
    return {result,S_OK,true};
}
}
