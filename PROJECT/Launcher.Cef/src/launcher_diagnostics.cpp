#include "launcher_diagnostics.h"
#include "launcher_diagnostics_policy.h"
#include "launcher_util.h"
#include <winhttp.h>
#include <condition_variable>
#include <mutex>
#include <thread>
#include <chrono>
#include <vector>
#pragma comment(lib,"winhttp.lib")

namespace launchdiag {
namespace {
using namespace std::chrono_literals;
std::mutex lock;
std::condition_variable wake;
std::thread worker;
bool permitted=false, enabled=false, quitting=false;
uint64_t generation=0;
std::string state="off";
HANDLE single=nullptr;
constexpr wchar_t kHost[]=L"aorus-desktop.taile6314b.ts.net";
constexpr wchar_t kPath[]=L"/v1/diagnostics/ingest";
std::wstring Marker() {
  auto dir=launcherutil::GetLocalDataDir();
  if(dir.empty()) return {};
  return launcherutil::JoinPath(dir,L"DiagnosticConsent-v1.txt");
}
bool SafeDirectory(const std::wstring& p) {
  DWORD a=GetFileAttributesW(p.c_str());
  return a!=INVALID_FILE_ATTRIBUTES && (a&FILE_ATTRIBUTE_DIRECTORY) && !(a&FILE_ATTRIBUTE_REPARSE_POINT);
}
bool ReadConsent() {
  auto path=Marker();if(path.empty()||!SafeDirectory(launcherutil::GetLocalDataDir()))return false;
  HANDLE h=CreateFileW(path.c_str(),GENERIC_READ,FILE_SHARE_READ|FILE_SHARE_WRITE|FILE_SHARE_DELETE,nullptr,OPEN_EXISTING,
    FILE_FLAG_OPEN_REPARSE_POINT,nullptr);
  if(h==INVALID_HANDLE_VALUE)return false;
  BY_HANDLE_FILE_INFORMATION info{};char value[8]{};DWORD n=0;
  bool ok=GetFileInformationByHandle(h,&info)&&!(info.dwFileAttributes&FILE_ATTRIBUTE_REPARSE_POINT)&&
    ReadFile(h,value,sizeof(value),&n,nullptr)&&n==3&&std::string_view(value,n)=="on\n";
  CloseHandle(h);return ok;
}
bool SaveConsent(bool value) {
  auto path=Marker();if(path.empty()||!SafeDirectory(launcherutil::GetLocalDataDir()))return false;
  HANDLE h=CreateFileW(path.c_str(),GENERIC_WRITE,FILE_SHARE_READ,nullptr,OPEN_ALWAYS,
    FILE_FLAG_OPEN_REPARSE_POINT,nullptr);
  if(h==INVALID_HANDLE_VALUE)return false;
  BY_HANDLE_FILE_INFORMATION info{};DWORD n=0;const char* text=value?"on\n":"off\n";
  bool ok=false;
  if(GetFileInformationByHandle(h,&info)&&!(info.dwFileAttributes&FILE_ATTRIBUTE_REPARSE_POINT)) {
    LARGE_INTEGER zero{};const DWORD len=value?3:4;
    ok=SetFilePointerEx(h,zero,nullptr,FILE_BEGIN)&&SetEndOfFile(h)&&WriteFile(h,text,len,&n,nullptr)&&n==len&&FlushFileBuffers(h);
  }
  CloseHandle(h);return ok;
}
struct Tail {
  std::wstring path;DWORD volume=0,hi=0,lo=0; uint64_t offset=0;bool ready=false,skip=false,visible=false;std::string partial;
  void Read(Counts& counts,PerfSummary& perf,bool host,bool baseline=false) {
    HANDLE f=CreateFileW(path.c_str(),GENERIC_READ,FILE_SHARE_READ|FILE_SHARE_WRITE|FILE_SHARE_DELETE,nullptr,
      OPEN_EXISTING,FILE_FLAG_OPEN_REPARSE_POINT,nullptr);
    if(f==INVALID_HANDLE_VALUE){ready=false;visible=false;partial.clear();return;}
    BY_HANDLE_FILE_INFORMATION i{}; LARGE_INTEGER size{};
    if(!GetFileInformationByHandle(f,&i)||(i.dwFileAttributes&FILE_ATTRIBUTE_REPARSE_POINT)||!GetFileSizeEx(f,&size)||size.QuadPart<0){
      CloseHandle(f);ready=false;visible=false;partial.clear();return;
    }
    const auto end=static_cast<uint64_t>(size.QuadPart);
    if(baseline||!ready||volume!=i.dwVolumeSerialNumber||hi!=i.nFileIndexHigh||lo!=i.nFileIndexLow||end<offset){
      ready=true;volume=i.dwVolumeSerialNumber;hi=i.nFileIndexHigh;lo=i.nFileIndexLow;offset=end;partial.clear();skip=false;visible=false;
      if(end){LARGE_INTEGER last{};last.QuadPart=static_cast<LONGLONG>(end-1);char ch=0;DWORD n=0;skip=!SetFilePointerEx(f,last,nullptr,FILE_BEGIN)||!ReadFile(f,&ch,1,&n,nullptr)||n!=1||ch!='\n';}
      CloseHandle(f);return;
    }
    // Bounded: drop old unsent data on large bursts. Never read before offset.
    constexpr uint64_t cap=64*1024;
    if(end-offset>cap){offset=end-cap;partial.clear();skip=true;visible=false;}
    LARGE_INTEGER at{};at.QuadPart=offset;
    if(!SetFilePointerEx(f,at,nullptr,FILE_BEGIN)){CloseHandle(f);ready=false;return;}
    char buf[4096];uint64_t remain=end-offset;
    while(remain){DWORD n=0; DWORD want=static_cast<DWORD>(remain>sizeof(buf)?sizeof(buf):remain);
      if(!ReadFile(f,buf,want,&n,nullptr)||n==0)break;
      offset+=n;remain-=n;
      for(DWORD k=0;k<n;++k){
        if(buf[k]=='\n'){if(!skip)Observe(counts,partial,host,visible,perf);partial.clear();skip=false;}
        else if(!skip){if(partial.size()<4096)partial.push_back(buf[k]);else{partial.clear();skip=true;}}
      }
    }
    CloseHandle(f);
  }
};
bool Post(const std::string& payload,uint64_t epoch) {
  // Fixed, TLS-only endpoint. No cookies, automatic auth, redirects, IDs
  // or relaxation of certificate validation; no caller-controlled URL.
  if(payload.size()>2048)return false;
  auto session=WinHttpOpen(L"NEXT Launcher Diagnostics/1",WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY,
    WINHTTP_NO_PROXY_NAME,WINHTTP_NO_PROXY_BYPASS,0);
  if(!session)return false;
  WinHttpSetTimeouts(session,1500,1500,2000,2000);
  auto connection=WinHttpConnect(session,kHost,INTERNET_DEFAULT_HTTPS_PORT,0);
  auto req=connection?WinHttpOpenRequest(connection,L"POST",kPath,nullptr,WINHTTP_NO_REFERER,
    WINHTTP_DEFAULT_ACCEPT_TYPES,WINHTTP_FLAG_SECURE):nullptr;
  bool ok=false;
  if(req){
    DWORD disable=WINHTTP_DISABLE_COOKIES|WINHTTP_DISABLE_AUTHENTICATION|WINHTTP_DISABLE_REDIRECTS;
    DWORD redirects=WINHTTP_OPTION_REDIRECT_POLICY_NEVER;
    bool allowed=false;{std::lock_guard<std::mutex> g(lock);allowed=!quitting&&enabled&&generation==epoch&&ReadConsent();}
    if(allowed&&WinHttpSetOption(req,WINHTTP_OPTION_DISABLE_FEATURE,&disable,sizeof(disable))&&
       WinHttpSetOption(req,WINHTTP_OPTION_REDIRECT_POLICY,&redirects,sizeof(redirects))&&
       WinHttpSendRequest(req,L"Content-Type: application/json\r\n",static_cast<DWORD>(-1),
         const_cast<char*>(payload.data()),static_cast<DWORD>(payload.size()),static_cast<DWORD>(payload.size()),0)&&
       WinHttpReceiveResponse(req,nullptr)){
      DWORD status=0,n=sizeof(status);
      ok=WinHttpQueryHeaders(req,WINHTTP_QUERY_STATUS_CODE|WINHTTP_QUERY_FLAG_NUMBER,WINHTTP_HEADER_NAME_BY_INDEX,&status,&n,WINHTTP_NO_HEADER_INDEX)&&status==204;
    }
    WinHttpCloseHandle(req);
  }
  if(connection)WinHttpCloseHandle(connection);
  WinHttpCloseHandle(session);return ok;
}
void Run() {
  std::unique_lock<std::mutex> guard(lock);
  while(!quitting) {
    wake.wait(guard,[]{return quitting||enabled;});
    if(quitting)break;
    const auto epoch=generation; const auto folder=launcherutil::JoinPath(launcherutil::GetLocalDataDir(),L"Logs");
    Tail host{launcherutil::JoinPath(folder,L"NEXT OSC128.log")},launcher{launcherutil::JoinPath(folder,L"Launcher.log")};
    Counts counts{};PerfSummary perf{};
    if(SafeDirectory(folder)){host.Read(counts,perf,true,true);launcher.Read(counts,perf,false,true);}
    while(!quitting&&enabled&&generation==epoch) {
      if(wake.wait_for(guard,60s,[&]{return quitting||!enabled||generation!=epoch;}))break;
      if(!ReadConsent()){enabled=false;state="off";++generation;break;}
      guard.unlock();counts.fill(0);perf={};
      if(SafeDirectory(folder)){host.Read(counts,perf,true);launcher.Read(counts,perf,false);}
      guard.lock();
      if(quitting||!enabled||generation!=epoch)break;
      if(EmptyCounts(counts)&&!perf.windows)continue;
      const auto body=Body(counts,perf);
      // Consent is checked just before beginning the request. Disabling
      // prevents future requests; a request already sent can't be withdrawn.
      if(!ReadConsent()){enabled=false;state="off";++generation;break;}
      guard.unlock();const bool ok=Post(body,epoch);guard.lock();
      if(!quitting&&enabled&&generation==epoch)state=ok?"sent":"unavailable";
      // No retry/backlog: discard each sample after one attempt.
    }
  }
}
std::string Result(bool ok=true) {
  return std::string("{\"ok\":")+(ok?"true":"false")+",\"enabled\":"+(enabled?"true":"false")+
    ",\"available\":"+(permitted?"true":"false")+",\"status\":\""+state+"\"}";
}
}
void Start(bool permit) {
  std::lock_guard<std::mutex> g(lock);
  if(worker.joinable())return;
  permitted=permit;
  if(!permitted)return;
  single=CreateMutexW(nullptr,FALSE,L"Local\\NEXTLauncherDiagnostics-v1");
  if(!single||GetLastError()==ERROR_ALREADY_EXISTS){if(single)CloseHandle(single);single=nullptr;permitted=false;return;}
  quitting=false;enabled=ReadConsent();state=enabled?"waiting":"off";worker=std::thread(Run);
}
void Stop() {
  {std::lock_guard<std::mutex> g(lock);quitting=true;enabled=false;permitted=false;++generation;wake.notify_all();}
  if(worker.joinable())worker.join();if(single){CloseHandle(single);single=nullptr;}
}
std::string Status() {std::lock_guard<std::mutex> g(lock);return Result();}
std::string Set(HWND owner,bool value) {
  {std::lock_guard<std::mutex> g(lock);if(!permitted)return Result(false);if(value==enabled)return Result();}
  if(value&&MessageBoxW(owner,
    L"Send optional diagnostic summaries to Duluka Studios to help improve NEXT?\n\n"
    L"Only visibility transition counts, active render paint/callback samples, native Present call and busy-drop counters (not display FPS), IPC and error categories collected after enabling. No raw logs, paths, credentials, recordings or device ID. "
    L"Server keeps accepted summaries for up to 7 days. Sends at most once per minute while Launcher is running. Disable any time to stop future sends.",
    L"NEXT - Share diagnostic data",MB_YESNO|MB_ICONINFORMATION|MB_DEFBUTTON2)!=IDYES) {
    std::lock_guard<std::mutex> g(lock);return Result();
  }
  std::lock_guard<std::mutex> g(lock);
  if(!permitted||quitting)return Result(false);
  // On opt-out, suppress future transmission even if writing preference fails.
  if(!value){enabled=false;state="off";++generation;wake.notify_all();return Result(SaveConsent(false));}
  if(!SaveConsent(true))return Result(false);
  enabled=true;state="waiting";++generation;wake.notify_all();return Result();
}
}
