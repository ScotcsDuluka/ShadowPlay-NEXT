#include "SharedFrameReceiver.h"
#include <cstdio>
#include <cstdlib>
#include <array>
#include <cstring>
using Microsoft::WRL::ComPtr;
using namespace next_hook;
static void require(bool v, const char* name) {
    if (!v) { std::fprintf(stderr, "FAIL: %s\n", name); std::exit(1); }
}
static void hrcheck(HRESULT hr, const char* name) {
    if (FAILED(hr)) { std::fprintf(stderr, "%s HRESULT=0x%08lX\n", name, (unsigned long)hr); std::exit(1); }
}
int main() {
    ComPtr<ID3D11Device> producer, consumer;
    ComPtr<ID3D11DeviceContext> pc, cc;
    hrcheck(D3D11CreateDevice(nullptr,D3D_DRIVER_TYPE_HARDWARE,nullptr,D3D11_CREATE_DEVICE_BGRA_SUPPORT,
        nullptr,0,D3D11_SDK_VERSION,&producer,nullptr,&pc),"test hardware device");
    ComPtr<IDXGIDevice> dx; ComPtr<IDXGIAdapter> adapter;
    hrcheck(producer.As(&dx),"DXGI device"); hrcheck(dx->GetAdapter(&adapter),"adapter");
    DXGI_ADAPTER_DESC ad{}; hrcheck(adapter->GetDesc(&ad),"adapter desc");
    std::wprintf(L"Owned D3D11 test fixture on %ls\n",ad.Description);
    hrcheck(D3D11CreateDevice(adapter.Get(),D3D_DRIVER_TYPE_UNKNOWN,nullptr,D3D11_CREATE_DEVICE_BGRA_SUPPORT,
        nullptr,0,D3D11_SDK_VERSION,&consumer,nullptr,&cc),"consumer device");
    D3D11_TEXTURE2D_DESC d{}; d.Width=4; d.Height=4; d.MipLevels=1; d.ArraySize=1;
    d.Format=DXGI_FORMAT_B8G8R8A8_UNORM; d.SampleDesc.Count=1; d.Usage=D3D11_USAGE_DEFAULT;
    d.BindFlags=D3D11_BIND_SHADER_RESOURCE;
    d.MiscFlags=D3D11_RESOURCE_MISC_SHARED_NTHANDLE|D3D11_RESOURCE_MISC_SHARED_KEYEDMUTEX;
    ComPtr<ID3D11Texture2D> tex; hrcheck(producer->CreateTexture2D(&d,nullptr,&tex),"create shared texture");
    ComPtr<IDXGIResource1> res; ComPtr<IDXGIKeyedMutex> key;
    hrcheck(tex.As(&res),"resource"); hrcheck(tex.As(&key),"mutex");
    HANDLE handle=nullptr; hrcheck(res->CreateSharedHandle(nullptr,DXGI_SHARED_RESOURCE_READ,nullptr,&handle),"handle");
    SharedFrameReceiver receiver;
    require(receiver.Attach(consumer.Get(),handle,3,4,1)==E_INVALIDARG,"wrong size rejected");
    hrcheck(receiver.Attach(consumer.Get(),handle,4,4,1),"attach");
    CloseHandle(handle);
    std::array<unsigned,16> test{}; for(unsigned i=0;i<16;++i)test[i]=0x80402010u+i;
    require(key->AcquireSync(0,1000)==S_OK,"producer acquire");
    pc->UpdateSubresource(tex.Get(),0,nullptr,test.data(),16,0);
    require(receiver.Receive(1,1,true)==FrameResult::Busy,"nonblocking busy");
    pc->Flush(); require(key->ReleaseSync(0)==S_OK,"producer release");
    require(receiver.Receive(1,1,true)==FrameResult::Copied,"receive");
    require(receiver.Receive(1,1,true)==FrameResult::Unchanged,"duplicate");
    d.MiscFlags=0; d.BindFlags=0; d.Usage=D3D11_USAGE_STAGING; d.CPUAccessFlags=D3D11_CPU_ACCESS_READ;
    ComPtr<ID3D11Texture2D> staging;
    hrcheck(consumer->CreateTexture2D(&d,nullptr,&staging),"readback fixture only");
    cc->CopyResource(staging.Get(),receiver.Texture());
    D3D11_MAPPED_SUBRESOURCE mapped{};
    hrcheck(cc->Map(staging.Get(),0,D3D11_MAP_READ,0,&mapped),"verify pixels");
    for(unsigned y=0;y<4;++y) require(!std::memcmp(static_cast<char*>(mapped.pData)+mapped.RowPitch*y,test.data()+4*y,16),"BGRA pixel mismatch");
    cc->Unmap(staging.Get(),0);
    require(receiver.Receive(1,1,false)==FrameResult::Hidden && !receiver.Texture(),"hide");
    require(receiver.Receive(2,2,true)==FrameResult::Invalid && !receiver.Texture(),"stale generation rejected");
    receiver.Reset(); require(!receiver.Texture(),"detach");
    std::puts("PASS: 16 exact synthetic BGRA pixels, busy, duplicate, hide, stale generation, detach.");
}
