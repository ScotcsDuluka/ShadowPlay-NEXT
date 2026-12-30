#define UNICODE
#define _UNICODE
#define WIN32_LEAN_AND_MEAN
#include <windows.h>
#include <commctrl.h>
#include <shellapi.h>
#include <objbase.h>
#include <objidl.h>
#include <ole2.h>
#include <gdiplus.h>
#include <cstring>
#include <string>
#include <algorithm>
#pragma comment(lib,"user32.lib")
#pragma comment(lib,"gdi32.lib")
#pragma comment(lib,"comctl32.lib")
#pragma comment(lib,"gdiplus.lib")
#pragma comment(lib,"ole32.lib")
#pragma comment(lib,"shell32.lib")

static const int kW=900,kH=590;
static HWND win,backButton,nextButton,cancelButton;
static int page=0,percent=0,dpi=96;
static HFONT bodyFont,titleFont,smallFont,brandFont,mediumFont;
static const COLORREF dark=RGB(21,22,23),green=RGB(118,185,0),bright=RGB(155,213,50),
    white=RGB(255,255,255), ink=RGB(24,28,30), muted=RGB(88,94,100), line=RGB(221,225,227), footer=RGB(245,246,247);
static ULONG_PTR gdipToken;static Gdiplus::Image* brand;static IStream* brandStream;
static bool rendering=false;
static int S(int n){return MulDiv(n,dpi,96);}
static RECT R(int x,int y,int w,int h){RECT r={S(x),S(y),S(x+w),S(y+h)};return r;}
static void Fill(HDC dc,RECT rc,COLORREF c){HBRUSH b=CreateSolidBrush(c);FillRect(dc,&rc,b);DeleteObject(b);}
static HFONT Font(int pt, int weight){return CreateFontW(-MulDiv(pt,dpi,72),0,0,0,weight,FALSE,FALSE,FALSE,DEFAULT_CHARSET,OUT_DEFAULT_PRECIS,CLIP_DEFAULT_PRECIS,CLEARTYPE_QUALITY,DEFAULT_PITCH|FF_DONTCARE,L"Segoe UI");}
static void Txt(HDC dc,const wchar_t* text,int x,int y,int w,int h,HFONT font,COLORREF color,UINT flags=DT_LEFT|DT_TOP|DT_NOPREFIX){
  RECT r=R(x,y,w,h);auto old=SelectObject(dc,font);SetBkMode(dc,TRANSPARENT);SetTextColor(dc,color);DrawTextW(dc,text,-1,&r,flags);SelectObject(dc,old);
}
static void Line(HDC dc,int x,int y,int w,COLORREF c){Fill(dc,R(x,y,w,1),c);}
static void Card(HDC dc,int x,int y,int w,int h,const wchar_t* heading,const wchar_t* detail) {
  Fill(dc,R(x,y,w,h),RGB(246,247,248));Fill(dc,R(x,y,3,h),green);
  Txt(dc,heading,x+14,y+9,w-28,24,mediumFont,ink);
  Txt(dc,detail,x+14,y+34,w-28,h-34,bodyFont,muted,DT_LEFT|DT_TOP|DT_WORDBREAK|DT_NOPREFIX);
}
static void Paint(HWND h,HDC dc){
  RECT rc;GetClientRect(h,&rc);Fill(dc,rc,white);
  Fill(dc,R(0,0,kW,205),dark);
  if(brand){Gdiplus::Graphics g(dc);g.SetInterpolationMode(Gdiplus::InterpolationModeHighQualityBicubic);int sw=brand->GetWidth(),sh=brand->GetHeight(),crop=(std::min)(sh,sw*204/kW);g.DrawImage(brand,Gdiplus::Rect(0,0,S(kW),S(204)),0,(sh-crop)/2,sw,crop,Gdiplus::UnitPixel);}
  Txt(dc,L"Installer",40,60,440,65,brandFont,white);
  Txt(dc,L"CBT1  /  WINDOWS X64",42,126,450,27,mediumFont,bright);
  Fill(dc,R(0,202,kW,3),green);POINT previousOrigin;SetViewportOrgEx(dc,0,S(100),&previousOrigin);

  // Flatten the wizard into one horizontal journey rather than duplicating
  // product branding, page title and a large left navigation rail.
  Fill(dc,R(0,105,kW,54),RGB(247,248,249));
  const wchar_t* names[]={L"01  Welcome",L"02  Installation",L"03  Complete"};
  int active=page==0?0:page==3?2:1;
  for(int i=0;i<3;i++){
     int x=32+i*286;
     Txt(dc,names[i],x,118,265,28,mediumFont,i==active?ink:(i<active?RGB(74,120,0):muted),DT_LEFT|DT_SINGLELINE|DT_VCENTER|DT_NOPREFIX);
     Fill(dc,R(x,154,264,3),i<=active?green:line);
  }
  if(page==0) {
    Txt(dc,L"Welcome",32,181,836,43,titleFont,ink);
    Txt(dc,L"Set up ShadowPlay NEXT CBT1 on your Windows PC.",34,230,830,36,bodyFont,muted);
    Card(dc,34,280,830,80,L"Ready when you are",L"Review the installation location and follow the setup wizard.");
    Txt(dc,L"Click Next to continue.",34,380,830,26,bodyFont,ink);
  }else if(page==1){
    Txt(dc,L"Installation details",32,181,836,43,titleFont,ink);
    Txt(dc,L"The selected release will be installed to the location below.",34,230,830,34,bodyFont,muted);
    Card(dc,34,271,830,72,L"Destination",L"C:\\Program Files\\ShadowPlay NEXT");
    Txt(dc,L"Version channel: CBT1   |   Platform: Windows x64",34,364,830,29,bodyFont,muted);
  }else if(page==2){
    Txt(dc,L"Installation in progress",32,181,836,43,titleFont,ink);
    Txt(dc,L"Please wait while the preview runs through the setup steps.",34,230,830,34,bodyFont,muted);
    Fill(dc,R(34,276,830,15),line);Fill(dc,R(34,276,830*percent/100,15),green);
    std::wstring p=std::to_wstring(percent)+L"%";
    Txt(dc,p.c_str(),34,303,110,26,mediumFont,RGB(74,120,0));
    const wchar_t* d=percent<25?L"Preparing preview...":percent<65?L"Previewing package extraction...":percent<90?L"Previewing component setup...":L"Completing preview...";
    Txt(dc,d,34,342,830,30,bodyFont,muted);
  }else{
    Txt(dc,L"You're all set",32,181,836,43,titleFont,ink);
    Txt(dc,L"The setup interface has completed its preview flow.",34,230,830,34,bodyFont,muted);
    Fill(dc,R(34,274,830,83),RGB(240,246,235));
    Txt(dc,L"\u2713",53,287,62,53,brandFont,RGB(74,120,0),DT_LEFT|DT_SINGLELINE|DT_VCENTER|DT_NOPREFIX);
    Txt(dc,L"Preview completed",113,284,727,29,mediumFont,ink);
    Txt(dc,L"No application files or system settings were changed.",113,316,727,31,bodyFont,muted);
    Txt(dc,L"Click Finish to close Setup.",34,381,830,25,bodyFont,ink);
  }
  Fill(dc,R(0,420,kW,70),footer);Line(dc,0,420,kW,line);
  Txt(dc,L"UI PREVIEW  /  NO APPLICATION PAYLOAD",20,441,370,25,smallFont,muted,DT_LEFT|DT_SINGLELINE|DT_VCENTER|DT_NOPREFIX);SetViewportOrgEx(dc,previousOrigin.x,previousOrigin.y,nullptr);
}
static void PaintBuffered(HWND h, HDC dc, const RECT& update) {
  RECT rc; GetClientRect(h,&rc);
  HDC mem=CreateCompatibleDC(dc);HBITMAP bitmap=mem?CreateCompatibleBitmap(dc,rc.right,rc.bottom):nullptr;
  if(!mem||!bitmap){if(bitmap)DeleteObject(bitmap);if(mem)DeleteDC(mem);Paint(h,dc);return;}
  HGDIOBJ old=SelectObject(mem,bitmap);
  Paint(h,mem);
  BitBlt(dc,update.left,update.top,update.right-update.left,update.bottom-update.top,mem,update.left,update.top,SRCCOPY);
  SelectObject(mem,old);DeleteObject(bitmap);DeleteDC(mem);
}
static void Place(HWND h,int x,int y,int w,int ht){SetWindowPos(h,nullptr,S(x),S(y),S(w),S(ht),SWP_NOZORDER|SWP_NOACTIVATE);}
static void SetPage(int n){
  page=n;if(n==2){percent=0;}else KillTimer(win,1);
  
  ShowWindow(backButton,n==1?SW_SHOW:SW_HIDE);
  ShowWindow(cancelButton,n==3?SW_HIDE:SW_SHOW);
  EnableWindow(nextButton,n!=2);
  SetWindowTextW(nextButton,n==0?L"&Next >":n==1?L"&Preview Install":n==2?L"Installing...":L"&Finish");
  InvalidateRect(win,nullptr,FALSE);UpdateWindow(win);
}
static LRESULT CALLBACK WndProc(HWND h,UINT msg,WPARAM w,LPARAM l){
  if(msg==WM_CREATE){
    win=h;InitCommonControls();
    auto button=[&](int id,const wchar_t* label,DWORD style){HWND b=CreateWindowExW(0,L"BUTTON",label,WS_CHILD|WS_VISIBLE|WS_TABSTOP|style,0,0,0,0,h,(HMENU)(INT_PTR)id,GetModuleHandleW(nullptr),nullptr);SendMessageW(b,WM_SETFONT,(WPARAM)bodyFont,TRUE);return b;};
    backButton=button(101,L"< &Back",BS_PUSHBUTTON);nextButton=button(102,L"&Next >",BS_DEFPUSHBUTTON);cancelButton=button(103,L"Cancel",BS_PUSHBUTTON);
    
    Place(backButton,557,538,91,34);Place(nextButton,658,538,132,34);Place(cancelButton,800,538,80,34);
    SetPage(0);
    return 0;
  }
  if(msg==WM_PAINT){PAINTSTRUCT ps;HDC dc=BeginPaint(h,&ps);PaintBuffered(h,dc,ps.rcPaint);EndPaint(h,&ps);return 0;}
  if(msg==WM_ERASEBKGND)return 1;
  if(msg==WM_COMMAND){
    if(LOWORD(w)==101&&page==1)SetPage(0);
    else if(LOWORD(w)==102){if(page==0)SetPage(1);else if(page==1){SetPage(2);SetTimer(h,1,45,nullptr);}else if(page==3)DestroyWindow(h);}
    else if(LOWORD(w)==103)DestroyWindow(h);
    return 0;
  }
  if(msg==WM_TIMER&&w==1){percent=(std::min)(100,percent+2);RECT dirty=R(32,372,836,103);InvalidateRect(h,&dirty,FALSE);if(percent>=100)SetPage(3);return 0;}
  if(msg==WM_CLOSE){DestroyWindow(h);return 0;}
  if(msg==WM_DESTROY){PostQuitMessage(0);return 0;}
  return DefWindowProcW(h,msg,w,l);
}
static bool LoadBrand(HINSTANCE h){
  HRSRC resource=FindResourceW(h,MAKEINTRESOURCEW(201),RT_RCDATA);if(!resource)return false;
  DWORD size=SizeofResource(h,resource);const void* raw=LockResource(LoadResource(h,resource));if(!raw||!size)return false;
  HGLOBAL mem=GlobalAlloc(GMEM_MOVEABLE,size);if(!mem)return false;void* p=GlobalLock(mem);memcpy(p,raw,size);GlobalUnlock(mem);
  if(FAILED(CreateStreamOnHGlobal(mem,TRUE,&brandStream))){GlobalFree(mem);return false;}
  brand=Gdiplus::Image::FromStream(brandStream);return brand&&brand->GetLastStatus()==Gdiplus::Ok;
}
static bool Snapshot(const std::wstring& path){
  RECT r;GetClientRect(win,&r);HDC dc=GetDC(win),mem=CreateCompatibleDC(dc);HBITMAP bm=CreateCompatibleBitmap(dc,r.right,r.bottom);
  HGDIOBJ old=SelectObject(mem,bm);Paint(win,mem);
  // Window-specific rendering; include child controls rather than the user's desktop.
  for(HWND c=GetWindow(win,GW_CHILD);c;c=GetWindow(c,GW_HWNDNEXT))if(IsWindowVisible(c)){
     RECT cr;GetWindowRect(c,&cr);POINT pt={cr.left,cr.top};ScreenToClient(win,&pt);
     int saved=SaveDC(mem);SetViewportOrgEx(mem,pt.x,pt.y,nullptr);SendMessageW(c,WM_PRINT,(WPARAM)mem,PRF_CLIENT|PRF_NONCLIENT|PRF_ERASEBKGND|PRF_CHILDREN);RestoreDC(mem,saved);
  }
  Gdiplus::Bitmap b(bm,nullptr);
  CLSID png={0x557cf406,0x1a04,0x11d3,{0x9a,0x73,0x00,0x00,0xf8,0x1e,0xf3,0x2e}};
  bool ok=b.Save(path.c_str(),&png,nullptr)==Gdiplus::Ok;
  SelectObject(mem,old);DeleteObject(bm);DeleteDC(mem);ReleaseDC(win,dc);return ok;
}
int WINAPI wWinMain(HINSTANCE inst,HINSTANCE,LPWSTR,int show){
  SetProcessDPIAware();HDC dc=GetDC(nullptr);dpi=GetDeviceCaps(dc,LOGPIXELSX);ReleaseDC(nullptr,dc);
  Gdiplus::GdiplusStartupInput input;Gdiplus::GdiplusStartup(&gdipToken,&input,nullptr);
  LoadBrand(inst);bodyFont=Font(11,FW_NORMAL);titleFont=Font(19,FW_SEMIBOLD);smallFont=Font(9,FW_SEMIBOLD);brandFont=Font(28,FW_BOLD);mediumFont=Font(11,FW_SEMIBOLD);
  INITCOMMONCONTROLSEX ic={sizeof(ic),ICC_PROGRESS_CLASS|ICC_STANDARD_CLASSES};InitCommonControlsEx(&ic);
  WNDCLASSEXW wc={sizeof(wc)};wc.lpfnWndProc=WndProc;wc.hInstance=inst;wc.lpszClassName=L"NEXTSetupStandardPreview";wc.hCursor=LoadCursorW(nullptr,IDC_ARROW);wc.hIcon=LoadIconW(inst,MAKEINTRESOURCEW(101));RegisterClassExW(&wc);
  DWORD style=WS_OVERLAPPED|WS_CAPTION|WS_SYSMENU|WS_MINIMIZEBOX|WS_CLIPCHILDREN;RECT r={0,0,S(kW),S(kH)};AdjustWindowRect(&r,style,FALSE);
  int ww=r.right-r.left,hh=r.bottom-r.top;
  HWND h=CreateWindowExW(0,wc.lpszClassName,L"ShadowPlay NEXT Setup — UI Preview",style,(GetSystemMetrics(SM_CXSCREEN)-ww)/2,(GetSystemMetrics(SM_CYSCREEN)-hh)/2,ww,hh,nullptr,nullptr,inst,nullptr);
  if(!h)return 1;
  int argc=0;LPWSTR* argv=CommandLineToArgvW(GetCommandLineW(),&argc);
  if(argc==3&&std::wstring(argv[1])==L"--self-test"){
    std::wstring dir=argv[2];CreateDirectoryW(dir.c_str(),nullptr);ShowWindow(h,SW_SHOWNOACTIVATE);UpdateWindow(h);
    if(page!=0||!Snapshot(dir+L"\\standard-preview-0.png"))return 2;
    SendMessageW(h,WM_COMMAND,102,0);if(page!=1)return 2;
    SendMessageW(h,WM_COMMAND,101,0);if(page!=0)return 2;
    SendMessageW(h,WM_COMMAND,102,0);if(page!=1||!Snapshot(dir+L"\\standard-preview-1.png"))return 2;
    SendMessageW(h,WM_COMMAND,102,0);if(page!=2)return 2;
    percent=60;UpdateWindow(h);SendMessageW(h,WM_TIMER,1,0);RECT dirty;if(!GetUpdateRect(h,&dirty,FALSE)||dirty.top<S(372)||dirty.bottom>S(475))return 5;UpdateWindow(h);if(!Snapshot(dir+L"\\standard-preview-2.png"))return 2;
    for(int i=0;i<20&&page==2;i++)SendMessageW(h,WM_TIMER,1,0);
    if(page!=3||!Snapshot(dir+L"\\standard-preview-3.png"))return 2;
    DestroyWindow(h);LocalFree(argv);return page==3?0:3;
  }
  if(argc!=1){LocalFree(argv);DestroyWindow(h);return 4;}LocalFree(argv);
  ShowWindow(h,show);UpdateWindow(h);SetFocus(nextButton);
  MSG m;while(GetMessageW(&m,nullptr,0,0)>0){if(!IsDialogMessageW(h,&m)){TranslateMessage(&m);DispatchMessageW(&m);}}
  delete brand;if(brandStream)brandStream->Release();DeleteObject(bodyFont);DeleteObject(titleFont);DeleteObject(smallFont);DeleteObject(brandFont);DeleteObject(mediumFont);Gdiplus::GdiplusShutdown(gdipToken);return 0;
}