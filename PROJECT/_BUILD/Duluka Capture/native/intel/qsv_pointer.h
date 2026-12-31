// Intel-only GPU pointer composition. The session owns this immediate context.
// Draw only the clipped rectangle into a separate target to avoid SRV/RTV aliasing.
#include <d3dcompiler.h>
#pragma comment(lib,"d3dcompiler.lib")
struct PointerPass {
    ComPtr<ID3D11VertexShader> vs;
    ComPtr<ID3D11PixelShader> ps;
    ComPtr<ID3D11ShaderResourceView> desktop, shape;
    ComPtr<ID3D11Texture2D> upload, result;
    ComPtr<ID3D11RenderTargetView> target;
    ComPtr<ID3D11Buffer> params;
    unsigned side=0;
    int init(ID3D11Device* d, ID3D11Texture2D* src) {
        static const char code[]=R"(
            Texture2D<float4> bg:register(t0);
            Texture2D<uint4> sprite:register(t1);
            cbuffer C:register(b0){uint2 origin; uint masked; uint unused;}
            float4 vert(uint id:SV_VertexID):SV_Position {
                return float4(id==1?3:-1,id==2?-3:1,0,1);
            }
            float4 pixel(float4 pos:SV_Position):SV_Target {
                uint2 xy=uint2(pos.xy);
                float4 b=bg.Load(int3(origin+xy,0));
                uint3 v=uint3(round(b.rgb*255.0));
                uint4 p=sprite.Load(int3(xy,0)).bgra;
                uint3 c=(p.rgb*p.a+v*(255u-p.a)+127u)/255u;
                if(masked!=0) c=(v & p.a)^p.rgb;
                return float4(float3(c)/255.0,b.a);
            }
        )";
        ComPtr<ID3DBlob> v,p;
        if(FAILED(D3DCompile(code,sizeof(code)-1,nullptr,nullptr,nullptr,"vert","vs_5_0",0,0,&v,nullptr)) ||
           FAILED(D3DCompile(code,sizeof(code)-1,nullptr,nullptr,nullptr,"pixel","ps_5_0",0,0,&p,nullptr))) return 1401;
        D3D11_BUFFER_DESC b{}; b.ByteWidth=16; b.BindFlags=D3D11_BIND_CONSTANT_BUFFER;
        if(FAILED(d->CreateVertexShader(v->GetBufferPointer(),v->GetBufferSize(),nullptr,&vs)) ||
           FAILED(d->CreatePixelShader(p->GetBufferPointer(),p->GetBufferSize(),nullptr,&ps)) ||
           FAILED(d->CreateShaderResourceView(src,nullptr,&desktop)) ||
           FAILED(d->CreateBuffer(&b,nullptr,&params))) return 1402;
        return 0;
    }
    int draw(ID3D11DeviceContext* c,ID3D11Texture2D* src,unsigned x,unsigned y,unsigned w,unsigned h,unsigned mask,const void* bytes){
        D3D11_TEXTURE2D_DESC t{};src->GetDesc(&t);
        if(!w||!h||w>1024||h>1024||w>t.Width||h>t.Height||x>t.Width-w||y>t.Height-h)return 1403;
        if(side<w||side<h){
            ComPtr<ID3D11Device> d;src->GetDevice(&d);
            t.Width=t.Height=(w>h?w:h);
            t.BindFlags=D3D11_BIND_RENDER_TARGET;
            if(FAILED(d->CreateTexture2D(&t,nullptr,result.ReleaseAndGetAddressOf())) ||
               FAILED(d->CreateRenderTargetView(result.Get(),nullptr,target.ReleaseAndGetAddressOf())))return 1404;
            t.BindFlags=D3D11_BIND_SHADER_RESOURCE;t.Format=DXGI_FORMAT_R8G8B8A8_UINT;
            if(FAILED(d->CreateTexture2D(&t,nullptr,upload.ReleaseAndGetAddressOf())) ||
               FAILED(d->CreateShaderResourceView(upload.Get(),nullptr,shape.ReleaseAndGetAddressOf())))return 1405;
            side=t.Width;
        }
        D3D11_BOX box{0,0,0,w,h,1};
        unsigned args[]={x,y,mask,0};
        c->UpdateSubresource(params.Get(),0,nullptr,args,0,0);
        c->UpdateSubresource(upload.Get(),0,&box,bytes,w*4,0);
        ID3D11ShaderResourceView* views[]={desktop.Get(),shape.Get()};
        D3D11_VIEWPORT vp{0,0,float(w),float(h),0,1};
        c->RSSetViewports(1,&vp);
        c->IASetInputLayout(nullptr);
        c->IASetPrimitiveTopology(D3D11_PRIMITIVE_TOPOLOGY_TRIANGLELIST);
        c->VSSetShader(vs.Get(),nullptr,0);
        c->PSSetShader(ps.Get(),nullptr,0);
        c->PSSetConstantBuffers(0,1,params.GetAddressOf());
        c->PSSetShaderResources(0,2,views);
        c->OMSetRenderTargets(1,target.GetAddressOf(),nullptr);
        c->Draw(3,0);
        ID3D11ShaderResourceView* clear[2]{};
        c->PSSetShaderResources(0,2,clear);
        c->OMSetRenderTargets(0,nullptr,nullptr);
        c->CopySubresourceRegion(src,0,x,y,0,result.Get(),0,&box);
        return 0;
    }
};
