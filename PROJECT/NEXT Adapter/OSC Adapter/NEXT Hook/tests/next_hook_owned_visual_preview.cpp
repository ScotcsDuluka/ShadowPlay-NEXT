// Explicit owned interactive D3D11 validation. No real game, screen capture,
// global hotkey, production service/registry changes, or external injection.
#include "include/cef_app.h"
#include "include/cef_client.h"
#include "include/cef_render_handler.h"
#include "include/cef_browser.h"
#include "include/cef_parser.h"
#include "NextD3D11FramePublisher.h"
#include "NextOwnedModeController.h"
#include "NextHookOwnedD3D11.h"
#include <d3d11_1.h>
#include <dxgi1_2.h>
#include <wrl/client.h>
#include <chrono>
#include <cmath>
#include <cstdio>
#include <memory>
#include <string>
#include <thread>
using Microsoft::WRL::ComPtr;
using namespace osc::next_frame_publisher;
using namespace osc::next_mode;
constexpr UINT W=640,H=360;
static bool quit=false;
static int key=0;
static LRESULT CALLBACK WindowProc(HWND w,UINT m,WPARAM p,LPARAM l){
 if(m==WM_CLOSE){quit=true;return 0;}
 if(m==WM_KEYDOWN){if(p==VK_ESCAPE)quit=true;else if(p==VK_F2)key=2;else if(p==VK_F3)key=3;else if(p==VK_SPACE)key=1;return 0;}
 return DefWindowProcW(w,m,p,l);
}
static void Pump(){MSG m;while(PeekMessageW(&m,nullptr,0,0,PM_REMOVE)){TranslateMessage(&m);DispatchMessageW(&m);}}
struct Surface {
 HWND window=nullptr;ComPtr<IDXGISwapChain> swap;ComPtr<ID3D11Texture2D> back;ComPtr<ID3D11RenderTargetView> target;
 ~Surface(){target.Reset();back.Reset();swap.Reset();if(window)DestroyWindow(window);}
 HRESULT Create(IDXGIFactory1* factory,ID3D11Device* d,const wchar_t* title,bool test){
  WNDCLASSW wc{};wc.hInstance=GetModuleHandleW(nullptr);wc.lpfnWndProc=WindowProc;wc.lpszClassName=L"NEXT_OwnedOverlayValidation";
  RegisterClassW(&wc);
  const DWORD style=WS_OVERLAPPED|WS_CAPTION|WS_SYSMENU|WS_MINIMIZEBOX;
  const DWORD ex=test?(WS_EX_TOOLWINDOW|WS_EX_NOACTIVATE):0;
  RECT r{0,0,LONG(W),LONG(H)};AdjustWindowRectEx(&r,style,FALSE,ex);
  const int x=test?-20000:(GetSystemMetrics(SM_CXSCREEN)-int(W))/2;
  const int y=test?-20000:(GetSystemMetrics(SM_CYSCREEN)-int(H))/2;
  window=CreateWindowExW(ex,wc.lpszClassName,title,style,x,y,r.right-r.left,r.bottom-r.top,nullptr,nullptr,wc.hInstance,nullptr);
  if(!window)return HRESULT_FROM_WIN32(GetLastError());
  DXGI_SWAP_CHAIN_DESC sc{};sc.BufferDesc.Width=W;sc.BufferDesc.Height=H;sc.BufferDesc.Format=DXGI_FORMAT_B8G8R8A8_UNORM;
  sc.SampleDesc.Count=1;sc.BufferUsage=DXGI_USAGE_RENDER_TARGET_OUTPUT;sc.BufferCount=1;sc.OutputWindow=window;sc.Windowed=TRUE;sc.SwapEffect=DXGI_SWAP_EFFECT_DISCARD;
  auto hr=factory->CreateSwapChain(d,&sc,&swap);if(FAILED(hr))return hr;
  hr=swap->GetBuffer(0,IID_PPV_ARGS(&back));if(FAILED(hr))return hr;
  return d->CreateRenderTargetView(back.Get(),nullptr,&target);
 }
 void Show(bool test){ShowWindow(window,test?SW_SHOWNOACTIVATE:SW_SHOW);UpdateWindow(window);}
 void Hide(){ShowWindow(window,SW_HIDE);}
 bool Visible()const{return IsWindowVisible(window)!=FALSE;}
};
using Session=std::unique_ptr<NEXT_HOOK_D3D11_SESSION,decltype(&NextHookD3D11_Destroy)>;
static bool Marker(ID3D11Device*d,ID3D11DeviceContext*c,ID3D11Texture2D*t){
 D3D11_TEXTURE2D_DESC a{};t->GetDesc(&a);a.MiscFlags=0;a.BindFlags=0;a.Usage=D3D11_USAGE_STAGING;a.CPUAccessFlags=D3D11_CPU_ACCESS_READ;
 ComPtr<ID3D11Texture2D> stage;if(FAILED(d->CreateTexture2D(&a,nullptr,&stage)))return false;
 c->CopyResource(stage.Get(),t);D3D11_MAPPED_SUBRESOURCE m{};if(FAILED(c->Map(stage.Get(),0,D3D11_MAP_READ,0,&m)))return false;
 auto pix=static_cast<const unsigned char*>(m.pData)+12*m.RowPitch+12*4;
 bool ok=std::abs(int(pix[0])-48)<=2&&std::abs(int(pix[1])-96)<=2&&std::abs(int(pix[2])-160)<=2&&pix[3]==255;
 c->Unmap(stage.Get(),0);return ok;
}
class Preview {
public:
 explicit Preview(bool selftest):test(selftest),desktopSession(nullptr,&NextHookD3D11_Destroy),hookSession(nullptr,&NextHookD3D11_Destroy){}
 ~Preview(){if(hookStarted)NextHookOwnedD3D11_Stop();EndOwnedLane(capability);}
 bool Init(ID3D11Device* p,IDXGIAdapter1* adapter,IDXGIFactory1* factory,ID3D11Texture2D* raw){
  if(FAILED(BeginOwnedLane(p,capability))||PublishOwnedLaneIfActive(raw,true)!=PublishResult::Copied)return false;
  if(FAILED(AcquireOwnedLaneTicket(capability,&frame))||!frame.readHandle||!frame.visible||frame.width!=W||frame.height!=H)return false;
  auto hr=D3D11CreateDevice(adapter,D3D_DRIVER_TYPE_UNKNOWN,nullptr,D3D11_CREATE_DEVICE_BGRA_SUPPORT,nullptr,0,D3D11_SDK_VERSION,&d,nullptr,&c);
  NEXT_HOOK_D3D11_SESSION* a=nullptr;NEXT_HOOK_D3D11_SESSION* b=nullptr;
  if(SUCCEEDED(hr))hr=NextHookD3D11_Create(&a);if(SUCCEEDED(hr))hr=NextHookD3D11_Create(&b);
  desktopSession.reset(a);hookSession.reset(b);
  if(SUCCEEDED(hr))hr=NextHookD3D11_BindHandle(a,d.Get(),frame.readHandle,W,H,frame.generation);
  if(SUCCEEDED(hr))hr=NextHookD3D11_BindHandle(b,d.Get(),frame.readHandle,W,H,frame.generation);
  CloseHandle(frame.readHandle);frame.readHandle=nullptr;
  if(FAILED(hr)||FAILED(desktop.Create(factory,d.Get(),L"NEXT Owned Preview | Desktop | F2 Hook / Esc Close",test))||
    FAILED(hook.Create(factory,d.Get(),L"NEXT Owned Preview | Hook | F3 Desktop / Esc Close",test)))return false;
  ticket={capability,frame.generation};
  // The Desktop is not exposed until its exact CEF frame has rendered.
  if(!DrawDesktop(true))return false;
  if(!Ack())return false;
  desktop.Show(test);
  if(!desktop.Visible()||!DrawDesktop(true))return false;
  return true;
 }
 bool ToHook(){
  if(!mode.RequestHook(ticket))return false;
  if(FAILED(NextHookOwnedD3D11_Start(hookSession.get(),hook.swap.Get())))return Recover();
  hookStarted=true;
  if(FAILED(NextHookOwnedD3D11_Publish(frame.generation,frame.sequence,TRUE)))return Recover();
  const auto end=std::chrono::steady_clock::now()+std::chrono::seconds(4);
  bool ready=false;
  while(std::chrono::steady_clock::now()<end){if(DrawHook(true)){ready=true;break;}Pump();std::this_thread::sleep_for(std::chrono::milliseconds(8));}
  if(!ready||!mode.HookProof(ticket,frame.sequence,true))return Recover();
  // Make before break. The old Desktop is still visible here.
  if(!desktop.Visible())return Recover();
  hook.Show(test);
  if(!hook.Visible()||!DrawHook(true)||!mode.HookVisible(ticket,frame.sequence,true))return Recover();
  desktop.Hide();
  if(desktop.Visible()||!hook.Visible())return Recover();
  ++switches;return true;
 }
 bool ToDesktop(){
  if(!mode.RequestDesktop())return false;
  const auto transition=mode.State().transition;
  desktop.Show(test);
  if(!desktop.Visible()||!DrawDesktop(true)||!mode.DesktopPresented(transition,true))return Recover();
  hook.Hide();
  if(hookStarted){NextHookOwnedD3D11_Stop();hookStarted=false;}
  if(hook.Visible()||!desktop.Visible())return false;
  ++switches;return true;
 }
 bool RenderCurrent(){return mode.State().phase==Phase::Hook?DrawHook(false):DrawDesktop(false);}
 bool IsHook()const{return mode.State().phase==Phase::Hook;}
 unsigned switches=0;
private:
 bool test,hookStarted=false,acked=false;
 const std::uint64_t capability=0x4e45585450524556ull;
 Controller mode;Ticket ticket{};FrameTicket frame{};Surface desktop,hook;
 ComPtr<ID3D11Device>d;ComPtr<ID3D11DeviceContext>c;Session desktopSession,hookSession;
 bool Ack(){if(acked)return true;acked=SUCCEEDED(AcknowledgeOwnedLaneTicket(capability,frame.generation,frame.sequence));return acked;}
 bool DrawDesktop(bool check){
  const float color[]{0,0,0,1};c->ClearRenderTargetView(desktop.target.Get(),color);
  NEXT_HOOK_FRAME_STATUS status{};BOOL drawn=FALSE;
  if(FAILED(NextHookD3D11_Render(desktopSession.get(),c.Get(),desktop.target.Get(),W,H,frame.generation,frame.sequence,TRUE,&status,&drawn))||!drawn)return false;
  if(check&&!Marker(d.Get(),c.Get(),desktop.back.Get()))return false;
  return SUCCEEDED(desktop.swap->Present(0,0));
 }
 bool DrawHook(bool check){
  const float color[]{0,0,0,1};c->ClearRenderTargetView(hook.target.Get(),color);
  if(FAILED(hook.swap->Present(0,0)))return false;
  NEXT_OWNED_D3D11_STATUS s{};if(FAILED(NextHookOwnedD3D11_Status(&s))||!s.active||!s.drawn||FAILED(s.lastRender))return false;
  return !check||Marker(d.Get(),c.Get(),hook.back.Get());
 }
 bool Recover(){
  (void)mode.HookLost(ticket);desktop.Show(test);bool good=DrawDesktop(true);
  if(good&&mode.State().phase==Phase::RecoverDesktop)mode.DesktopPresented(mode.State().transition,true);
  hook.Hide();if(hookStarted){NextHookOwnedD3D11_Stop();hookStarted=false;}return false;
 }
};
class Client final:public CefClient,public CefRenderHandler,public CefLifeSpanHandler{
public:
 explicit Client(bool selftest):test(selftest){}
 bool closed=false;unsigned callbacks=0;CefRefPtr<CefBrowser> browser;std::unique_ptr<Preview> preview;
 CefRefPtr<CefRenderHandler> GetRenderHandler()override{return this;}
 CefRefPtr<CefLifeSpanHandler> GetLifeSpanHandler()override{return this;}
 void OnAfterCreated(CefRefPtr<CefBrowser>b)override{browser=b;}
 void OnBeforeClose(CefRefPtr<CefBrowser>)override{browser=nullptr;closed=true;}
 void GetViewRect(CefRefPtr<CefBrowser>,CefRect&r)override{r=CefRect(0,0,W,H);}
 void OnPaint(CefRefPtr<CefBrowser>,PaintElementType,const RectList&,const void*,int,int)override{}
 void OnAcceleratedPaint(CefRefPtr<CefBrowser>,PaintElementType type,const RectList&,const CefAcceleratedPaintInfo&info)override{
  if(type!=PET_VIEW||preview||!info.shared_texture_handle)return;
  ++callbacks;ComPtr<IDXGIFactory1> factory;if(FAILED(CreateDXGIFactory1(IID_PPV_ARGS(&factory))))return;
  for(UINT i=0;;++i){
   ComPtr<IDXGIAdapter1>a;if(factory->EnumAdapters1(i,&a)==DXGI_ERROR_NOT_FOUND)break;if(!a)break;
   DXGI_ADAPTER_DESC1 ai{};a->GetDesc1(&ai);if(ai.Flags&DXGI_ADAPTER_FLAG_SOFTWARE)continue;
   ComPtr<ID3D11Device>p;ComPtr<ID3D11DeviceContext>pc;
   if(FAILED(D3D11CreateDevice(a.Get(),D3D_DRIVER_TYPE_UNKNOWN,nullptr,D3D11_CREATE_DEVICE_BGRA_SUPPORT,nullptr,0,D3D11_SDK_VERSION,&p,nullptr,&pc)))continue;
   ComPtr<ID3D11Device1> p1;ComPtr<ID3D11Texture2D> raw;
   HRESULT hr=p.As(&p1);if(SUCCEEDED(hr))hr=p1->OpenSharedResource1(info.shared_texture_handle,IID_PPV_ARGS(&raw));
   if(FAILED(hr))hr=p->OpenSharedResource(info.shared_texture_handle,IID_PPV_ARGS(&raw));
   if(FAILED(hr)||!raw)continue;
   auto candidate=std::make_unique<Preview>(test);
   if(candidate->Init(p.Get(),a.Get(),factory.Get(),raw.Get()))preview=std::move(candidate);
   return;
  }
 }
private:
 bool test;IMPLEMENT_REFCOUNTING(Client);
};
int main(int argc,char**argv){
 CefMainArgs args(GetModuleHandleW(nullptr));int child=CefExecuteProcess(args,nullptr,nullptr);if(child>=0)return child;
 const bool test=argc>1&&std::string(argv[1])=="--selftest";
 CefSettings settings;settings.no_sandbox=true;settings.windowless_rendering_enabled=true;settings.log_severity=LOGSEVERITY_ERROR;
 if(!CefInitialize(args,settings,nullptr,nullptr))return 1;
 CefWindowInfo wi;wi.SetAsWindowless(nullptr);wi.shared_texture_enabled=true;CefBrowserSettings bs;bs.windowless_frame_rate=30;
 auto client=CefRefPtr<Client>(new Client(test));
 const std::string html=R"(<html><head><meta charset="utf-8"><style>body{margin:0;background:#15191f;color:#e9edf1;font:16px Arial;overflow:hidden}.marker{position:absolute;top:0;left:0;width:24px;height:24px;background:#a06030}.panel{position:absolute;left:38px;right:38px;top:43px;bottom:39px;border:1px solid #374252;background:#20262e;padding:24px;box-sizing:border-box}h1{margin:0;color:#b5f16e;font-size:25px}p{color:#c5cbd3;line-height:1.5}.keys{margin-top:24px;padding:14px;border:1px solid #47525e;color:#b5f16e}small{color:#9babbc}</style></head><body><div class="marker"></div><section class="panel"><h1>NEXT OVERLAY &#183; D3D11</h1><p>Cooperative visual validation<br>Same CEF 128 GPU frame, two owned surfaces.</p><div class="keys">F2 &nbsp; Hook &nbsp;&nbsp; F3 &nbsp; Desktop &nbsp;&nbsp; Esc &nbsp; Close</div><p><small>Local synthetic test only &#183; no real game attached</small></p></section></body></html>)";
 const std::string url="data:text/html,"+CefURIEncode(html,false).ToString();
 bool started=CefBrowserHost::CreateBrowser(wi,client,url,bs,nullptr,nullptr);auto until=std::chrono::steady_clock::now()+std::chrono::seconds(15);
 while(started&&!client->preview&&std::chrono::steady_clock::now()<until&&!quit){CefDoMessageLoopWork();Pump();std::this_thread::sleep_for(std::chrono::milliseconds(10));}
 bool ok=client->preview!=nullptr;
 if(ok){
  std::printf("Preview: CEF initial exact marker verified, callbacks=%u\n",client->callbacks);
  if(test){for(unsigned i=0;i<6&&ok;++i){ok=client->preview->ToHook()&&client->preview->ToDesktop();Pump();}std::printf("Preview selftest switches=%u verified=%d\n",client->preview->switches,ok);}
  else{while(!quit&&ok){CefDoMessageLoopWork();Pump();const int k=key;key=0;if(k==2||(k==1&&!client->preview->IsHook())){if(!client->preview->IsHook())client->preview->ToHook();}else if(k==3||(k==1&&client->preview->IsHook())){if(client->preview->IsHook())client->preview->ToDesktop();}ok=client->preview->RenderCurrent();std::this_thread::sleep_for(std::chrono::milliseconds(32));}}
 }
 client->preview.reset();if(client->browser)client->browser->GetHost()->CloseBrowser(true);
 until=std::chrono::steady_clock::now()+std::chrono::seconds(4);
 while(started&&!client->closed&&std::chrono::steady_clock::now()<until){CefDoMessageLoopWork();Pump();std::this_thread::sleep_for(std::chrono::milliseconds(10));}
 if(started&&!client->closed)return 2;client=nullptr;CefShutdown();return ok?0:1;
}
