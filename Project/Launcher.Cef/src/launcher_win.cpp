// launcher_win.cpp - see launcher_win.h.
#include "launcher_win.h"

#include <dwmapi.h>
#include <windowsx.h>
#include <algorithm>

#include "launcher_util.h"
#include "launcher_intro.h"

// version.rc resource id of the Launcher icon.
#define IDI_ICON1 101

#ifndef DWMWA_USE_IMMERSIVE_DARK_MODE
#define DWMWA_USE_IMMERSIVE_DARK_MODE 20
#endif
#ifndef DWMWA_WINDOW_CORNER_PREFERENCE
#define DWMWA_WINDOW_CORNER_PREFERENCE 33
#endif
#ifndef DWMWCP_ROUND
#define DWMWCP_ROUND 2
#endif

namespace launcherwin {

namespace {

const wchar_t* kWindowClass = L"NvLauncherHostWindow";

void (*g_close_request_cb)(void) = NULL;
bool g_native_frame = false;
HWND g_browser_child = NULL;
bool g_light_frame = false;
int g_hover_button = 0, g_pressed_button = 0;
HICON g_title_icon = NULL;

int Scale(HWND hwnd, int n) { return MulDiv(n, GetDpiForWindow(hwnd), 96); }
int FrameEdge(HWND hwnd) { return IsZoomed(hwnd) ? 0 : Scale(hwnd,8); }
int TitleHeight(HWND hwnd) { return Scale(hwnd,31); }
RECT WindowLocal(HWND hwnd) { RECT rc={};GetWindowRect(hwnd,&rc);rc.right-=rc.left;rc.bottom-=rc.top;rc.left=rc.top=0;return rc; }
RECT VisibleWindowLocal(HWND hwnd) {
 RECT local=WindowLocal(hwnd);
 if(!IsZoomed(hwnd))return local;
 RECT win={};GetWindowRect(hwnd,&win);MONITORINFO mi={sizeof(mi)};
 if(GetMonitorInfoW(MonitorFromWindow(hwnd,MONITOR_DEFAULTTONEAREST),&mi)){
   RECT visible={};if(IntersectRect(&visible,&win,&mi.rcWork)){
     OffsetRect(&visible,-win.left,-win.top);return visible;
   }
 }
 return local;
}
RECT CaptionButton(HWND hwnd,int id) { RECT rc=VisibleWindowLocal(hwnd);int x=rc.right-Scale(hwnd,1+31*(3-id+1));return {x,rc.top+Scale(hwnd,1),x+Scale(hwnd,31),rc.top+Scale(hwnd,27)}; }
int ButtonAt(HWND hwnd,POINT screen) { RECT wr={};GetWindowRect(hwnd,&wr);POINT p={screen.x-wr.left,screen.y-wr.top};for(int i=1;i<=3;i++){auto r=CaptionButton(hwnd,i);if(PtInRect(&r,p))return i;}return 0; }
void Fill(HDC h,RECT r,COLORREF c) {HBRUSH b=CreateSolidBrush(c);FillRect(h,&r,b);DeleteObject(b);}
void PaintCustomFrame(HWND hwnd) {
  if(!g_native_frame||IsIconic(hwnd))return; HDC dc=GetWindowDC(hwnd);if(!dc)return;
  RECT all=VisibleWindowLocal(hwnd); const int l=all.left,t=all.top,w=all.right,h=all.bottom,e=FrameEdge(hwnd),th=t+TitleHeight(hwnd),line=Scale(hwnd,1);
  COLORREF bg=g_light_frame?RGB(238,238,238):RGB(25,25,25), outline=g_light_frame?RGB(199,199,199):RGB(42,44,45), fg=g_light_frame?RGB(64,64,64):RGB(190,190,190);
  // The client stays native and separate; frame painting never touches CEF content.
  Fill(dc,{l,t,w,th},bg); Fill(dc,{l,th,l+e,h},bg); Fill(dc,{w-e,th,w,h},bg); Fill(dc,{l,h-e,w,h},bg);
  if(!IsZoomed(hwnd)){Fill(dc,{0,0,w,line},outline);Fill(dc,{0,0,line,h},outline);Fill(dc,{w-line,0,w,h},outline);Fill(dc,{0,h-line,w,h},outline);}
  if(g_title_icon)DrawIconEx(dc,l+Scale(hwnd,8),t+Scale(hwnd,7),g_title_icon,Scale(hwnd,16),Scale(hwnd,16),0,NULL,DI_NORMAL);
  wchar_t title[128]={};GetWindowTextW(hwnd,title,128);HFONT font=CreateFontW(-Scale(hwnd,13),0,0,0,FW_NORMAL,FALSE,FALSE,FALSE,DEFAULT_CHARSET,OUT_DEFAULT_PRECIS,CLIP_DEFAULT_PRECIS,CLEARTYPE_QUALITY,DEFAULT_PITCH,L"Segoe UI");HGDIOBJ old=SelectObject(dc,font);SetTextColor(dc,fg);SetBkMode(dc,TRANSPARENT);RECT titleRc={l+Scale(hwnd,33),t+line,w-Scale(hwnd,105),th};DrawTextW(dc,title,-1,&titleRc,DT_SINGLELINE|DT_VCENTER|DT_END_ELLIPSIS|DT_NOPREFIX);SelectObject(dc,old);DeleteObject(font);
  for(int id=1;id<=3;id++){auto r=CaptionButton(hwnd,id);if(g_pressed_button==id||g_hover_button==id){COLORREF hover=g_light_frame?RGB(218,218,218):RGB(36,36,36);if(g_pressed_button==id)hover=g_light_frame?RGB(200,200,200):RGB(50,50,50);Fill(dc,r,hover);}int group=id==3?0:id==2?(IsZoomed(hwnd)?3:1):2;
 int state=g_pressed_button==id?2:g_hover_button==id?1:0;
 int resource=(g_light_frame?130:110)+group*3+state;
 HMODULE body=GetModuleHandleW(L"Launcher.dll");
 HICON glyph=reinterpret_cast<HICON>(LoadImageW(body,MAKEINTRESOURCEW(resource),IMAGE_ICON,Scale(hwnd,25),Scale(hwnd,20),LR_SHARED));
 if(glyph)DrawIconEx(dc,r.left+Scale(hwnd,3),r.top+Scale(hwnd,3),glyph,Scale(hwnd,25),Scale(hwnd,20),0,NULL,DI_NORMAL);
 }
  ReleaseDC(hwnd,dc);
}
void HoverFrame(HWND hwnd,int id) {if(g_hover_button!=id){g_hover_button=id;PaintCustomFrame(hwnd);}}
void ActivateCaptionButton(HWND hwnd,int id){if(id==1)ShowWindow(hwnd,SW_MINIMIZE);else if(id==2)ShowWindow(hwnd,IsZoomed(hwnd)?SW_RESTORE:SW_MAXIMIZE);else if(id==3)PostMessageW(hwnd,WM_CLOSE,0,0);}


LRESULT CALLBACK WndProc(HWND hwnd, UINT msg, WPARAM wparam, LPARAM lparam) {
  switch (msg) {
    case kActivateWindow: {
      if (IsIconic(hwnd)) ShowWindow(hwnd, SW_RESTORE);
      if (!IsWindowVisible(hwnd)) ShowWindow(hwnd, SW_SHOW);
      if (!MonitorFromWindow(hwnd, MONITOR_DEFAULTTONULL)) {
        RECT bounds = {}, work = {};
        if (GetWindowRect(hwnd, &bounds) &&
            SystemParametersInfoW(SPI_GETWORKAREA, 0, &work, 0)) {
          const int x = work.left + (work.right - work.left - (bounds.right - bounds.left)) / 2;
          const int y = work.top + (work.bottom - work.top - (bounds.bottom - bounds.top)) / 2;
          SetWindowPos(hwnd, NULL, x, y, 0, 0, SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE);
        }
      }
      const BOOL active = SetForegroundWindow(hwnd);
      launcherutil::LogLine(active ? "launcher window activated" : "launcher foreground declined");
      return 0;
    }
    case WM_NCCALCSIZE:
      if(g_native_frame){RECT* r=wparam?&reinterpret_cast<NCCALCSIZE_PARAMS*>(lparam)->rgrc[0]:reinterpret_cast<RECT*>(lparam);int e=FrameEdge(hwnd);if(IsZoomed(hwnd)){MONITORINFO mi={sizeof(mi)};RECT visible={};if(GetMonitorInfoW(MonitorFromRect(r,MONITOR_DEFAULTTONEAREST),&mi)&&IntersectRect(&visible,r,&mi.rcWork))*r=visible;}r->left+=e;r->right-=e;r->top+=TitleHeight(hwnd);r->bottom-=e;return 0;}
      // Borderless-with-shadow contract: WS_THICKFRAME keeps the DWM
      // shadow + Win11 rounded corners, and returning 0 (when wParam is
      // TRUE) removes the visible frame area so the client covers the
      // whole window — the page paints edge to edge.
      if (wparam && !g_native_frame) return 0;
      break;
    case WM_NCPAINT:
      if(g_native_frame){PaintCustomFrame(hwnd);return 0;}break;
    case WM_NCACTIVATE:
      if(g_native_frame){PaintCustomFrame(hwnd);return TRUE;}break;
    case WM_NCHITTEST:
      if(g_native_frame){POINT p={GET_X_LPARAM(lparam),GET_Y_LPARAM(lparam)};RECT wr={};GetWindowRect(hwnd,&wr);int x=p.x-wr.left,y=p.y-wr.top,w=wr.right-wr.left,h=wr.bottom-wr.top,b=ButtonAt(hwnd,p);if(b)return b==1?HTMINBUTTON:b==2?HTMAXBUTTON:HTCLOSE;int e=FrameEdge(hwnd);if(e){if(y<e)return x<e?HTTOPLEFT:x>=w-e?HTTOPRIGHT:HTTOP;if(y>=h-e)return x<e?HTBOTTOMLEFT:x>=w-e?HTBOTTOMRIGHT:HTBOTTOM;if(x<e)return HTLEFT;if(x>=w-e)return HTRIGHT;}auto visible=VisibleWindowLocal(hwnd);if(y<visible.top+TitleHeight(hwnd))return HTCAPTION;return HTCLIENT;}break;
    case WM_NCMOUSEMOVE:
      if(g_native_frame){POINT p={GET_X_LPARAM(lparam),GET_Y_LPARAM(lparam)};HoverFrame(hwnd,ButtonAt(hwnd,p));TRACKMOUSEEVENT t={sizeof(t),TME_NONCLIENT|TME_LEAVE,hwnd,0};TrackMouseEvent(&t);if(g_hover_button)return 0;}break;
    case WM_NCMOUSELEAVE:
      if(g_native_frame){HoverFrame(hwnd,0);return 0;}break;
    case WM_NCLBUTTONDOWN:
      if(g_native_frame){POINT p={GET_X_LPARAM(lparam),GET_Y_LPARAM(lparam)};int id=ButtonAt(hwnd,p);if(id){g_pressed_button=id;SetCapture(hwnd);PaintCustomFrame(hwnd);return 0;}}break;
    case WM_MOUSEMOVE:
      if(g_native_frame&&g_pressed_button){POINT p;GetCursorPos(&p);HoverFrame(hwnd,ButtonAt(hwnd,p));return 0;}break;
    case WM_LBUTTONUP: case WM_NCLBUTTONUP:
      if(g_native_frame&&g_pressed_button){POINT p;GetCursorPos(&p);int id=g_pressed_button;g_pressed_button=0;ReleaseCapture();int over=ButtonAt(hwnd,p);HoverFrame(hwnd,over);PaintCustomFrame(hwnd);if(id==over)ActivateCaptionButton(hwnd,id);return 0;}break;
    case WM_CAPTURECHANGED:
      if(g_native_frame&&g_pressed_button){g_pressed_button=0;PaintCustomFrame(hwnd);}break;
    case WM_DPICHANGED:
      if(g_native_frame){auto*r=reinterpret_cast<RECT*>(lparam);SetWindowPos(hwnd,NULL,r->left,r->top,r->right-r->left,r->bottom-r->top,SWP_NOZORDER|SWP_NOACTIVATE);PaintCustomFrame(hwnd);return 0;}break;
    case WM_TIMER:
      if (!g_native_frame && wparam == 2) {
        // Show/restore transition done — drop the borrowed caption (if still
        // present; Minimize() cancels this timer when re-minimizing).
        // NEVER restyle inside WM_SIZE itself: a frame change there can
        // re-enter WM_SIZE and starve the message pump (the
        // "กดอะไรไม่ได้เลย" freeze). Deferring via this timer fixes it.
        KillTimer(hwnd, 2);
        if (GetWindowLongPtrW(hwnd, GWL_STYLE) & WS_CAPTION) {
          SetWindowLongPtrW(hwnd, GWL_STYLE,
                            GetWindowLongPtrW(hwnd, GWL_STYLE) & ~WS_CAPTION);
          SetWindowPos(hwnd, NULL, 0, 0, 0, 0,
                       SWP_FRAMECHANGED | SWP_NOMOVE | SWP_NOSIZE |
                           SWP_NOZORDER | SWP_NOACTIVATE);
        }
        return 0;
      }
      break;
    case WM_SIZE:
      if (wparam != SIZE_MINIMIZED) {
        if (g_native_frame && IsWindow(g_browser_child)) {
          RECT rc = {}; GetClientRect(hwnd, &rc);
          SetWindowPos(g_browser_child, NULL, 0, 0, rc.right, rc.bottom, SWP_NOZORDER | SWP_NOACTIVATE);
        }
        launcherintro::Resize(hwnd);
        if(g_native_frame)PaintCustomFrame(hwnd);
      }
      if (!g_native_frame && wparam == SIZE_RESTORED) {
        // Restored from an animated minimize — schedule the caption
        // strip (see WM_TIMER id 2).
        SetTimer(hwnd, 2, 350, NULL);
      }
      break;
    case WM_GETMINMAXINFO:
      if (g_native_frame) {
        auto* info = reinterpret_cast<MINMAXINFO*>(lparam);
        info->ptMinTrackSize.x = Scale(hwnd,320); info->ptMinTrackSize.y = Scale(hwnd,320);
        MONITORINFO mi={sizeof(mi)};if(GetMonitorInfoW(MonitorFromWindow(hwnd,MONITOR_DEFAULTTONEAREST),&mi)){info->ptMaxPosition.x=mi.rcWork.left-mi.rcMonitor.left;info->ptMaxPosition.y=mi.rcWork.top-mi.rcMonitor.top;info->ptMaxSize.x=mi.rcWork.right-mi.rcWork.left;info->ptMaxSize.y=mi.rcWork.bottom-mi.rcWork.top;}
        return 0;
      }
      break;
    case WM_CLOSE:
      // Forward to CEF (CloseBrowser) when a callback is registered —
      // destroying the window directly would bypass CEF teardown.
      if (g_close_request_cb) {
        PrepareCloseFrame(hwnd);
        g_close_request_cb();
        return 0;
      }
      DestroyWindow(hwnd);
      return 0;
    default:
      return DefWindowProcW(hwnd, msg, wparam, lparam);
  }
  return DefWindowProcW(hwnd, msg, wparam, lparam);
}

HBRUSH DarkBrush() {
  static HBRUSH brush = CreateSolidBrush(RGB(0x16, 0x17, 0x19));
  return brush;
}

// DWM polish so the borderless window never reads as a raw
// FormBorderStyle.None surface: dark frame, rounded corners (Win11),
// DWM shadow via WS_THICKFRAME. Attribute calls fail harmlessly pre-Win11.
void ApplyDwmPolish(HWND hwnd) {
  BOOL dark = TRUE;
  DwmSetWindowAttribute(hwnd, DWMWA_USE_IMMERSIVE_DARK_MODE, &dark,
                        sizeof(dark));
  UINT pref = DWMWCP_ROUND;
  DwmSetWindowAttribute(hwnd, DWMWA_WINDOW_CORNER_PREFERENCE, &pref,
                        sizeof(pref));
  if (g_native_frame) {
    // Installed NVIDIA App disables DWM nonclient painting, allowing the custom native frame to own exact pixels.
    DWMNCRENDERINGPOLICY policy = DWMNCRP_DISABLED;
    DwmSetWindowAttribute(hwnd, DWMWA_NCRENDERING_POLICY, &policy, sizeof(policy));
    COLORREF border = RGB(42,44,45), caption = RGB(25,25,25), text = RGB(190,190,190);
    DwmSetWindowAttribute(hwnd, 34, &border, sizeof(border));
    DwmSetWindowAttribute(hwnd, 35, &caption, sizeof(caption));
    DwmSetWindowAttribute(hwnd, 36, &text, sizeof(text));
  }
}

}  // namespace

void SetCloseRequestCallback(void (*cb)()) { g_close_request_cb = cb; }

void AttachBrowserWindow(HWND child) { g_browser_child = child; }
void SetFrameLightTheme(HWND hwnd,bool light){g_light_frame=light;if(g_native_frame){BOOL dark=!light;DwmSetWindowAttribute(hwnd,DWMWA_USE_IMMERSIVE_DARK_MODE,&dark,sizeof(dark));COLORREF border=light?RGB(199,199,199):RGB(42,44,45);DwmSetWindowAttribute(hwnd,34,&border,sizeof(border));PaintCustomFrame(hwnd);}}

void PrepareCloseFrame(HWND hwnd) {
  if (g_native_frame) return;
  // Borderless (WS_POPUP, no caption) windows get NO DWM close/minimize
  // animation. Borrow WS_CAPTION for the duration of the animation —
  // NCCALCSIZE still strips the visible frame, so nothing shifts; DWM
  // just plays the standard zoom-fade / minimize-to-taskbar. The caption
  // is dropped again on WM_SIZE(SIZE_RESTORED).
  launcherutil::LogLine("borrow caption frame for window animation");
  SetWindowLongPtrW(hwnd, GWL_STYLE,
                    GetWindowLongPtrW(hwnd, GWL_STYLE) | WS_CAPTION);
  SetWindowPos(hwnd, NULL, 0, 0, 0, 0,
               SWP_FRAMECHANGED | SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER |
                   SWP_NOACTIVATE);
}

HWND CreateLauncherWindow(HINSTANCE hinstance, bool show, int width,
                          int height, const wchar_t* title, bool native_frame,
                          bool isolated_preview) {
  g_native_frame = native_frame;
  WNDCLASSEXW wc = {0};
  wc.cbSize = sizeof(wc);
  // No CS_HREDRAW/CS_VREDRAW: the client is fully covered by the CEF
  // child (fixed-size window), and forced full repaints are what made
  // the open/minimize animations flicker ("animation แปลกๆ").
  wc.style = 0;
  wc.lpfnWndProc = WndProc;
  wc.hInstance = hinstance;
  wc.hIcon = LoadIconW(hinstance, MAKEINTRESOURCEW(IDI_ICON1));
  wc.hIconSm = LoadIconW(hinstance, MAKEINTRESOURCEW(IDI_ICON1));
  // version.rc uses the named IDI_ICON1 resource in existing bootstrap builds.
  if (!wc.hIcon) wc.hIcon = LoadIconW(hinstance, L"IDI_ICON1");
  if (!wc.hIconSm) wc.hIconSm = reinterpret_cast<HICON>(LoadImageW(hinstance, L"IDI_ICON1", IMAGE_ICON, GetSystemMetrics(SM_CXSMICON), GetSystemMetrics(SM_CYSMICON), LR_SHARED));
  wc.hCursor = LoadCursor(NULL, IDC_ARROW);
  // Dark brush instead of COLOR_WINDOW: no white flash before the CEF
  // child view attaches (Share lane lesson).
  wc.hbrBackground = DarkBrush();
  wc.lpszClassName = isolated_preview ? L"NvLauncherHostWindowPreview" : kWindowClass;
  RegisterClassExW(&wc);

  // Borderless app window WITH the DWM frame contract (shadow + rounded
  // corners). NO WS_CAPTION — on some Win11 builds the caption survives
  // WM_NCCALCSIZE=0 and stacks a second titlebar over the page nav
  // ("มันซ้อน" — owner report 2026-09-25). WS_THICKFRAME alone still
  // supplies the DWM shadow + rounding, WM_NCCALCSIZE removes its edge.
  // WS_EX_APPWINDOW keeps taskbar presence; WS_SYSMENU + WS_MINIMIZEBOX
  // give the taskbar right-click contract of the old FormBorderStyle.None
  // form.
  DWORD style = g_native_frame ? (WS_OVERLAPPEDWINDOW | WS_CLIPCHILDREN | WS_CLIPSIBLINGS) : (WS_POPUP | WS_THICKFRAME | WS_SYSMENU | WS_MINIMIZEBOX);
  if(g_native_frame){HMODULE body=GetModuleHandleW(L"Launcher.dll");g_title_icon=reinterpret_cast<HICON>(LoadImageW(body,MAKEINTRESOURCEW(102),IMAGE_ICON,16,16,LR_SHARED));}
  DWORD ex_style = g_native_frame ? WS_EX_WINDOWEDGE : (WS_EX_APPWINDOW | WS_EX_WINDOWEDGE);

  int screen_w = GetSystemMetrics(SM_CXSCREEN);
  int screen_h = GetSystemMetrics(SM_CYSCREEN);
  // WM_NCCALCSIZE (return 0) removes the frame area, so the CLIENT rect
  // equals the WINDOW rect — pass width/height as the window size
  // directly (AdjustWindowRect would double-count the removed frame).
  int x = (screen_w - width) / 2;
  int y = (screen_h - height) / 2;
  if (x < 0) x = 0;
  if (y < 0) y = 0;

  HWND hwnd = CreateWindowExW(ex_style, wc.lpszClassName, title, style, x, y,
                              width, height, NULL, NULL, hinstance, NULL);
  if (hwnd) {
    ApplyDwmPolish(hwnd);
    if (show) {
      // Give the system a standard frame for its show transition. Remove
      // it later using the same deferred path as restore; WM_NCCALCSIZE
      // keeps the Launcher borderless while the frame is borrowed.
      PrepareCloseFrame(hwnd);
      ShowWindow(hwnd, SW_SHOW);
      if (g_native_frame) PaintCustomFrame(hwnd);
      if (!g_native_frame) SetTimer(hwnd, 2, 350, NULL);
    }
  }
  return hwnd;
}

void BeginWindowDrag(HWND hwnd) {
  if (!hwnd) return;
  ReleaseCapture();
  SendMessageW(hwnd, WM_NCLBUTTONDOWN, HTCAPTION, 0);
}

void Minimize(HWND hwnd) {
  if (!hwnd) return;
  if (g_native_frame) { ShowWindow(hwnd, SW_MINIMIZE); return; }
  if (GetWindowLongPtrW(hwnd, GWL_STYLE) & WS_CAPTION) {
    // A pending restore-strip timer (id 2) would fight the re-borrow.
    KillTimer(hwnd, 2);
  }
  PrepareCloseFrame(hwnd);  // borrow the caption frame for the animation
  ShowWindow(hwnd, SW_MINIMIZE);
}

}  // namespace launcherwin
