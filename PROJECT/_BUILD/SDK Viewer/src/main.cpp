#include "telemetry.hpp"
#include "../include/next_interval.hpp"
#include <atomic>
#include <shellapi.h>
#pragma comment(lib,"shell32.lib")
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
CpuSnapshot cpu;
bool details=false, cores=false;
unsigned page=0;
std::atomic<DWORD> interval{500};
struct Schedule {
    HANDLE handles[5]{};
    Schedule(){
        for(unsigned i=0;i<4;i++)handles[i+1]=CreateEventW(nullptr,FALSE,FALSE,intervalEvents[i]);
    }
    ~Schedule(){for(unsigned i=1;i<5;i++)if(handles[i])CloseHandle(handles[i]);}
    bool wait(HANDLE end,ULONGLONG start){
        handles[0]=end;
        const DWORD ms=interval.load();
        for(;;){
            const auto elapsed=GetTickCount64()-start;
            const DWORD result=WaitForMultipleObjects(5,handles,FALSE,elapsed<ms?ms-DWORD(elapsed):1);
            if(result==WAIT_TIMEOUT)return true;
            if(result<1 || result>4)return false;
            const DWORD requested=intervals[result-1];
            if(requested!=ms){
                interval=requested;
                return true;
            }
            // A repeated setting is not a request for another GPU power read.
            // Keep the original deadline even under repeated notifications.
            if(GetTickCount64()-start>=ms)return true;
        }
    }
};
std::mutex sampleMutex;
Snapshot pending;
CpuSnapshot pendingCpu;
bool coreMaxShown=false,pendingCoreMax=false;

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
int height(){return details?468:468+(sharedRow()?27:0)+(data.game.pid && data.game.data.label[0]?34:0);}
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
    {std::lock_guard<std::mutex> guard(sampleMutex);data=pending;cpu=pendingCpu;coreMaxShown=pendingCoreMax;}
    if(selected>=data.count) selected=0;
    auto push=[](auto& history,float v){
        std::move(history.begin()+1,history.end(),history.begin());
        history.back()=v;
    };
    push(cpuHistory,data.cpu);
    push(gpuHistory,data.gpu[selected].usage);
    if(height()!=prior) resize(window);
    if(!IsIconic(window))InvalidateRect(window,nullptr,FALSE);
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
    text(32,12,128,details?L"<  Dashboard":L"CPU details  >",0,green);
    text(160,12,74,std::to_wstring(interval.load())+L" ms",0,cyan,true);
    text(240,12,142,pinned?L"Unpin":L"Always on top",0,pinned?green:muted,true);
    if(details){
        auto count=[](unsigned v)->wstring{return v?std::to_wstring(v):L"N/A";};
        text(18,43,364,cpu.name[0]?wide(cpu.name):L"N/A",1);
        wstring vendor=cpu.vendor==1?L"Intel":cpu.vendor==2?L"AMD":L"N/A";
        text(18,70,364,vendor+L"    "+count(cpu.sockets)+L" sockets    "+count(cpu.cores)+L" cores    "+count(cpu.threads)+L" threads");
        text(18,94,364,L"L2 / L3   "+count(cpu.l2KiB)+L" / "+count(cpu.l3KiB)+L" KiB");
        text(18,118,364,L"Base   "+number(cpu.nominalMHz,L" MHz")+L"     Est. effective   "+number(effectiveMHz(cpu),L" MHz"));
        text(18,142,364,wstring(coreMaxShown?L"Core Max   ":L"CPU temp   ")+number(cpu.tempC,L" \u00b0C",1)+L"     Package   "+number(cpu.packageW,L" W",1));
        text(18,166,364,L"Core   "+number(cpu.coreV,L" V",3)+L"     Fan   "+number(cpu.fanRpm,L" RPM"));
        fill(18,196,364,1,line);
        CpuThread grouped[128]{};
        const auto total=cores?coreRows(cpu,grouped):cpu.count;
        text(18,201,126,cores?L"Group / Core":L"Group / Core / LP",0,cyan);
        text(145,201,65,L"Busy",0,cyan,true);
        text(215,201,72,L"Active",0,cyan,true);
        text(290,201,90,L"Eff. MHz",0,cyan,true);
        if(page>=total)page=0;
        for(unsigned i=page;i<total && i<page+9;i++){
            const auto& t=cores?grouped[i]:cpu.logical[i];int y=226+int(i-page)*22;
            text(18,y,126,std::to_wstring(t.group)+L" / "+(t.core==255?L"?":std::to_wstring(t.core))+(cores?L"":L" / "+std::to_wstring(t.index)));
            text(145,y,65,number(t.busy,L"%",1),0,ink,true);
            text(215,y,72,number(t.mhz),0,ink,true);
            text(290,y,90,number(effectiveMHz(t)),0,cyan,true);
        }
        text(18,434,158,cores?L"Show threads":L"Show cores",0,cyan);
        text(180,434,202,total?count(page+1)+L" - "+count(std::min(page+9,total))+L" / "+count(total)+(total>9?L"    Next >":L""):L"N/A",0,green,true);
    }else{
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
    row(18,rangeY+27,177,coreMaxShown?L"Core Max":L"CPU temp",number(cpu.tempC,L" \u00b0C",1));
    row(204,rangeY+27,178,L"CPU power",number(cpu.packageW,L" W",1));
    if(data.game.pid && m.label[0]) row(18,height()-43,364,wide(m.label),number(m.custom,L"",2));
    }
    BitBlt(target,0,0,area.right,area.bottom,dc,0,0,SRCCOPY);
    SelectObject(dc,old); DeleteObject(buffer); DeleteDC(dc); EndPaint(window,&ps);
}
LRESULT CALLBACK proc(HWND w,UINT msg,WPARAM wp,LPARAM lp){
    switch(msg){
    case WM_PAINT:paint(w);return 0;
    case WM_APP+1:update(w);return 0;
    case WM_DPICHANGED:{
        setFonts(HIWORD(wp));auto r=reinterpret_cast<RECT*>(lp);
        SetWindowPos(w,nullptr,r->left,r->top,0,0,SWP_NOSIZE|SWP_NOZORDER|SWP_NOACTIVATE);
        resize(w);return 0;
    }
    case WM_LBUTTONUP:{
        int x=LOWORD(lp),y=HIWORD(lp);
        if(y<=px(44)&&x>=px(240)){
            pinned=!pinned;SetWindowPos(w,pinned?HWND_TOPMOST:HWND_NOTOPMOST,0,0,0,0,SWP_NOMOVE|SWP_NOSIZE|SWP_NOACTIVATE);
        }else if(y<=px(44) && x>=px(160)){
            for(unsigned i=0;i<4;i++)if(interval.load()==intervals[i]){
                setUpdateInterval(intervals[(i+1)%4]);break;
            }
        }else if(y<=px(44)){
            details=!details;page=0;resize(w);
        }else if(details){
            if(y>=px(426)){if(x<px(180)){cores=!cores;page=0;}else page+=9;}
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
    (void)args;
    int argc=0;
    auto argv=CommandLineToArgvW(GetCommandLineW(),&argc);
    if(!argv)return 8;
    bool hidden=false,valid=true,wmi=false;
    DWORD requested=0;
    wstring dll;
    for(int i=1;i<argc;i++){
        wstring arg=argv[i];
        if(arg==L"--overlay")hidden=true;
        else if(arg==L"--wmi")wmi=true;
        else if(arg.rfind(L"--interval=",0)==0){
            requested=0;
            for(auto ms:intervals)if(arg.substr(11)==std::to_wstring(ms))requested=ms;
            if(!requested)valid=false;
        }else if(arg.rfind(L"--sensor-dll=",0)==0){
            dll=arg.substr(13);
            if(dll.size()<7 || dll[1]!=L':' || dll[2]!=L'\\' || _wcsicmp(dll.c_str()+dll.size()-4,L".dll"))valid=false;
        }else valid=false;
    }
    LocalFree(argv);
    if(!valid || (wmi && !dll.empty()))return 8;
    if(requested)interval=requested;
    HANDLE reveal=CreateEventW(nullptr,FALSE,FALSE,L"Local\\Duluka.NEXT.Stats.Reveal.1");
    if(!reveal) return 2;
    if(existing){
        if(!dll.empty() || wmi)return 9;
        if(requested && !setUpdateInterval(requested))return 10;
        if(!hidden){
            HWND prior=FindWindowW(L"DulukaNextStatistics",nullptr);
            if(prior){ShowWindow(prior,SW_RESTORE);SetForegroundWindow(prior);}
            else SetEvent(reveal);
        }
        return 0;
    }
    Output out; if(!out.ready())return 3;
    Schedule schedule;
    for(unsigned i=1;i<5;i++)if(!schedule.handles[i])return 10;
    Sampler sensors(true,dll.empty()?nullptr:dll.c_str(),wmi);
    if(!dll.empty() && !sensors.loaded())return 9;

    if(hidden){
        // NEXT Helper renews this auto-reset event while PerfMon is enabled.
        HANDLE pulse=CreateEventW(nullptr,FALSE,FALSE,L"Local\\Duluka.NEXT.Stats.Pulse.1");
        if(!pulse) return 4;
        auto last=GetTickCount64();
        bool openWindow=false;
        // Allow jitter and one missed poll. During the remaining grace period
        // wait on events instead of running the entire sensor stack.
        HANDLE wake[]={reveal,pulse,schedule.handles[1],schedule.handles[2],
                       schedule.handles[3],schedule.handles[4]};
        for(;;){
            const auto start=GetTickCount64();
            out.write(sensors.sample());
            const DWORD previous=interval.load();
            if(!schedule.wait(reveal,start)){openWindow=true;break;}
            const auto now=GetTickCount64();
            // A real interval change starts a new demand window.
            if(WaitForSingleObject(pulse,0)==WAIT_OBJECT_0 || interval.load()!=previous)last=now;
            const auto idle=now-last;
            if(idle<2ull*interval.load())continue;
            const DWORD reason=WaitForMultipleObjects(6,wake,FALSE,idle<6000?DWORD(6000-idle):0);
            if(reason==WAIT_OBJECT_0){openWindow=true;break;}
            if(reason==WAIT_OBJECT_0+1){last=GetTickCount64();continue;}
            if(reason>=WAIT_OBJECT_0+2 && reason<=WAIT_OBJECT_0+5){
                interval=intervals[reason-WAIT_OBJECT_0-2];
                last=GetTickCount64();
                continue;
            }
            break;
        }
        CloseHandle(pulse);
        if(!openWindow)return 0;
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
    resize(w);
    HANDLE stop=CreateEventW(nullptr,TRUE,FALSE,nullptr);
    if(!stop)return 7;
    std::thread collector([&]{
        ULONGLONG start;
        do{
            start=GetTickCount64();
            auto sample=sensors.sample();
            out.write(sample);
            {std::lock_guard<std::mutex> guard(sampleMutex);pending=sample;pendingCpu=sensors.cpu;pendingCoreMax=sensors.hottestCore();}
            PostMessageW(w,WM_APP+1,0,0);
        }while(schedule.wait(stop,start));
    });
    ShowWindow(w,show);
    MSG msg;
    while(GetMessageW(&msg,nullptr,0,0)>0){TranslateMessage(&msg);DispatchMessageW(&msg);}
    SetEvent(stop);collector.join();CloseHandle(stop);
    for(auto f:fonts)DeleteObject(f);
    CloseHandle(owner);
    return 0;
}
