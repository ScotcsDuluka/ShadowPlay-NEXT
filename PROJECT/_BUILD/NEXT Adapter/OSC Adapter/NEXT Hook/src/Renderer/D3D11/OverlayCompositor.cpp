#include "OverlayCompositor.h"
#include <d3dcompiler.h>
#include <cstring>
using Microsoft::WRL::ComPtr;
namespace next_hook {
HRESULT OverlayCompositor::Initialize(ID3D11Device* device){
 if(!device)return E_INVALIDARG;
 device_=device;
 const char* shader=R"(
 struct V {float4 pos:SV_Position;float2 uv:TEXCOORD0;};
 V VS(uint id:SV_VertexID){V o;o.uv=float2((id<<1)&2,id&2);o.pos=float4(o.uv*float2(2,-2)+float2(-1,1),0,1);return o;}
 Texture2D frame:register(t0);SamplerState s:register(s0);
 float4 PS(V v):SV_Target{return frame.Sample(s,v.uv);}
 )";
 ComPtr<ID3DBlob> vs,ps;
 HRESULT hr=D3DCompile(shader,std::strlen(shader),nullptr,nullptr,nullptr,"VS","vs_4_0",D3DCOMPILE_OPTIMIZATION_LEVEL3,0,&vs,nullptr);if(FAILED(hr))return hr;
 hr=D3DCompile(shader,std::strlen(shader),nullptr,nullptr,nullptr,"PS","ps_4_0",D3DCOMPILE_OPTIMIZATION_LEVEL3,0,&ps,nullptr);if(FAILED(hr))return hr;
 hr=device->CreateVertexShader(vs->GetBufferPointer(),vs->GetBufferSize(),nullptr,&vertex_);if(FAILED(hr))return hr;
 hr=device->CreatePixelShader(ps->GetBufferPointer(),ps->GetBufferSize(),nullptr,&pixel_);if(FAILED(hr))return hr;
 D3D11_SAMPLER_DESC samp{};samp.Filter=D3D11_FILTER_MIN_MAG_MIP_LINEAR;samp.AddressU=samp.AddressV=samp.AddressW=D3D11_TEXTURE_ADDRESS_CLAMP;samp.ComparisonFunc=D3D11_COMPARISON_NEVER;samp.MaxLOD=D3D11_FLOAT32_MAX;
 hr=device->CreateSamplerState(&samp,&sampler_);if(FAILED(hr))return hr;
 D3D11_BLEND_DESC b{};auto& r=b.RenderTarget[0];r.BlendEnable=TRUE;r.SrcBlend=D3D11_BLEND_ONE;r.DestBlend=D3D11_BLEND_INV_SRC_ALPHA;r.BlendOp=D3D11_BLEND_OP_ADD;r.SrcBlendAlpha=D3D11_BLEND_ONE;r.DestBlendAlpha=D3D11_BLEND_INV_SRC_ALPHA;r.BlendOpAlpha=D3D11_BLEND_OP_ADD;r.RenderTargetWriteMask=D3D11_COLOR_WRITE_ENABLE_ALL;
 hr=device->CreateBlendState(&b,&blend_);if(FAILED(hr))return hr;
 D3D11_RASTERIZER_DESC raster{};raster.FillMode=D3D11_FILL_SOLID;raster.CullMode=D3D11_CULL_NONE;raster.DepthClipEnable=TRUE;
 hr=device->CreateRasterizerState(&raster,&raster_);if(FAILED(hr))return hr;
 D3D11_DEPTH_STENCIL_DESC depth{};depth.DepthEnable=FALSE;depth.DepthWriteMask=D3D11_DEPTH_WRITE_MASK_ZERO;depth.DepthFunc=D3D11_COMPARISON_ALWAYS;
 hr=device->CreateDepthStencilState(&depth,&depth_);if(FAILED(hr))return hr;
 return device->CreateDeferredContext(0,&deferred_);
}
HRESULT OverlayCompositor::Draw(ID3D11DeviceContext* immediate,ID3D11Texture2D* frame,ID3D11RenderTargetView* target,UINT w,UINT h){
 if(!immediate||!frame||!target||!w||!h||!deferred_||immediate->GetType()!=D3D11_DEVICE_CONTEXT_IMMEDIATE)return E_INVALIDARG;
 ComPtr<ID3D11Device> id,fd,td;immediate->GetDevice(&id);frame->GetDevice(&fd);target->GetDevice(&td);
 if(id.Get()!=device_.Get()||fd.Get()!=device_.Get()||td.Get()!=device_.Get())return E_INVALIDARG;
 D3D11_TEXTURE2D_DESC desc{};frame->GetDesc(&desc);
 if(desc.Format!=DXGI_FORMAT_B8G8R8A8_UNORM||desc.SampleDesc.Count!=1||desc.ArraySize!=1||desc.MipLevels!=1)return E_INVALIDARG;
 ComPtr<ID3D11Resource> targetResource;target->GetResource(&targetResource);if(targetResource.Get()==static_cast<ID3D11Resource*>(frame))return E_INVALIDARG;
 if(frame_.Get()!=frame){
  ComPtr<ID3D11ShaderResourceView> newView;HRESULT hr=device_->CreateShaderResourceView(frame,nullptr,&newView);if(FAILED(hr))return hr;
  frame_=frame;view_=newView;
 }
 auto* ctx=deferred_.Get();
 ctx->ClearState();
 D3D11_VIEWPORT viewport{0,0,float(w),float(h),0,1};ctx->RSSetViewports(1,&viewport);ctx->RSSetState(raster_.Get());
 ctx->IASetPrimitiveTopology(D3D11_PRIMITIVE_TOPOLOGY_TRIANGLELIST);
 ctx->VSSetShader(vertex_.Get(),nullptr,0);ctx->PSSetShader(pixel_.Get(),nullptr,0);
 auto* srv=view_.Get();auto* sam=sampler_.Get();ctx->PSSetShaderResources(0,1,&srv);ctx->PSSetSamplers(0,1,&sam);
 ctx->OMSetRenderTargets(1,&target,nullptr);ctx->OMSetBlendState(blend_.Get(),nullptr,0xffffffff);ctx->OMSetDepthStencilState(depth_.Get(),0);
 ctx->Draw(3,0);ID3D11ShaderResourceView* nullView=nullptr;ctx->PSSetShaderResources(0,1,&nullView);
 ComPtr<ID3D11CommandList> commands;HRESULT hr=ctx->FinishCommandList(FALSE,&commands);if(FAILED(hr))return hr;
 immediate->ExecuteCommandList(commands.Get(),TRUE); // preserve caller's rendering state
 return device_->GetDeviceRemovedReason();
}
}
