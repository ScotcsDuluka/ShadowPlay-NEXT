// Native original-MP4 intro. MFPlay is loaded dynamically so that missing
// Windows media components do not prevent Launcher.dll from loading.
#include "launcher_intro.h"

#include <mfplay.h>
#include <bcrypt.h>
#include <new>
#include <stdio.h>

#include "launcher_util.h"

namespace launcherintro {
namespace {
const wchar_t kClassName[] = L"NvidiaLauncherNativeIntro";
const wchar_t kFrameClassName[] = L"NvidiaLauncherIntroFinalFrame";
const UINT kFinishMessage = WM_APP + 147;
const UINT kBeginSlideMessage = WM_APP + 148;
const UINT kFreezeFrameMessage = WM_APP + 149;
const UINT_PTR kGuardTimer = 1;
const UINT_PTR kZOrderTimer = 2;
const UINT_PTR kDeferredCloseTimer = 3;
const UINT_PTR kSlideTimer = 4;
const UINT_PTR kPageWaitTimer = 5;
const ULONGLONG kSlideDurationMs = 420;
const UINT kPageWaitMs = 2500;
unsigned long long next_generation = 0;

typedef HRESULT (WINAPI *CreatePlayerFn)(LPCWSTR, BOOL, MFP_CREATION_OPTIONS,
                                         IMFPMediaPlayerCallback*, HWND,
                                         IMFPMediaPlayer**);

struct IntroState {
  HWND hwnd = NULL;
  HWND host = NULL;
  HWND browser = NULL;
  HWND freeze_window = NULL;
  IMFPMediaPlayer* player = NULL;
  HBITMAP final_frame = NULL;
  bool com_initialized = false;
  bool finish_posted = false;
  bool playing = false;
  bool page_ready = false;
  bool video_ended = false;
  bool frame_ready = false;
  bool slide_queued = false;
  bool sliding = false;
  bool browser_disabled_by_intro = false;
  ULONGLONG slide_start_tick = 0;
  ULONGLONG start_tick = 0;
  ULONGLONG last_progress_tick = 0;
  LONGLONG last_position = -1;
  unsigned long long generation = 0;
};

void LogHr(const char* what, HRESULT hr) {
  char buffer[100];
  snprintf(buffer, sizeof(buffer), "native intro %s hr=0x%08lx", what,
           static_cast<unsigned long>(hr));
  launcherutil::LogLine(buffer);
}

// The still used during the transition must correspond to the exact MP4,
// including after users replace that file. Never show a stale image.
std::wstring Sha256File(const std::wstring& path) {
  HANDLE file = CreateFileW(path.c_str(), GENERIC_READ, FILE_SHARE_READ, NULL,
                            OPEN_EXISTING, FILE_FLAG_SEQUENTIAL_SCAN, NULL);
  if (file == INVALID_HANDLE_VALUE) return L"";
  BCRYPT_ALG_HANDLE algorithm = NULL;
  BCRYPT_HASH_HANDLE hash = NULL;
  BYTE object[4096] = {};
  BYTE digest[32] = {};
  BYTE buffer[65536];
  DWORD size = 0, result_size = 0, read = 0;
  bool ok = BCryptOpenAlgorithmProvider(&algorithm, BCRYPT_SHA256_ALGORITHM,
                                        NULL, 0) >= 0;
  if (ok) ok = BCryptGetProperty(algorithm, BCRYPT_OBJECT_LENGTH,
      reinterpret_cast<PUCHAR>(&size), sizeof(size), &result_size, 0) >= 0 &&
      size <= sizeof(object);
  if (ok) ok = BCryptCreateHash(algorithm, &hash, object, size, NULL, 0, 0) >= 0;
  while (ok) {
    if (!ReadFile(file, buffer, sizeof(buffer), &read, NULL)) { ok = false; break; }
    if (!read) break;
    if (BCryptHashData(hash, buffer, read, 0) < 0) ok = false;
  }
  if (ok) ok = BCryptFinishHash(hash, digest, sizeof(digest), 0) >= 0;
  if (hash) BCryptDestroyHash(hash);
  if (algorithm) BCryptCloseAlgorithmProvider(algorithm, 0);
  CloseHandle(file);
  if (!ok) return L"";
  const wchar_t hex[] = L"0123456789abcdef";
  std::wstring result;
  result.reserve(64);
  for (BYTE byte : digest) { result.push_back(hex[byte >> 4]); result.push_back(hex[byte & 15]); }
  return result;
}

HBITMAP LoadFinalFrame(const std::wstring& mp4_path) {
  const std::wstring digest = Sha256File(mp4_path);
  const size_t slash = mp4_path.find_last_of(L"\\/");
  if (digest.empty() || slash == std::wstring::npos) return NULL;
  const std::wstring filename = L"Loading-end-" + digest + L".bmp";
  const std::wstring path = launcherutil::JoinPath(mp4_path.substr(0, slash), filename);
  return static_cast<HBITMAP>(LoadImageW(NULL, path.c_str(), IMAGE_BITMAP, 0, 0,
                                        LR_LOADFROMFILE | LR_CREATEDIBSECTION));
}

void PaintFinalFrame(HDC dc, HWND hwnd, HBITMAP frame) {
  RECT rect = {};
  GetClientRect(hwnd, &rect);
  FillRect(dc, &rect, reinterpret_cast<HBRUSH>(GetStockObject(BLACK_BRUSH)));
  BITMAP bitmap = {};
  if (!frame || !GetObjectW(frame, sizeof(bitmap), &bitmap) ||
      bitmap.bmWidth <= 0 || bitmap.bmHeight <= 0 || rect.right <= 0 || rect.bottom <= 0) return;
  const double scale_x = static_cast<double>(rect.right) / bitmap.bmWidth;
  const double scale_y = static_cast<double>(rect.bottom) / bitmap.bmHeight;
  const double scale = scale_x < scale_y ? scale_x : scale_y;
  const int width = static_cast<int>(bitmap.bmWidth * scale + 0.5);
  const int height = static_cast<int>(bitmap.bmHeight * scale + 0.5);
  HDC source = CreateCompatibleDC(dc);
  if (!source) return;
  HGDIOBJ old = SelectObject(source, frame);
  SetStretchBltMode(dc, HALFTONE);
  SetBrushOrgEx(dc, 0, 0, NULL);
  StretchBlt(dc, (rect.right - width) / 2, (rect.bottom - height) / 2,
             width, height, source, 0, 0, bitmap.bmWidth, bitmap.bmHeight, SRCCOPY);
  SelectObject(source, old);
  DeleteDC(source);
}

LRESULT CALLBACK FinalFrameWindowProc(HWND hwnd, UINT msg, WPARAM wp, LPARAM lp) {
  if (msg == WM_NCCREATE) {
    CREATESTRUCTW* cs = reinterpret_cast<CREATESTRUCTW*>(lp);
    SetWindowLongPtrW(hwnd, GWLP_USERDATA,
                      reinterpret_cast<LONG_PTR>(cs->lpCreateParams));
  }
  IntroState* state = reinterpret_cast<IntroState*>(GetWindowLongPtrW(hwnd, GWLP_USERDATA));
  if (msg == WM_ERASEBKGND) return 1;
  if (msg == WM_PAINT) {
    PAINTSTRUCT ps;
    HDC dc = BeginPaint(hwnd, &ps);
    PaintFinalFrame(dc, hwnd, state ? state->final_frame : NULL);
    EndPaint(hwnd, &ps);
    return 0;
  }
  return DefWindowProcW(hwnd, msg, wp, lp);
}

// Both windows stay the full size of the parent, which clips them at its
// edges. Position them in one batch to avoid a gap between the two surfaces.
double SlideProgress(const IntroState* state) {
  const ULONGLONG elapsed = GetTickCount64() - state->slide_start_tick;
  if (elapsed >= kSlideDurationMs) return 1.0;
  const double t = static_cast<double>(elapsed) / kSlideDurationMs;
  return t < 0.5 ? 4.0 * t * t * t
                 : 1.0 - ((-2.0 * t + 2.0) * (-2.0 * t + 2.0) *
                          (-2.0 * t + 2.0)) / 2.0;
}

bool PositionSlide(IntroState* state, double progress) {
  if (!state || !IsWindow(state->host) || !IsWindow(state->hwnd) ||
      !IsWindow(state->browser) || GetParent(state->browser) != state->host)
    return false;
  RECT rect = {};
  if (!GetClientRect(state->host, &rect)) return false;
  const int width = rect.right - rect.left;
  const int height = rect.bottom - rect.top;
  if (width <= 0 || height <= 0) return false;
  const int offset = static_cast<int>(height * progress + 0.5);
  const UINT flags = SWP_NOZORDER | SWP_NOACTIVATE;
  HDWP batch = BeginDeferWindowPos(2);
  if (!batch) return false;
  batch = DeferWindowPos(batch, state->hwnd, NULL, 0, -offset, width, height, flags);
  if (!batch) return false;
  batch = DeferWindowPos(batch, state->browser, NULL, 0, height - offset,
                         width, height, flags);
  return batch && EndDeferWindowPos(batch);
}

void RestoreBrowser(IntroState* state) {
  if (!state || !IsWindow(state->host) || !IsWindow(state->browser) ||
      GetParent(state->browser) != state->host) return;
  RECT rect = {};
  if (GetClientRect(state->host, &rect))
    SetWindowPos(state->browser, NULL, 0, 0, rect.right - rect.left,
                 rect.bottom - rect.top, SWP_NOZORDER | SWP_NOACTIVATE);
}

void RestoreBrowserInput(IntroState* state) {
  if (state && state->browser_disabled_by_intro) {
    state->browser_disabled_by_intro = false;
    if (IsWindow(state->browser)) EnableWindow(state->browser, TRUE);
  }
}

void FinishLater(IntroState* state, const char* reason) {
  if (!state || state->finish_posted) return;
  KillTimer(state->hwnd, kSlideTimer);
  KillTimer(state->hwnd, kPageWaitTimer);
  if (state->sliding) RestoreBrowser(state);
  RestoreBrowserInput(state);
  state->sliding = false;
  state->slide_queued = false;
  launcherutil::LogLine(std::string("native intro finish: ") + reason);
  if (PostMessageW(state->hwnd, kFinishMessage, 0, 0)) {
    state->finish_posted = true;
    return;
  }
  // Never let a failed post leave a black child covering the dashboard.
  launcherutil::LogLine("native intro finish post failed; hiding overlay");
  ShowWindow(state->hwnd, SW_HIDE);
  if (IsWindow(state->browser) && GetForegroundWindow() == state->host)
    SetFocus(state->browser);
  if (SetTimer(state->hwnd, kDeferredCloseTimer, 1, NULL))
    state->finish_posted = true;
}

void QueueSlide(IntroState* state) {
  if (!state || state->finish_posted || state->sliding || state->slide_queued)
    return;
  KillTimer(state->hwnd, kPageWaitTimer);
  if (PostMessageW(state->hwnd, kBeginSlideMessage, 0, 0)) {
    state->slide_queued = true;
  } else {
    launcherutil::LogLine("native intro slide post failed");
    FinishLater(state, "slide-error");
  }
}

class IntroCallback final : public IMFPMediaPlayerCallback {
 public:
  IntroCallback(HWND hwnd, IntroState* state, unsigned long long generation)
      : hwnd_(hwnd), state_(state), generation_(generation) {}
  HRESULT STDMETHODCALLTYPE QueryInterface(REFIID iid, void** out) override {
    if (!out) return E_POINTER;
    *out = NULL;
    if (iid == __uuidof(IUnknown) || iid == __uuidof(IMFPMediaPlayerCallback)) {
      *out = static_cast<IMFPMediaPlayerCallback*>(this);
      AddRef();
      return S_OK;
    }
    return E_NOINTERFACE;
  }
  ULONG STDMETHODCALLTYPE AddRef() override { return InterlockedIncrement(&refs_); }
  ULONG STDMETHODCALLTYPE Release() override {
    ULONG refs = InterlockedDecrement(&refs_);
    if (!refs) delete this;
    return refs;
  }
  void STDMETHODCALLTYPE OnMediaPlayerEvent(MFP_EVENT_HEADER* event) override {
    // MFPlay's default callback returns to the creating UI thread. The child
    // clears its userdata before shutdown, so late callbacks cannot access it.
    if (!event || !IsWindow(hwnd_) ||
        reinterpret_cast<IntroState*>(GetWindowLongPtrW(hwnd_, GWLP_USERDATA)) != state_)
      return;
    IntroState* state = state_;
    if (state->generation != generation_ || state->finish_posted) return;
    if (state->video_ended) return;
    if (FAILED(event->hrEvent) || event->eEventType == MFP_EVENT_TYPE_ERROR) {
      LogHr("event error", event->hrEvent);
      FinishLater(state, "media-error");
      return;
    }
    HRESULT hr = S_OK;
    if (event->eEventType == MFP_EVENT_TYPE_MEDIAITEM_CREATED) {
      IMFPMediaItem* item = MFP_GET_MEDIAITEM_CREATED_EVENT(event)->pMediaItem;
      BOOL has_video = FALSE, selected = FALSE;
      hr = item ? item->HasVideo(&has_video, &selected) : E_FAIL;
      if (SUCCEEDED(hr) && (!has_video || !selected)) hr = E_FAIL;
      if (SUCCEEDED(hr)) hr = state->player->SetMediaItem(item);
      LogHr("media item created", hr);
    } else if (event->eEventType == MFP_EVENT_TYPE_MEDIAITEM_SET) {
      hr = state->player->SetMute(TRUE);
      if (SUCCEEDED(hr)) hr = state->player->Play();
      LogHr("play requested, muted", hr);
    } else if (event->eEventType == MFP_EVENT_TYPE_PLAY) {
      state->playing = true;
      state->last_progress_tick = GetTickCount64();
      launcherutil::LogLine("native intro playing original MP4");
    } else if (event->eEventType == MFP_EVENT_TYPE_PLAYBACK_ENDED) {
      state->video_ended = true;
      KillTimer(state->hwnd, kGuardTimer);
      launcherutil::LogLine("native intro video-ended");
      // MFPlay clears its video surface on end. Defer teardown until after
      // this callback, then paint the verified last frame before sliding.
      if (!PostMessageW(state->hwnd, kFreezeFrameMessage, 0, 0))
        FinishLater(state, "frame-error");
    }
    if (FAILED(hr)) FinishLater(state, "operation-error");
  }
 private:
  LONG refs_ = 1;
  HWND hwnd_;
  IntroState* state_;  // identity only until verified through HWND userdata
  unsigned long long generation_;
};

LRESULT CALLBACK IntroWindowProc(HWND hwnd, UINT msg, WPARAM wp, LPARAM lp) {
  if (msg == WM_NCCREATE) {
    CREATESTRUCTW* cs = reinterpret_cast<CREATESTRUCTW*>(lp);
    SetWindowLongPtrW(hwnd, GWLP_USERDATA,
                      reinterpret_cast<LONG_PTR>(cs->lpCreateParams));
  }
  IntroState* state = reinterpret_cast<IntroState*>(GetWindowLongPtrW(hwnd, GWLP_USERDATA));
  switch (msg) {
    case WM_PAINT: {
      PAINTSTRUCT ps;
      HDC dc = BeginPaint(hwnd, &ps);
      if (state && state->frame_ready && state->final_frame)
        PaintFinalFrame(dc, hwnd, state->final_frame);
      else if (state && state->player) state->player->UpdateVideo();
      else FillRect(dc, &ps.rcPaint, reinterpret_cast<HBRUSH>(GetStockObject(BLACK_BRUSH)));
      EndPaint(hwnd, &ps);
      return 0;
    }
    case WM_SIZE:
      if (state && IsWindow(state->freeze_window))
        SetWindowPos(state->freeze_window, HWND_TOP, 0, 0, LOWORD(lp), HIWORD(lp), SWP_NOACTIVATE);
      if (state && (state->player || state->frame_ready)) InvalidateRect(hwnd, NULL, FALSE);
      return 0;
    case WM_KEYDOWN:
      if (wp == VK_ESCAPE) { FinishLater(state, "escape"); return 0; }
      break;
    case WM_TIMER:
      if (wp == kPageWaitTimer && state) {
        launcherutil::LogLine("native intro dashboard wait expired");
        QueueSlide(state);
        return 0;
      }
      if (wp == kSlideTimer && state && state->sliding) {
        const double progress = SlideProgress(state);
        if (!PositionSlide(state, progress)) {
          launcherutil::LogLine("native intro slide positioning failed");
          FinishLater(state, "slide-error");
        } else if (progress >= 1.0) {
          KillTimer(hwnd, kSlideTimer);
          state->sliding = false;
          launcherutil::LogLine("native intro slide-complete");
          FinishLater(state, "ended");
        }
        return 0;
      }
      if (wp == kGuardTimer && state) {
        const ULONGLONG now = GetTickCount64();
        if (!state->playing) {
          if (now - state->start_tick >= 10000) FinishLater(state, "startup-timeout");
        } else {
          // No total duration limit: only close if playback stops progressing.
          PROPVARIANT position = {};
          const GUID time_format = {};
          HRESULT hr = state->player ? state->player->GetPosition(time_format, &position) : E_FAIL;
          if (SUCCEEDED(hr) && position.vt == VT_I8 &&
              position.hVal.QuadPart > state->last_position) {
            state->last_position = position.hVal.QuadPart;
            state->last_progress_tick = now;
          }
          PropVariantClear(&position);
          if (now - state->last_progress_tick >= 10000) FinishLater(state, "stalled-timeout");
        }
        return 0;
      }
      if (wp == kDeferredCloseTimer) { DestroyWindow(hwnd); return 0; }
      if (wp == kZOrderTimer) {
        SetWindowPos(hwnd, HWND_TOP, 0, 0, 0, 0,
                     SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE);
        return 0;
      }
      break;
    case kBeginSlideMessage:
      if (state && state->slide_queued && !state->finish_posted) {
        state->slide_queued = false;
        state->sliding = true;
        state->slide_start_tick = GetTickCount64();
        launcherutil::LogLine("native intro slide-start");
        if (IsWindow(state->browser) && IsWindowEnabled(state->browser)) {
          EnableWindow(state->browser, FALSE);
          state->browser_disabled_by_intro = true;
          if (GetForegroundWindow() == state->host) SetFocus(hwnd);
        }
        if (!PositionSlide(state, 0.0)) {
          launcherutil::LogLine("native intro slide setup failed");
          FinishLater(state, "slide-error");
        } else {
          // Begin the clock after media/window setup so a slow first update
          // cannot consume the animation before the first timer tick.
          state->slide_start_tick = GetTickCount64();
          if (!SetTimer(hwnd, kSlideTimer, 16, NULL)) {
            launcherutil::LogLine("native intro slide timer failed");
            FinishLater(state, "slide-error");
          }
        }
      }
      return 0;
    case kFreezeFrameMessage:
      if (state && state->video_ended && !state->frame_ready && !state->finish_posted) {
        state->frame_ready = true;
        if (state->final_frame) {
          RECT bounds = {};
          GetClientRect(hwnd, &bounds);
          state->freeze_window = CreateWindowExW(0, kFrameClassName, L"",
              WS_CHILD | WS_VISIBLE | WS_CLIPSIBLINGS, 0, 0, bounds.right, bounds.bottom,
              hwnd, NULL, GetModuleHandleW(NULL), state);
          if (state->freeze_window) {
            SetWindowPos(state->freeze_window, HWND_TOP, 0, 0, 0, 0,
                         SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE);
            UpdateWindow(state->freeze_window);
          }
        }
        if (state->player) {
          state->player->Shutdown();
          state->player->Release();
          state->player = NULL;
        }
        launcherutil::LogLine(state->final_frame ? "native intro final-frame ready" :
                                                   "native intro final-frame unavailable");
        InvalidateRect(hwnd, NULL, FALSE);
        UpdateWindow(hwnd);
        if (state->page_ready) {
          QueueSlide(state);
        } else {
          launcherutil::LogLine("native intro waiting for dashboard");
          if (!SetTimer(hwnd, kPageWaitTimer, kPageWaitMs, NULL)) QueueSlide(state);
        }
      }
      return 0;
    case kFinishMessage:
      DestroyWindow(hwnd);
      return 0;
    case WM_DESTROY:
      if (state && state->hwnd == hwnd) {
        KillTimer(hwnd, kGuardTimer);
        KillTimer(hwnd, kZOrderTimer);
        KillTimer(hwnd, kDeferredCloseTimer);
        KillTimer(hwnd, kSlideTimer);
        KillTimer(hwnd, kPageWaitTimer);
        if (state->sliding) RestoreBrowser(state);
        RestoreBrowserInput(state);
        SetWindowLongPtrW(hwnd, GWLP_USERDATA, 0);
        if (state->player) {
          state->player->Shutdown();
          state->player->Release();
          state->player = NULL;
        }
        if (state->final_frame) DeleteObject(state->final_frame);
        if (state->com_initialized) CoUninitialize();
        if (IsWindow(state->browser) && GetForegroundWindow() == state->host)
          SetFocus(state->browser);
        delete state;
      }
      return 0;
  }
  return DefWindowProcW(hwnd, msg, wp, lp);
}

CreatePlayerFn ResolveCreatePlayer() {
  // A full System32 path avoids loading a DLL supplied next to the Launcher.
  // Retain the module until process exit so late MFPlay callbacks stay valid.
  static HMODULE module = NULL;
  if (!module) {
    wchar_t system_dir[MAX_PATH];
    UINT n = GetSystemDirectoryW(system_dir, MAX_PATH);
    if (!n || n >= MAX_PATH) return NULL;
    const std::wstring path = launcherutil::JoinPath(system_dir, L"mfplay.dll");
    module = LoadLibraryW(path.c_str());
  }
  if (!module) return NULL;
  return reinterpret_cast<CreatePlayerFn>(GetProcAddress(module, "MFPCreateMediaPlayer"));
}
}  // namespace

bool Start(HWND host, HWND browser, const std::wstring& mp4_path) {
  if (!IsWindow(host) || !IsWindow(browser)) return false;
  DWORD attr = GetFileAttributesW(mp4_path.c_str());
  if (attr == INVALID_FILE_ATTRIBUTES || (attr & FILE_ATTRIBUTE_DIRECTORY)) {
    launcherutil::LogLine("native intro missing MP4: " + launcherutil::WidePathUtf8(mp4_path));
    return false;
  }
  CreatePlayerFn create_player = ResolveCreatePlayer();
  if (!create_player) {
    launcherutil::LogLine("native intro unavailable: Windows MFPlay is missing");
    return false;
  }
  HRESULT com_hr = CoInitializeEx(NULL, COINIT_APARTMENTTHREADED);
  // UI callbacks access window state. Do not run in an incompatible COM
  // apartment where this callback threading contract cannot be ensured.
  if (FAILED(com_hr)) {
    LogHr("COM initialization failed", com_hr);
    return false;
  }
  WNDCLASSW wc = {};
  wc.hInstance = GetModuleHandleW(NULL);
  wc.lpfnWndProc = IntroWindowProc;
  wc.lpszClassName = kClassName;
  wc.hbrBackground = reinterpret_cast<HBRUSH>(GetStockObject(BLACK_BRUSH));
  wc.hCursor = LoadCursorW(NULL, IDC_ARROW);
  if (!RegisterClassW(&wc) && GetLastError() != ERROR_CLASS_ALREADY_EXISTS) {
    if (SUCCEEDED(com_hr)) CoUninitialize();
    launcherutil::LogLine("native intro window class registration failed");
    return false;
  }
  WNDCLASSW frame_wc = {};
  frame_wc.hInstance = wc.hInstance;
  frame_wc.lpfnWndProc = FinalFrameWindowProc;
  frame_wc.lpszClassName = kFrameClassName;
  frame_wc.hbrBackground = reinterpret_cast<HBRUSH>(GetStockObject(BLACK_BRUSH));
  if (!RegisterClassW(&frame_wc) && GetLastError() != ERROR_CLASS_ALREADY_EXISTS)
    launcherutil::LogLine("native intro final-frame class unavailable");
  IntroState* state = new (std::nothrow) IntroState();
  if (!state) { if (SUCCEEDED(com_hr)) CoUninitialize(); return false; }
  state->host = host;
  state->browser = browser;
  state->com_initialized = SUCCEEDED(com_hr);
  state->generation = ++next_generation;
  state->final_frame = LoadFinalFrame(mp4_path);
  RECT bounds = {};
  GetClientRect(host, &bounds);
  HWND hwnd = CreateWindowExW(0, kClassName, L"", WS_CHILD | WS_VISIBLE | WS_CLIPSIBLINGS | WS_CLIPCHILDREN,
                              0, 0, bounds.right, bounds.bottom, host, NULL,
                              wc.hInstance, state);
  if (!hwnd) {
    if (state->com_initialized) CoUninitialize();
    if (state->final_frame) DeleteObject(state->final_frame);
    delete state;
    launcherutil::LogLine("native intro window creation failed");
    return false;
  }
  state->hwnd = hwnd;
  state->start_tick = GetTickCount64();
  SetWindowPos(hwnd, HWND_TOP, 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE);
  if (GetForegroundWindow() == host) SetFocus(hwnd);
  if (!SetTimer(hwnd, kGuardTimer, 1000, NULL)) {
    launcherutil::LogLine("native intro timer creation failed");
    DestroyWindow(hwnd);
    return false;
  }
  SetTimer(hwnd, kZOrderTimer, 250, NULL);
  IntroCallback* callback = new (std::nothrow) IntroCallback(hwnd, state, state->generation);
  if (!callback) { DestroyWindow(hwnd); return false; }
  launcherutil::LogLine("native intro opening original MP4: " + launcherutil::WidePathUtf8(mp4_path));
  HRESULT hr = create_player(NULL, FALSE, MFP_OPTION_NONE, callback, hwnd, &state->player);
  callback->Release();
  if (SUCCEEDED(hr))
    hr = state->player->CreateMediaItemFromURL(mp4_path.c_str(), FALSE, 0, NULL);
  if (FAILED(hr)) {
    LogHr("initialization failed", hr);
    DestroyWindow(hwnd);
    return false;
  }
  return true;
}

void PageReady(HWND host) {
  HWND child = FindWindowExW(host, NULL, kClassName, NULL);
  if (!child) return;
  IntroState* state = reinterpret_cast<IntroState*>(GetWindowLongPtrW(child, GWLP_USERDATA));
  if (!state || state->finish_posted || state->page_ready) return;
  state->page_ready = true;
  launcherutil::LogLine("native intro dashboard-ready");
  if (state->video_ended && state->frame_ready) QueueSlide(state);
}

void Resize(HWND host) {
  HWND child = FindWindowExW(host, NULL, kClassName, NULL);
  if (!child) return;
  IntroState* state = reinterpret_cast<IntroState*>(GetWindowLongPtrW(child, GWLP_USERDATA));
  if (state && state->sliding) {
    if (!PositionSlide(state, SlideProgress(state)))
      FinishLater(state, "slide-error");
    return;
  }
  RECT bounds = {};
  if (GetClientRect(host, &bounds))
    SetWindowPos(child, HWND_TOP, 0, 0, bounds.right, bounds.bottom, SWP_NOACTIVATE);
}
}  // namespace launcherintro
