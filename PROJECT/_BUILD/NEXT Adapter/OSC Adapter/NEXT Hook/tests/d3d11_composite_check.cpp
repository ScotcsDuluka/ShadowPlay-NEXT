#include "OverlayCompositor.h"
#include <cstdio>
#include <cstdlib>
#include <cmath>
using Microsoft::WRL::ComPtr;
using namespace next_hook;
static void check(bool ok,const char* name){if(!ok){std::fprintf(stderr,"FAIL: %s\n",name);std::exit(1);}}
int main(){
 ComPtr<ID3D11Device> d;ComPtr<ID3D11DeviceContext> ctx;
 check(SUCCEEDED(D3D11CreateDevice(nullptr,D3D_DRIVER_TYPE_HARDWARE,nullptr,D3D11_CREATE_DEVICE_BGRA_SUPPORT,nullptr,0,D3D11_SDK_VERSION,&d,nullptr,&ctx)),"device");
 D3D11_TEXTURE2D_DESC td{};td.Width=2;td.Height=2;td.MipLevels=1;td.ArraySize=1;td.SampleDesc.Count=1;td.Usage=D3D11_USAGE_DEFAULT;td.Format=DXGI_FORMAT_B8G8R8A8_UNORM;td.BindFlags=D3D11_BIND_SHADER_RESOURCE;
 unsigned samples[4]={0x80800000,0x00000000,0xff00ff00,0xff0000ff};D3D11_SUBRESOURCE_DATA initial{samples,8,0};
 ComPtr<ID3D11Texture2D> source,target;check(SUCCEEDED(d->CreateTexture2D(&td,&initial,&source)),"source");
 td.BindFlags=D3D11_BIND_RENDER_TARGET;check(SUCCEEDED(d->CreateTexture2D(&td,nullptr,&target)),"target");
 ComPtr<ID3D11RenderTargetView> rtv;check(SUCCEEDED(d->CreateRenderTargetView(target.Get(),nullptr,&rtv)),"rtv");
 const float blue[]={0,0,1,1};ctx->ClearRenderTargetView(rtv.Get(),blue);
 D3D11_VIEWPORT sentinel{9,10,11,12,0,1};ctx->RSSetViewports(1,&sentinel);ctx->IASetPrimitiveTopology(D3D11_PRIMITIVE_TOPOLOGY_LINELIST);
 OverlayCompositor renderer;check(SUCCEEDED(renderer.Initialize(d.Get())),"init");check(SUCCEEDED(renderer.Draw(ctx.Get(),source.Get(),rtv.Get(),2,2)),"draw");
 D3D11_VIEWPORT actual{};UINT n=1;ctx->RSGetViewports(&n,&actual);D3D11_PRIMITIVE_TOPOLOGY topology;ctx->IAGetPrimitiveTopology(&topology);
 check(n==1&&actual.TopLeftX==9&&actual.Width==11&&topology==D3D11_PRIMITIVE_TOPOLOGY_LINELIST,"state restored");
 td.BindFlags=0;td.Usage=D3D11_USAGE_STAGING;td.CPUAccessFlags=D3D11_CPU_ACCESS_READ;
 ComPtr<ID3D11Texture2D> read;check(SUCCEEDED(d->CreateTexture2D(&td,nullptr,&read)),"readback");
 ctx->CopyResource(read.Get(),target.Get());D3D11_MAPPED_SUBRESOURCE m{};check(SUCCEEDED(ctx->Map(read.Get(),0,D3D11_MAP_READ,0,&m)),"map");
 unsigned expected[]={0xff80007f,0xff0000ff,0xff00ff00,0xff0000ff};
 for(unsigned y=0;y<2;++y){auto* row=static_cast<unsigned char*>(m.pData)+y*m.RowPitch;for(unsigned x=0;x<2;++x)for(unsigned ch=0;ch<4;++ch)check(std::abs(int(row[x*4+ch])-int((expected[y*2+x]>>(ch*8))&255))<=1,"premultiplied pixel");}
 ctx->Unmap(read.Get(),0);
 std::puts("PASS: premultiplied alpha, transparent, opaque pixels and restored immediate-context state.");
}
