#include "telemetry.hpp"
#include <dwmapi.h>
#include <string>
#include <cstdio>
#pragma comment(lib,"dwmapi.lib")
#pragma comment(lib,"user32.lib")
#pragma comment(lib,"gdi32.lib")

namespace {
using namespace viewer;
using std::wstring;
constexpr int width=400;
constexpr COLORREF bg=RGB(17,20,24), ink=RGB(244,247,249), muted=RGB(163,175,185),
    green=RGB(159,232,80), line=RGB(47,54,62), cyan=RGB(109,212,235);
Snapshot data;
Sampler* sampler;
Output* output;
unsigned selected=0;
bool pinned=false;
int dpi=96;
HFONT fonts[3]{};
std::array<float,60> cpuHistory{},gpuHistory{};
int px(int v){ return MulDiv(v,dpi,96); }
wstring number(float value,const wchar_t* unit=L"",int decimals=0){
    if(!std::isfinite(value) || value<0 || value>1e9f) return L"N/A";
    wchar_t buf[48];
    swprintf_s(buf,L"%.*f%s",decimals,value,unit);
    return buf;
}
wstring memory(float used,float total){
    if(total<=0 || used<0) return L"N/A";
    return number(used/1024,L"",1)+L" / "+number(total/1024,L" GiB",1);
}
wstring wide(const char* source){
    wchar_t text[128]{};
    MultiByteToWideChar(CP_UTF8,0,source,-1,text,128);
    return text;
}
bool sharedRow(){return data.gpu[selected].sharedTotalMiB>0;}
int height(){return 441+(sharedRow()?27:0)+(data.game.pid && data.game.data.label[0]?34:0);}
void resize(HWND window){
    RECT r{0,0,px(width),px(height())};
    AdjustWindowRectExForDpi(&r,DWORD(GetWindowLongPtrW(window,GWL_STYLE)),FALSE,0,dpi);
    SetWindowPos(window,nullptr,0,0,r.right-r.left,r.bottom-r.top,SWP_NOMOVE|SWP_NOZORDER|SWP_NOACTIVATE);
}
void setFonts(int newDpi){
    dpi=newDpi;
    for(int i=0;i<3;i++){
        if(fonts[i]) DeleteObject(fonts[i]);
        fonts[i]=CreateFontW(-px(i==2?25:i?16:13),0,0,0,i?600:500,0,0,0,DEFAULT_CHARSET,
            0,0,CLEARTYPE_QUALITY,0,L"Segoe UI");
    }
}
void update(HWND window){
    int prior=height();
    data=sampler->sample();
    output->write(data);
    if(selected>=data.count) selected=0;
    auto push=[](auto& history,float v){
        std::move(history.begin()+1,history.end(),history.begin());
        history.back()=v;
    };
    push(cpuHistory,data.cpu);
    push(gpuHistory,data.gpu[selected].usage);
    if(height()!=prior) resize(window);
    InvalidateRect(window,nullptr,FALSE);
}
void paint(HWND window){
    PAINTSTRUCT ps;
    HDC target=BeginPaint(window,&ps), dc=CreateCompatibleDC(target);
    RECT area; GetClientRect(window,&area);
    auto buffer=CreateCompatibleBitmap(target,area.right,area.bottom);
    auto old=SelectObject(dc,buffer);
    auto fill=[&](int x,int y,int w,int h,COLORREF color){
        RECT r{px(x),px(y),px(x+w),px(y+h)};
        SetDCBrushColor(dc,color); FillRect(dc,&r,(HBRUSH)GetStockObject(DC_BRUSH));
    };
    SetBkMode(dc,TRANSPARENT);
    auto text=[&](int x,int y,int w,const wstring& s,int font=0,COLORREF color=ink,bool right=false){
        RECT r{px(x),px(y),px(x+w),px(y+(font==2?36:22))};
        SelectObject(dc,fonts[font]); SetTextColor(dc,color);
        DrawTextW(dc,s.c_str(),-1,&r,DT_SINGLELINE|DT_VCENTER|DT_END_ELLIPSIS|DT_NOPREFIX|(right?DT_RIGHT:DT_LEFT));
    };
    auto graph=[&](int x,int y,auto& history,COLORREF color){
        fill(x,y+23,178,1,line);
        for(int i=0;i<60;i++) if(history[i]>=0){
            int h=1+int(std::clamp(history[i],0.f,100.f)*.22f);
            fill(x+i*3,y+24-h,2,h,color);
        }
    };
    fill(0,0,width,height(),bg);
    fill(18,21,6,6,green);
    text(32,12,200,L"LIVE   /   PERFORMANCE",0,green);
    text(240,12,142,pinned?L"Unpin":L"Always on top",0,pinned?green:muted,true);
    const auto& m=data.game.data;
    auto tile=[&](int x,const wchar_t* label,const wstring& value,COLORREF color){
        text(x,46,114,label,0,muted);
        text(x,67,114,value,2,color);
    };
    tile(18,L"FPS",number(m.fps),green);
    tile(141,L"1% LOW",number(m.low1),ink);
    tile(264,L"FRAME TIME",number(m.frameMs,L" ms",1),ink);
    text(18,107,364,data.game.pid?L"SDK  /  PID "+std::to_wstring(data.game.pid)+L"     Render  "+number(m.renderMs,L" ms",1):L"Waiting for game or app statistics",0,muted);
    fill(18,141,364,1,line);
    auto& g=data.gpu[selected];
    text(18,152,274,g.name[0]?wide(g.name):L"GPU unavailable",1);
    text(292,152,90,L"GPU "+std::to_wstring(selected)+(data.count>1?L"   >":L""),0,green,true);
    text(18,185,177,L"GPU   "+number(g.usage,L"%"),1,green);
    text(204,185,177,L"CPU   "+number(data.cpu,L"%"),1,cyan);
    graph(18,214,gpuHistory,green);graph(204,214,cpuHistory,cyan);
    auto row=[&](int x,int y,int w,const wstring& name,const wstring& val){
        text(x,y,w/2,name,0,muted);
        text(x+w/2,y,w-w/2,val,0,ink,true);
    };
    row(18,249,177,L"GPU clock",number(g.clock,L" MHz"));
    row(204,249,178,L"CPU est.",number(data.mhz,L" MHz"));
    row(18,276,177,L"GPU temp",number(g.temp,L" \u00b0C"));
    row(204,276,178,L"VRAM clock",number(g.memoryClock,L" MHz"));
    row(18,303,177,L"Power",number(g.watts,L" W",1));
    row(204,303,178,L"Fan",number(g.fanPercent,L"%"));
    fill(18,336,364,1,line);
    row(18,346,364,L"VRAM",memory(g.usedMiB,g.totalMiB));
    row(18,373,364,L"System RAM",memory(data.usedMiB,data.totalMiB));
    if(sharedRow()) row(18,400,364,L"Shared GPU memory",memory(g.sharedUsedMiB,g.sharedTotalMiB));
    const int rangeY=sharedRow()?427:400;
    row(18,rangeY,177,L"Min FPS",number(m.minFps));
    row(204,rangeY,178,L"Max FPS",number(m.maxFps));
    if(data.game.pid && m.label[0]) row(18,height()-43,364,wide(m.label),number(m.custom,L"",2));
    BitBlt(target,0,0,area.right,area.bottom,dc,0,0,SRCCOPY);
    SelectObject(dc,old); DeleteObject(buffer); DeleteDC(dc); EndPaint(window,&ps);
}
LRESULT CALLBACK proc(HWND w,UINT msg,WPARAM wp,LPARAM lp){
    switch(msg){
    case WM_PAINT:paint(w);return 0;
    case WM_TIMER:update(w);return 0;
    case WM_DPICHANGED:{
        setFonts(HIWORD(wp));auto r=reinterpret_cast<RECT*>(lp);
        SetWindowPos(w,nullptr,r->left,r->top,0,0,SWP_NOSIZE|SWP_NOZORDER|SWP_NOACTIVATE);
        resize(w);return 0;
    }
    case WM_LBUTTONUP:{
        int x=LOWORD(lp),y=HIWORD(lp);
        if(y<=px(44)&&x>=px(240)){
            pinned=!pinned;SetWindowPos(w,pinned?HWND_TOPMOST:HWND_NOTOPMOST,0,0,0,0,SWP_NOMOVE|SWP_NOSIZE|SWP_NOACTIVATE);
        }else if(y>=px(142)&&y<px(181)&&data.count>1){
            selected=(selected+1)%data.count;gpuHistory.fill(-1);resize(w);
        }
        InvalidateRect(w,nullptr,FALSE);return 0;
    }
    case WM_DESTROY:PostQuitMessage(0);return 0;
    }
    return DefWindowProcW(w,msg,wp,lp);
}
}
int WINAPI wWinMain(HINSTANCE instance,HINSTANCE,PWSTR args,int show){
    using namespace viewer;
    HANDLE owner=CreateMutexW(nullptr,FALSE,L"Local\\Duluka.NEXT.Stats.Owner.1");
    if(!owner) return 2;
    const bool existing=GetLastError()==ERROR_ALREADY_EXISTS;
    const auto length=wcsspn(args,L" \t");
    args+=length;
    const bool hidden=wcsncmp(args,L"--overlay",9)==0 && args[9+wcsspn(args+9,L" \t")]==0;
    HANDLE reveal=CreateEventW(nullptr,FALSE,FALSE,L"Local\\Duluka.NEXT.Stats.Reveal.1");
    if(!reveal) return 2;
    if(existing){
        if(!hidden){
            HWND prior=FindWindowW(L"DulukaNextStatistics",nullptr);
            if(prior){ShowWindow(prior,SW_RESTORE);SetForegroundWindow(prior);}
            else SetEvent(reveal);
        }
        return 0;
    }
    Output out; if(!out.ready())return 3;
    Sampler sensors;
    output=&out;sampler=&sensors;
    if(hidden){
        // NEXT Helper renews this auto-reset event while PerfMon is enabled.
        HANDLE pulse=CreateEventW(nullptr,FALSE,FALSE,L"Local\\Duluka.NEXT.Stats.Pulse.1");
        if(!pulse) return 4;
        auto last=GetTickCount64();
        while(GetTickCount64()-last<6000){
            out.write(sensors.sample());
            if(WaitForSingleObject(reveal,500)==WAIT_OBJECT_0){show=SW_SHOWNORMAL;break;}
            if(WaitForSingleObject(pulse,0)==WAIT_OBJECT_0) last=GetTickCount64();
        }
        CloseHandle(pulse);
        if(GetTickCount64()-last>=6000)return 0;
    }
    CloseHandle(reveal);
    SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
    cpuHistory.fill(-1);gpuHistory.fill(-1);
    setFonts(GetDpiForSystem());
    WNDCLASSW wc{};wc.lpfnWndProc=proc;wc.hInstance=instance;wc.lpszClassName=L"DulukaNextStatistics";
    wc.hCursor=LoadCursor(nullptr,IDC_ARROW);wc.hIcon=LoadIconW(instance,MAKEINTRESOURCEW(1));
    if(!RegisterClassW(&wc))return 5;
    HWND w=CreateWindowW(wc.lpszClassName,L"NEXT  /  SDK Viewer",WS_OVERLAPPED|WS_CAPTION|WS_SYSMENU|WS_MINIMIZEBOX,
        CW_USEDEFAULT,CW_USEDEFAULT,px(width),px(460),nullptr,nullptr,instance,nullptr);
    if(!w)return 6;
    BOOL dark=TRUE;DwmSetWindowAttribute(w,20,&dark,sizeof dark);
    setFonts(GetDpiForWindow(w));
    resize(w);update(w);SetTimer(w,1,500,nullptr);
    ShowWindow(w,show);
    MSG msg;
    while(GetMessageW(&msg,nullptr,0,0)>0){TranslateMessage(&msg);DispatchMessageW(&msg);}
    for(auto f:fonts)DeleteObject(f);
    CloseHandle(owner);
    return 0;
}
