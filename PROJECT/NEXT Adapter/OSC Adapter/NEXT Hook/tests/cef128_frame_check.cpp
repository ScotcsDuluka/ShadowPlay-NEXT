#include "include/cef_app.h"
#include "include/cef_client.h"
#include "include/cef_render_handler.h"
#include "include/cef_browser.h"
#include "SharedFrameReceiver.h"
#include "OverlayCompositor.h"
#include "NextHookD3D11.h"
#ifdef NEXT_HOST_FRAME_PUBLISHER_FIXTURE
#include "NextD3D11FramePublisher.h"
#endif
#ifdef NEXT_UIH_MODULE_FIXTURE
#include "NextHookOwnedD3D11.h"
#else
#include <uih.h>
#endif
#include <cstdio>
#include <chrono>
#include <thread>
#include <cmath>
using Microsoft::WRL::ComPtr;
using namespace next_hook;
namespace {
struct OwnedHookFixture {ID3D11DeviceContext* context; ID3D11RenderTargetView* target;NEXT_HOOK_D3D11_SESSION* session;unsigned calls=0; HRESULT result=E_FAIL;bool drawn=false;};
OwnedHookFixture* fixture=nullptr;
void DrawFixture(){if(fixture){++fixture->calls;NEXT_HOOK_FRAME_STATUS status;BOOL drawn=FALSE;fixture->result=NextHookD3D11_Render(fixture->session,fixture->context,fixture->target,320,240,1,1,TRUE,&status,&drawn);fixture->drawn=drawn!=FALSE;}}
#ifdef NEXT_UIH_TYPED_CALLBACK
void DrawTypedFixture(IDXGISwapChain*,ID3D11Device*,ID3D11DeviceContext* context,ID3D11RenderTargetView* target,UINT w,UINT h){
 if(fixture){++fixture->calls;NEXT_HOOK_FRAME_STATUS status;BOOL drawn=FALSE;
 fixture->result=NextHookD3D11_Render(fixture->session,context,target,w,h,1,1,TRUE,&status,&drawn);
 fixture->drawn=drawn!=FALSE;}
}
#endif
LRESULT CALLBACK FixtureProc(HWND w,UINT msg,WPARAM wp,LPARAM lp){return DefWindowProcW(w,msg,wp,lp);}
HRESULT RenderViaOwnedPresent(ID3D11Device* device,ID3D11DeviceContext* context,IDXGIFactory1* factory,NEXT_HOOK_D3D11_SESSION* session,ComPtr<ID3D11Texture2D>& proof,std::uint64_t generation=1,std::uint64_t sequence=1){
 WNDCLASSW wc{};wc.hInstance=GetModuleHandleW(nullptr);wc.lpfnWndProc=FixtureProc;wc.lpszClassName=L"NEXT_CEF128_OwnedPresentFixture";
 RegisterClassW(&wc);
 HWND window=CreateWindowExW(WS_EX_TOOLWINDOW|WS_EX_NOACTIVATE,wc.lpszClassName,L"NEXT CEF fixture",WS_POPUP,0,0,320,240,nullptr,nullptr,wc.hInstance,nullptr);
 if(!window)return E_FAIL;
 DXGI_SWAP_CHAIN_DESC sc{};sc.BufferDesc.Width=320;sc.BufferDesc.Height=240;sc.BufferDesc.Format=DXGI_FORMAT_B8G8R8A8_UNORM;
 sc.SampleDesc.Count=1;sc.BufferUsage=DXGI_USAGE_RENDER_TARGET_OUTPUT;sc.BufferCount=1;sc.OutputWindow=window;sc.Windowed=TRUE;sc.SwapEffect=DXGI_SWAP_EFFECT_DISCARD;
 ComPtr<IDXGISwapChain> swap;HRESULT hr=factory->CreateSwapChain(device,&sc,&swap);
 if(FAILED(hr)){DestroyWindow(window);return hr;}
 ComPtr<ID3D11Texture2D> buffer;hr=swap->GetBuffer(0,IID_PPV_ARGS(&buffer));if(FAILED(hr)){DestroyWindow(window);return hr;}
 ComPtr<ID3D11RenderTargetView> target;hr=device->CreateRenderTargetView(buffer.Get(),nullptr,&target);if(FAILED(hr)){DestroyWindow(window);return hr;}
 D3D11_TEXTURE2D_DESC d{};buffer->GetDesc(&d);d.BindFlags=0;d.MiscFlags=0;d.Usage=D3D11_USAGE_DEFAULT;d.CPUAccessFlags=0;
 hr=device->CreateTexture2D(&d,nullptr,&proof);if(FAILED(hr)){DestroyWindow(window);return hr;}

 OwnedHookFixture active{context,target.Get(),session};fixture=&active;
#ifdef NEXT_UIH_MODULE_FIXTURE
 if(FAILED(NextHookOwnedD3D11_Start(session,swap.Get()))||FAILED(NextHookOwnedD3D11_Publish(generation,sequence,TRUE))){NextHookOwnedD3D11_Stop();DestroyWindow(window);return E_FAIL;}
 NEXT_OWNED_D3D11_STATUS status{};
 auto end=std::chrono::steady_clock::now()+std::chrono::seconds(5);
 while(!status.drawn&&std::chrono::steady_clock::now()<end){
  const float blue[]={0,0,1,1};context->ClearRenderTargetView(target.Get(),blue);swap->Present(0,0);
  NextHookOwnedD3D11_Status(&status);if(!status.drawn)std::this_thread::sleep_for(std::chrono::milliseconds(10));
 }
 if(status.drawn&&SUCCEEDED(status.lastRender))context->CopyResource(proof.Get(),buffer.Get());
 NextHookOwnedD3D11_Stop();swap->Present(0,0);NEXT_OWNED_D3D11_STATUS detached{};NextHookOwnedD3D11_Status(&detached);
 bool stopped=!detached.requested&&!detached.active&&!detached.drawn&&detached.callbackCount==0;
 std::printf("Owned DLL CEF-Present: calls=%llu active=%d drawn=%d detached=%d\n",(unsigned long long)status.callbackCount,status.active,status.drawn,stopped);
 hr=(status.active&&status.drawn&&stopped&&SUCCEEDED(status.lastRender))?S_OK:E_FAIL;
#else
 uih::Config config{};config.backend=uih::Backend::D3D11;config.module=nullptr;config.menuKey=0;config.unloadKey=0;
#ifdef NEXT_UIH_TYPED_CALLBACK
 config.ownedD3D11SwapChain=swap.Get();config.ownedD3D11Present=DrawTypedFixture;
#else
 config.render=DrawFixture;
#endif
 uih::Start(config);
 auto end=std::chrono::steady_clock::now()+std::chrono::seconds(5);
 while(!active.drawn&&std::chrono::steady_clock::now()<end){
  const float blue[]={0,0,1,1};context->ClearRenderTargetView(target.Get(),blue);swap->Present(0,0);
  if(!active.drawn)std::this_thread::sleep_for(std::chrono::milliseconds(10));
 }
 bool hooked=uih::ActiveBackend()==uih::Backend::D3D11;
 if(active.drawn&&SUCCEEDED(active.result))context->CopyResource(proof.Get(),buffer.Get());
 uih::Stop();unsigned before=active.calls;swap->Present(0,0);bool stopped=active.calls==before;fixture=nullptr;
 std::printf("CEF-to-Present fixture: callbacks=%u active=%d detached=%d\n",active.calls,hooked,stopped);
 hr=(hooked&&stopped&&active.drawn&&SUCCEEDED(active.result))?S_OK:E_FAIL;
#endif
 target.Reset();buffer.Reset();swap.Reset();DestroyWindow(window);return hr;
}
}
class Client final : public CefClient, public CefRenderHandler, public CefLifeSpanHandler {
public:
    bool copied=false,closed=false; unsigned callbacks=0; HRESULT last=E_FAIL;
    CefRefPtr<CefBrowser> browser_;
    CefRefPtr<CefRenderHandler> GetRenderHandler() override {return this;}
    CefRefPtr<CefLifeSpanHandler> GetLifeSpanHandler() override {return this;}
    void OnAfterCreated(CefRefPtr<CefBrowser> b) override {browser_=b;}
    void OnBeforeClose(CefRefPtr<CefBrowser>) override {browser_=nullptr;closed=true;}
    void GetViewRect(CefRefPtr<CefBrowser>,CefRect& rect) override {rect=CefRect(0,0,320,240);}
    void OnPaint(CefRefPtr<CefBrowser>,PaintElementType,const RectList&,const void*,int,int) override {}
    void OnAcceleratedPaint(CefRefPtr<CefBrowser>,PaintElementType type,const RectList&,const CefAcceleratedPaintInfo& info) override {
        if(type!=PET_VIEW||copied||!info.shared_texture_handle)return;
        ++callbacks; last=Transfer(info.shared_texture_handle);
    }
private:
    HRESULT Transfer(HANDLE handle){
        ComPtr<ID3D11Device> p,c; ComPtr<ID3D11DeviceContext> pc,cc; ComPtr<ID3D11Texture2D> raw;
        ComPtr<IDXGIFactory1> factory; HRESULT hr=CreateDXGIFactory1(IID_PPV_ARGS(&factory)); if(FAILED(hr))return hr;
        ComPtr<IDXGIAdapter1> selected;
        for(UINT i=0;;++i){
            ComPtr<IDXGIAdapter1> ad; if(factory->EnumAdapters1(i,&ad)==DXGI_ERROR_NOT_FOUND)break; if(!ad)break;
            DXGI_ADAPTER_DESC1 ai{};ad->GetDesc1(&ai);if(ai.Flags&DXGI_ADAPTER_FLAG_SOFTWARE)continue;
            if(FAILED(D3D11CreateDevice(ad.Get(),D3D_DRIVER_TYPE_UNKNOWN,nullptr,D3D11_CREATE_DEVICE_BGRA_SUPPORT,nullptr,0,D3D11_SDK_VERSION,&p,nullptr,&pc)))continue;
            ComPtr<ID3D11Device1> p1;
            hr=p.As(&p1); if(SUCCEEDED(hr))hr=p1->OpenSharedResource1(handle,IID_PPV_ARGS(&raw));
            if(FAILED(hr))hr=p->OpenSharedResource(handle,IID_PPV_ARGS(&raw));
            if(SUCCEEDED(hr)&&raw){selected=ad;break;}
            pc.Reset();p.Reset();
        }
        if(!selected||!raw)return E_FAIL;
        D3D11_TEXTURE2D_DESC desc{};raw->GetDesc(&desc);
        if(desc.Width!=320||desc.Height!=240||desc.ArraySize!=1||desc.MipLevels!=1||desc.SampleDesc.Count!=1||
           (desc.Format!=DXGI_FORMAT_B8G8R8A8_UNORM&&desc.Format!=DXGI_FORMAT_B8G8R8A8_TYPELESS))return E_INVALIDARG;
        std::uint64_t boundGeneration=1,boundSequence=1;
#ifdef NEXT_HOST_FRAME_PUBLISHER_FIXTURE
        using namespace osc::next_frame_publisher;
        const std::uint64_t testCapability=0x434546313238ull;
        if(OwnedLaneActive())return E_FAIL;
        hr=BeginOwnedLane(p.Get(),testCapability);if(FAILED(hr))return hr;
        struct LaneGuard { std::uint64_t cap; ~LaneGuard(){EndOwnedLane(cap);} } lane{testCapability};
        FrameTicket denied{};
        if(AcquireOwnedLaneTicket(testCapability+1,&denied)!=E_ACCESSDENIED)return E_FAIL;
        if(PublishOwnedLaneIfActive(raw.Get(),true)!=PublishResult::Copied)return E_FAIL;
        FrameTicket ticket{};
        hr=AcquireOwnedLaneTicket(testCapability,&ticket);if(FAILED(hr))return hr;
        if(!ticket.visible||!ticket.generation||ticket.sequence!=1||!ticket.readHandle){if(ticket.readHandle)CloseHandle(ticket.readHandle);return E_FAIL;}
        HANDLE share=ticket.readHandle;
        boundGeneration=ticket.generation;boundSequence=ticket.sequence;
        desc.Format=DXGI_FORMAT_B8G8R8A8_UNORM;
        // Ticket owns a local duplicate, closed after the consumer binds.
#else
        // The raw CEF texture is imported and consumed within this callback ONLY.
        desc.Format=DXGI_FORMAT_B8G8R8A8_UNORM;desc.BindFlags=D3D11_BIND_SHADER_RESOURCE;
        desc.Usage=D3D11_USAGE_DEFAULT;desc.CPUAccessFlags=0;
        desc.MiscFlags=D3D11_RESOURCE_MISC_SHARED_NTHANDLE|D3D11_RESOURCE_MISC_SHARED_KEYEDMUTEX;
        ComPtr<ID3D11Texture2D> shared;hr=p->CreateTexture2D(&desc,nullptr,&shared);if(FAILED(hr))return hr;
        ComPtr<IDXGIKeyedMutex> mutex;hr=shared.As(&mutex);if(FAILED(hr))return hr;
        if(mutex->AcquireSync(0,0)!=S_OK)return E_FAIL;
        pc->CopyResource(shared.Get(),raw.Get());pc->Flush();
        if(mutex->ReleaseSync(0)!=S_OK)return E_FAIL;
        ComPtr<IDXGIResource1> resource;hr=shared.As(&resource);if(FAILED(hr))return hr;
        HANDLE share=nullptr;hr=resource->CreateSharedHandle(nullptr,DXGI_SHARED_RESOURCE_READ,nullptr,&share);if(FAILED(hr))return hr;
#endif
        hr=D3D11CreateDevice(selected.Get(),D3D_DRIVER_TYPE_UNKNOWN,nullptr,D3D11_CREATE_DEVICE_BGRA_SUPPORT,nullptr,0,D3D11_SDK_VERSION,&c,nullptr,&cc);
        if(FAILED(hr)){
            CloseHandle(share);
            return hr;
        }
        NEXT_HOOK_D3D11_SESSION* sessionRaw=nullptr;
        hr=NextHookD3D11_Create(&sessionRaw);
        if(FAILED(hr)){
            CloseHandle(share);
            return hr;
        }
        std::unique_ptr<NEXT_HOOK_D3D11_SESSION,decltype(&NextHookD3D11_Destroy)> session(sessionRaw,&NextHookD3D11_Destroy);
        hr=NextHookD3D11_BindHandle(session.get(),c.Get(),share,desc.Width,desc.Height,boundGeneration);
        CloseHandle(share);
        if(FAILED(hr))return hr;

        // Copy proof from the hidden test-owned swap chain after actual
        // Present-driven callback. Never use external applications.
        raw.Reset();
        ComPtr<ID3D11Texture2D> composed;
        hr=RenderViaOwnedPresent(c.Get(),cc.Get(),factory.Get(),session.get(),composed,boundGeneration,boundSequence);
        if(FAILED(hr))return hr;
#ifdef NEXT_HOST_FRAME_PUBLISHER_FIXTURE
        if(FAILED(AcknowledgeOwnedLaneTicket(testCapability,boundGeneration,boundSequence)))return E_FAIL;
#endif
        // Read only our synthetic HTML pixels, never the desktop or another app.
        desc.MiscFlags=0;desc.BindFlags=0;desc.Usage=D3D11_USAGE_STAGING;desc.CPUAccessFlags=D3D11_CPU_ACCESS_READ;
        ComPtr<ID3D11Texture2D> stage;hr=c->CreateTexture2D(&desc,nullptr,&stage);if(FAILED(hr))return hr;
        cc->CopyResource(stage.Get(),composed.Get());D3D11_MAPPED_SUBRESOURCE m{};
        hr=cc->Map(stage.Get(),0,D3D11_MAP_READ,0,&m);if(FAILED(hr))return hr;
        auto pixel=static_cast<const unsigned char*>(m.pData)+120*m.RowPitch+160*4;
        copied=std::abs(int(pixel[0])-48)<=2&&std::abs(int(pixel[1])-96)<=2&&std::abs(int(pixel[2])-160)<=2&&pixel[3]==255;
        cc->Unmap(stage.Get(),0);
        return copied?S_OK:S_FALSE; // CEF may first paint blank before page is ready.
    }
    IMPLEMENT_REFCOUNTING(Client);
};
int main(){
    CefMainArgs args(GetModuleHandleW(nullptr));int child=CefExecuteProcess(args,nullptr,nullptr);if(child>=0)return child;
    CefSettings settings;settings.no_sandbox=true;settings.windowless_rendering_enabled=true;settings.log_severity=LOGSEVERITY_ERROR;
    if(NextHookD3D11_GetAbiVersion()!=1)return 3;
    if(!CefInitialize(args,settings,nullptr,nullptr)){std::puts("CEF initialize failed");return 1;}
    CefWindowInfo wi;wi.SetAsWindowless(nullptr);wi.shared_texture_enabled=true;
    CefBrowserSettings bs;bs.windowless_frame_rate=30;
    auto client=CefRefPtr<Client>(new Client);
    // Local self-contained test page, no network or user profile.
    const char* url="data:text/html,%3Chtml%3E%3Cbody%20style%3D%22margin%3A0%3Bbackground%3Argb(160%2C96%2C48)%22%3E%3C%2Fbody%3E%3C%2Fhtml%3E";
    bool started=CefBrowserHost::CreateBrowser(wi,client,url,bs,nullptr,nullptr);
    auto end=std::chrono::steady_clock::now()+std::chrono::seconds(12);
    while(started&&!client->copied&&std::chrono::steady_clock::now()<end){CefDoMessageLoopWork();std::this_thread::sleep_for(std::chrono::milliseconds(10));}
    bool ok=client->copied;std::printf("CEF accelerated callbacks=%u verified_BGRA=%s last=0x%08lX\n",client->callbacks,ok?"yes":"no",(unsigned long)client->last);std::fflush(stdout);
    if(client->browser_)client->browser_->GetHost()->CloseBrowser(true);
    end=std::chrono::steady_clock::now()+std::chrono::seconds(4);
    while(started&&!client->closed&&std::chrono::steady_clock::now()<end){CefDoMessageLoopWork();std::this_thread::sleep_for(std::chrono::milliseconds(10));}
    if(started&&!client->closed)return 2;
    client=nullptr;CefShutdown();return ok?0:1;
}

