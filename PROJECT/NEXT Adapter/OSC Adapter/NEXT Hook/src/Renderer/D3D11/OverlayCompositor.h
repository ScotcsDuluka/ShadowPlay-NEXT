#pragma once
#include <d3d11.h>
#include <wrl/client.h>
namespace next_hook {
// Draws premultiplied BGRA into an explicitly supplied, application-owned target.
class OverlayCompositor {
public:
 HRESULT Initialize(ID3D11Device* device);
 HRESULT Draw(ID3D11DeviceContext* immediate, ID3D11Texture2D* frame,
              ID3D11RenderTargetView* target, UINT width, UINT height);
private:
 Microsoft::WRL::ComPtr<ID3D11Device> device_;
 Microsoft::WRL::ComPtr<ID3D11DeviceContext> deferred_;
 Microsoft::WRL::ComPtr<ID3D11VertexShader> vertex_;
 Microsoft::WRL::ComPtr<ID3D11PixelShader> pixel_;
 Microsoft::WRL::ComPtr<ID3D11SamplerState> sampler_;
 Microsoft::WRL::ComPtr<ID3D11BlendState> blend_;
 Microsoft::WRL::ComPtr<ID3D11RasterizerState> raster_;
 Microsoft::WRL::ComPtr<ID3D11DepthStencilState> depth_;
 Microsoft::WRL::ComPtr<ID3D11Texture2D> frame_;
 Microsoft::WRL::ComPtr<ID3D11ShaderResourceView> view_;
};
}
