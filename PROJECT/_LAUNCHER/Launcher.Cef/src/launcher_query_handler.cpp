// launcher_query_handler.cpp - see launcher_query_handler.h.
#include "launcher_query_handler.h"

#include <shellapi.h>
#include <winhttp.h>
#include <mutex>
#pragma comment(lib, "winhttp.lib")

#include <sstream>
#include <thread>

#include "include/cef_browser.h"
#include "include/cef_frame.h"
#include "include/cef_task.h"

#include "launcher_json.h"
#include "launcher_feedback.h"
#include "launcher_cbt_status.h"
#include "launcher_version_status.h"
#include "launcher_split_v2.h"
#include "launcher_setup_update.h"
#include "launcher_overlay_access_runtime.h"
#include "launcher_announcement.h"
#include "launcher_announcement_images.h"
#include "launcher_account_pipe_client.h"
#include "launcher_diagnostics.h"
#include "launcher_main.h"
#include "launcher_module_actions.h"
#include "launcher_supervisor.h"
#include "launcher_util.h"
#include "launcher_win.h"

namespace {

volatile LONG g_exit_all_started = 0;



// Launcher and OSC share an explicit locale list: only the bundled OSC
// dictionaries. Never accept a caller-controlled path. The two UIs do not
// share browser cookies/origins.
std::string NormalizeLanguage(std::string code) {
  if(code.size()!=5 || (code[2]!='_'&&code[2]!='-'))return {};
  code[2]='-';
  static const char* allowed[]={"cs-CZ","da-DK","de-DE","el-GR","en-US","en-GB","es-ES","es-MX","fi-FI","fr-FR","hu-HU","it-IT","ja-JP","ko-KR","nl-NL","nb-NO","pl-PL","pt-PT","pt-BR","ru-RU","sk-SK","sl-SI","sv-SE","th-TH","tr-TR","uk-UA","zh-CN","zh-TW"};
  for(auto* value:allowed)if(code==value)return code;return {};
}
bool IsLauncherLanguageSupported(const std::string& language){return !NormalizeLanguage(language).empty();}
bool LanguageRequest(const std::string& value,std::string* locale) {
  // Fixed local Helper route only; backend owns DataOverlay persistence/events.
  HINTERNET session=WinHttpOpen(L"NEXT Launcher",WINHTTP_ACCESS_TYPE_NO_PROXY,WINHTTP_NO_PROXY_NAME,WINHTTP_NO_PROXY_BYPASS,0);
  if(!session)return false;
  WinHttpSetTimeouts(session,300,300,750,1200);
  HINTERNET connect=WinHttpConnect(session,L"127.0.0.1",59014,0);
  const bool post=!value.empty();
  HINTERNET req=connect?WinHttpOpenRequest(connect,post?L"POST":L"GET",L"/api/language",NULL,WINHTTP_NO_REFERER,WINHTTP_DEFAULT_ACCEPT_TYPES,0):NULL;
  bool success=false;std::string body;
  if(req){
   DWORD never=WINHTTP_OPTION_REDIRECT_POLICY_NEVER;WinHttpSetOption(req,WINHTTP_OPTION_REDIRECT_POLICY,&never,sizeof(never));
   std::string payload;
   if(post){std::string code=value;code[2]='_';payload="{\"locale\":\""+code+"\"}";}
   if(WinHttpSendRequest(req,post?L"Content-Type: application/json\r\n":WINHTTP_NO_ADDITIONAL_HEADERS,post?DWORD(-1):0,post?const_cast<char*>(payload.data()):WINHTTP_NO_REQUEST_DATA,static_cast<DWORD>(payload.size()),static_cast<DWORD>(payload.size()),0)&&WinHttpReceiveResponse(req,NULL)){
    DWORD status=0,size=sizeof(status);WinHttpQueryHeaders(req,WINHTTP_QUERY_STATUS_CODE|WINHTTP_QUERY_FLAG_NUMBER,WINHTTP_HEADER_NAME_BY_INDEX,&status,&size,WINHTTP_NO_HEADER_INDEX);
    if(status==200){char buf[512];DWORD n=0;for(int rounds=0;rounds<32;rounds++){if(!WinHttpReadData(req,buf,sizeof(buf),&n))break;if(n==0){launcherjson::JVal output;if(launcherjson::Parse(body,&output)){const auto* field=output.Find("locale");if(field&&field->type==launcherjson::JVal::kNull){locale->clear();success=!post;}else if(field&&field->type==launcherjson::JVal::kStr){*locale=NormalizeLanguage(field->str);success=!locale->empty()&&(!post||*locale==value);}}break;}body.append(buf,n);if(body.size()>8192)break;}}
   }
   WinHttpCloseHandle(req);
  }
  if(connect)WinHttpCloseHandle(connect);WinHttpCloseHandle(session);return success;
}
std::string NormalizeTheme(const std::string& value) { return value=="dark"||value=="light"||value=="system"?value:std::string(); }
bool ThemeRequest(const std::string& value,std::string* theme) {
  // Fixed local Helper route only; backend owns DataOverlay persistence/events.
  HINTERNET session=WinHttpOpen(L"NEXT Launcher",WINHTTP_ACCESS_TYPE_NO_PROXY,WINHTTP_NO_PROXY_NAME,WINHTTP_NO_PROXY_BYPASS,0);
  if(!session)return false;
  WinHttpSetTimeouts(session,300,300,750,1200);
  HINTERNET connect=WinHttpConnect(session,L"127.0.0.1",59014,0);
  const bool post=!value.empty();
  HINTERNET req=connect?WinHttpOpenRequest(connect,post?L"POST":L"GET",L"/api/theme",NULL,WINHTTP_NO_REFERER,WINHTTP_DEFAULT_ACCEPT_TYPES,0):NULL;
  bool success=false;std::string body;
  if(req){
   DWORD never=WINHTTP_OPTION_REDIRECT_POLICY_NEVER;WinHttpSetOption(req,WINHTTP_OPTION_REDIRECT_POLICY,&never,sizeof(never));
   std::string payload;
   if(post){payload="{\"theme\":\""+value+"\"}";}
   if(WinHttpSendRequest(req,post?L"Content-Type: application/json\r\n":WINHTTP_NO_ADDITIONAL_HEADERS,post?DWORD(-1):0,post?const_cast<char*>(payload.data()):WINHTTP_NO_REQUEST_DATA,static_cast<DWORD>(payload.size()),static_cast<DWORD>(payload.size()),0)&&WinHttpReceiveResponse(req,NULL)){
    DWORD status=0,size=sizeof(status);WinHttpQueryHeaders(req,WINHTTP_QUERY_STATUS_CODE|WINHTTP_QUERY_FLAG_NUMBER,WINHTTP_HEADER_NAME_BY_INDEX,&status,&size,WINHTTP_NO_HEADER_INDEX);
    if(status==200){char buf[512];DWORD n=0;for(int rounds=0;rounds<32;rounds++){if(!WinHttpReadData(req,buf,sizeof(buf),&n))break;if(n==0){launcherjson::JVal output;if(launcherjson::Parse(body,&output)){const auto* field=output.Find("theme");if(field&&field->type==launcherjson::JVal::kNull){theme->clear();success=!post;}else if(field&&field->type==launcherjson::JVal::kStr){*theme=NormalizeTheme(field->str);success=!theme->empty()&&(!post||*theme==value);}}break;}body.append(buf,n);if(body.size()>8192)break;}}
   }
   WinHttpCloseHandle(req);
  }
  if(connect)WinHttpCloseHandle(connect);WinHttpCloseHandle(session);return success;
}
std::mutex g_theme_mutex;
std::string ThemeResult(const std::string& value,bool canonical,bool pending) {
 return std::string("{\"value\":\"")+(value.empty()?"dark":value)+"\",\"canonical\":"+(canonical?"true":"false")+",\"pending\":"+(pending?"true":"false")+"}";
}
std::string ReadLauncherTheme() {
 std::lock_guard<std::mutex> lock(g_theme_mutex);
 auto previous=NormalizeTheme(launcherutil::ReadConfigString(L"Launcher",L"Theme"));
 auto pending=NormalizeTheme(launcherutil::ReadConfigString(L"Launcher",L"PendingTheme"));
 std::string canonical;
 if(ThemeRequest("",&canonical)){
  if(!pending.empty()){
   std::string written;if(ThemeRequest(pending,&written)){canonical=written;launcherutil::WriteConfigString(L"Launcher",L"PendingTheme","");pending.clear();}
   else return ThemeResult(pending,false,true);
  }
  if(!canonical.empty()){if(previous!=canonical)launcherutil::WriteConfigString(L"Launcher",L"Theme",canonical);return ThemeResult(canonical,true,false);}
 }
 return ThemeResult(!pending.empty()?pending:previous,false,!pending.empty());
}
std::string SaveLauncherTheme(const std::string& input) {
 std::lock_guard<std::mutex> lock(g_theme_mutex);
 auto value=NormalizeTheme(input);if(value.empty())return "{\"ok\":false}";
 if(!launcherutil::WriteConfigString(L"Launcher",L"Theme",value)||!launcherutil::WriteConfigString(L"Launcher",L"PendingTheme",value))return "{\"ok\":false}";
 std::string canonical;if(ThemeRequest(value,&canonical)){launcherutil::WriteConfigString(L"Launcher",L"PendingTheme","");return "{\"ok\":true,\"published\":true,\"pending\":false}";}
 return "{\"ok\":true,\"published\":false,\"pending\":true}";
}
std::mutex g_language_mutex;
std::string LocalLanguage(){return NormalizeLanguage(launcherutil::ReadConfigString(L"Language",L"Locale"));}
std::string LocaleResult(const std::string& language,bool canonical,bool pending){
 return std::string("{\"language\":")+(language.empty()?"null":"\""+language+"\"")+",\"canonical\":"+(canonical?"true":"false")+",\"pending\":"+(pending?"true":"false")+"}";
}
std::string ReadLauncherLocale(){
 std::lock_guard<std::mutex> lock(g_language_mutex);
 auto previous=LocalLanguage(),pending=NormalizeLanguage(launcherutil::ReadConfigString(L"Language",L"PendingLocale"));
 std::string canonical;
 if(LanguageRequest("",&canonical)){
  if(!pending.empty()){std::string written;if(LanguageRequest(pending,&written)){canonical=written;launcherutil::WriteConfigString(L"Language",L"PendingLocale","");pending.clear();}else return LocaleResult(pending,false,true);}
  if(!canonical.empty()){if(previous!=canonical)launcherutil::WriteConfigString(L"Language",L"Locale",canonical);return LocaleResult(canonical,true,false);}
 }
 return LocaleResult(!pending.empty()?pending:previous,false,!pending.empty());
}
std::string SaveLauncherLocale(const std::string& input){
 std::lock_guard<std::mutex> lock(g_language_mutex);
 auto value=NormalizeLanguage(input);if(value.empty())return "{\"ok\":false}";
 // Only explicit user selection writes a pending preference. Never promote an unsolicited fallback.
 if(!launcherutil::WriteConfigString(L"Language",L"Locale",value)||!launcherutil::WriteConfigString(L"Language",L"PendingLocale",value))return "{\"ok\":false}";
 std::string canonical;if(LanguageRequest(value,&canonical)){launcherutil::WriteConfigString(L"Language",L"PendingLocale","");return "{\"ok\":true,\"published\":true,\"pending\":false}";}
 return "{\"ok\":true,\"published\":false,\"pending\":true}";
}
 
// EXIT ALL runs the process shutdown in a worker and posts the final window
// close back to CEF's UI thread after the owned processes have been handled.
class QueryHandlerUiTask : public CefTask {
 public:
  explicit QueryHandlerUiTask(void (*callback)()) : callback_(callback) {}
  void Execute() override {
    if (callback_) callback_();
  }

 private:
  void (*callback_)();
  IMPLEMENT_REFCOUNTING(QueryHandlerUiTask);
};

void RespondOk(CefRefPtr<CefMessageRouterBrowserSide::Callback> callback,
               const std::string& response) {
  callback->Success(response);
}

void RespondFail(CefRefPtr<CefMessageRouterBrowserSide::Callback> callback,
                 int code, const std::string& message) {
  callback->Failure(code, message);
}

}  // namespace

LauncherQueryHandler::LauncherQueryHandler(HWND host_wnd)
    : host_wnd_(host_wnd) {}

LauncherQueryHandler::~LauncherQueryHandler() {}

void LauncherQueryHandler::FireInitialPush() {
  if (initial_push_cb_ && supervisor_) {
    initial_push_cb_(supervisor_->Snapshot().ToJson());
  }
}

bool LauncherQueryHandler::OnQuery(CefRefPtr<CefBrowser> browser,
                                   CefRefPtr<CefFrame> frame, int64_t query_id,
                                   const CefString& request, bool persistent,
                                   CefRefPtr<Callback> callback) {
  // Privileged CEF bridge is usable ONLY from our own ephemeral loopback
  // static page. --url testing overrides and child/remote frames are untrusted.
  const auto* launch = GetLaunchParams();
  const std::string frame_url = frame ? frame->GetURL().ToString() : "";
  if (!frame || !frame->IsMain() || !launch ||
      frame_url != launch->trusted_url) {
    RespondFail(callback, -4, "untrusted launcher page");
    return true;
  }
  const std::string request_str = request.ToString();

  // Malformed-request ladder — parity with ShareQueryHandler::OnQuery.
  launcherjson::JVal req;
  if (!launcherjson::Parse(request_str, &req)) {
    RespondFail(callback, -3, "bad request json");
    return true;
  }
  if (req.type != launcherjson::JVal::kObj) {
    RespondFail(callback, -3, "request not object");
    return true;
  }
  const std::string cmd = launcherjson::GetStr(req, "command");
  if (cmd.empty()) {
    RespondFail(callback, -3, "no command");
    return true;
  }

  if (cmd == "LAUNCHER_IMPORT_BACKGROUND") {
    std::wstring image_path;
    const auto selected = launchermodules::PickBackground(host_wnd_, &image_path);
    if (!selected.ok) {
      RespondOk(callback, selected.cancelled
          ? "{\"ok\":false,\"cancelled\":true}"
          : "{\"ok\":false,\"error\":\"background selection failed\"}");
      return true;
    }
    std::thread([callback, image_path]() {
      const auto result = launchermodules::RunInstalledScript(
          L"import-background.ps1", L"-ImageFile", image_path);
      launcherutil::LogLine(std::string("background import ") +
          (result.ok ? "success" : result.message));
      RespondOk(callback, result.ok ? "{\"ok\":true}"
                                    : "{\"ok\":false,\"error\":\"background import failed\"}");
    }).detach();
    return true;
  }

  if (cmd == "LAUNCHER_INSTALL_APPEARANCE") {
    std::wstring file;
    const auto selection = launchermodules::PickPackage(host_wnd_, &file);
    if (!selection.ok) {
      RespondOk(callback, selection.cancelled
          ? "{\"ok\":false,\"cancelled\":true}"
          : "{\"ok\":false,\"error\":\"file selection failed\"}");
      return true;
    }
    std::thread([callback, file]() {
      const auto result = launchermodules::RunInstalledScript(
          L"install-appearance-module.ps1", L"-Package", file);
      launcherutil::LogLine(std::string("appearance install ") +
          (result.ok ? "success" : result.message));
      RespondOk(callback, result.ok ? "{\"ok\":true}"
                                    : "{\"ok\":false,\"error\":\"package installation failed\"}");
    }).detach();
    return true;
  }

  if (cmd == "LAUNCHER_UNINSTALL_APPEARANCE") {
    const std::string id = launcherjson::GetStr(req, "id");
    if (!launchermodules::ValidModuleId(id)) {
      RespondFail(callback, -3, "invalid appearance module id");
      return true;
    }
    std::thread([callback, id]() {
      const auto result = launchermodules::RunInstalledScript(
          L"uninstall-appearance-module.ps1", L"-Id",
          launcherutil::Utf8ToWide(id));
      launcherutil::LogLine(std::string("appearance remove ") +
          (result.ok ? "success" : result.message));
      RespondOk(callback, result.ok ? "{\"ok\":true}"
                                    : "{\"ok\":false,\"error\":\"module removal failed\"}");
    }).detach();
    return true;
  }

  if (cmd == "LAUNCHER_GET_LANGUAGE") {
    std::thread([callback](){RespondOk(callback,ReadLauncherLocale());}).detach();
    return true;
  }

  if (cmd == "LAUNCHER_SET_LANGUAGE") {
    const std::string lang = launcherjson::GetStr(req, "language");
    std::thread([callback,lang](){RespondOk(callback,SaveLauncherLocale(lang));}).detach();
    return true;
  }

  if (cmd == "LAUNCHER_GET_STATE") {
    // Snapshot performs process and loopback-port probes. Keep that work off
    // the CEF UI thread so a slow Windows process/socket query cannot stall
    // painting or input.
    LauncherSupervisor* supervisor = supervisor_;
    std::thread([supervisor, callback]() {
      RespondOk(callback, supervisor ? supervisor->Snapshot().ToJson()
                                     : std::string("{}"));
    }).detach();
    return true;
  }

  if (cmd == "LAUNCHER_GET_FEEDBACK_ONLINE_STATUS") {
    std::thread([callback](){RespondOk(callback,launcheraccount::Send("feedback_status","{}"));}).detach();return true;
  }
  if (cmd == "LAUNCHER_SUBMIT_FEEDBACK_ONLINE") {
    const auto* consent=req.Find("consent");const auto id=launcherjson::GetStr(req,"submissionId"),category=launcherjson::GetStr(req,"category"),message=launcherjson::GetStr(req,"message");
    if(request_str.size()>16384||req.obj.size()!=5||!consent||!consent->AsBool()||!launchfeedback::ValidId(id)||!launchfeedback::ValidMessage(message)||(category!="general"&&category!="bug"&&category!="feature")){RespondOk(callback,"{\"ok\":false,\"error\":\"invalid_feedback\"}");return true;}
    auto payload=req;payload.obj.erase(std::remove_if(payload.obj.begin(),payload.obj.end(),[](const auto& e){return e.first=="command";}),payload.obj.end());
    auto data=launcherjson::Serialize(payload);
    std::thread([callback,data=std::move(data)]()mutable{RespondOk(callback,launcheraccount::Send("feedback_submit",std::move(data)));}).detach();return true;
  }
  if (cmd == "LAUNCHER_GET_FEEDBACK_STATUS") {

    RespondOk(callback, launchfeedback::Status(launcherutil::GetLocalDataDir()));return true;
  }
  if (cmd == "LAUNCHER_SUBMIT_FEEDBACK") {
    RespondOk(callback, request_str.size()>16384 ? "{\"ok\":false,\"accepted\":false,\"code\":\"invalid_feedback\"}" : launchfeedback::Submit(req,launcherutil::GetLocalDataDir()));return true;
  }

  if (cmd == "LAUNCHER_GET_DIAGNOSTICS") {
    RespondOk(callback, launchdiag::Status());return true;
  }
  if (cmd == "LAUNCHER_SET_DIAGNOSTICS") {
    const auto* value=req.Find("value");
    if(!value || value->type!=launcherjson::JVal::kBool){RespondFail(callback,-3,"boolean required");return true;}
    RespondOk(callback,launchdiag::Set(host_wnd_,value->b));return true;
  }
  if (cmd == "LAUNCHER_GET_THEME") {
    std::thread([callback](){RespondOk(callback,ReadLauncherTheme());}).detach();
    return true;
  }
  if (cmd == "LAUNCHER_SET_THEME") {
    const auto theme=launcherjson::GetStr(req,"value");
    std::thread([callback,theme](){RespondOk(callback,SaveLauncherTheme(theme));}).detach();
    return true;
  }

  if (cmd == "LAUNCHER_APPLY_FRAME_THEME") {
    const auto theme=launcherjson::GetStr(req,"value");
    const bool ok=theme=="dark"||theme=="light";if(ok)launcherwin::SetFrameLightTheme(host_wnd_,theme=="light");
    RespondOk(callback,ok?"{\"ok\":true}":"{\"ok\":false}");return true;
  }
  if (cmd == "LAUNCHER_GET_BUILD_ANNOUNCEMENTS") {
    const auto key=launcherjson::GetStr(req,"build");const auto* rev=req.Find("image_revision");unsigned long long revision=GetTickCount64();
    if(!launchannounce::Scope(key)||(req.obj.size()!=2&&req.obj.size()!=3)||(req.obj.size()==3&&(!rev||rev->type!=launcherjson::JVal::kNum||rev->num<1||rev->num>9007199254740991.0||rev->num!=static_cast<unsigned long long>(rev->num)))){RespondOk(callback,"{\"ok\":false}");return true;}if(rev)revision=static_cast<unsigned long long>(rev->num);
    std::thread([callback,key,revision](){
      const std::string fail="{\"ok\":false}";
      auto localize=[&](const std::string& response,bool privateImage=false){launcherjson::JVal dto;if(!launcherjson::Parse(response,&dto)||!launcherjson::GetBool(dto,"ok"))return response;for(auto& doc:dto.obj)if(doc.first=="document")for(auto& builds:doc.second.obj)if(builds.first=="builds")for(auto& entry:builds.second.arr)for(auto& list:entry.obj)if(list.first=="banners"){
        std::vector<std::pair<launcherjson::JVal*,std::future<std::string>>> jobs;for(auto& banner:list.second.arr)for(auto& field:banner.obj)if(field.first=="url_banner"&&field.second.type==launcherjson::JVal::kStr&&!launchannounceimage::DriveId(field.second.str).empty()){auto url=field.second.str;jobs.emplace_back(&field.second,std::async(std::launch::async,[url,revision,privateImage](){return privateImage?launchannounceimage::InlinePrivate(url,revision):launchannounceimage::Warm(url,revision);}));}for(auto& job:jobs)job.first->str=job.second.get();}
        return launcherjson::Serialize(dto);};
      if(key=="no_channel"){RespondOk(callback,localize(launchannounce::Scoped(launchannounce::ReadPinned(),key,"",true,false)));return;}
      auto getVisible=[&](){std::vector<launchsplitv2::ChannelRow> rows;const auto body=launchsplitv2::Fetch("build");if(!launchsplitv2::Catalog(body,[](const std::string& id){return launchupdate::Entitled({id,{},{},{},{}});},&rows))return launchsplitv2::ChannelRow{};for(const auto& row:rows){auto id=row.id;for(auto& c:id)if(c>='A'&&c<='Z')c+=32;if(id==key)return row;}return launchsplitv2::ChannelRow{};};
      const auto row=getVisible();if(row.id.empty()){RespondOk(callback,fail);return;}const auto doc=launchannounce::ReadPinned();const auto after=getVisible();if(after.id!=row.id||after.visible!=row.visible){RespondOk(callback,fail);return;}
      const auto response=launchannounce::Scoped(doc,key,"",true,after.accessGranted);if(after.visible=="public"){RespondOk(callback,localize(response));return;}if(after.visible!="private"||!after.accessGranted){RespondOk(callback,fail);return;}const auto privateResponse=localize(response,true);const auto confirmed=getVisible();if(confirmed.id!=after.id||confirmed.visible!="private"||!confirmed.accessGranted){RespondOk(callback,fail);return;}RespondOk(callback,privateResponse);
    }).detach();return true;
  }
  if (cmd == "LAUNCHER_OPEN_BUILD_ANNOUNCEMENT") {
    // Explicit UI click only and fixed owner project website safe destinations.
    const auto url=launcherjson::GetStr(req,"url");
    const bool safe=launchannounce::SafeLink(url);
    if(!safe||req.obj.size()!=2){RespondOk(callback,"{\"ok\":false}");return true;}
    const auto w=launcherutil::Utf8ToWide(url);const HINSTANCE r=ShellExecuteW(NULL,L"open",w.c_str(),NULL,NULL,SW_SHOWNORMAL);
    RespondOk(callback,reinterpret_cast<INT_PTR>(r)>32?"{\"ok\":true}":"{\"ok\":false}");return true;
  }
  // Display-only verified metadata. Never supplies InstalledIdentity or enables an action.
  if (cmd == "LAUNCHER_GET_VERIFIED_BUILD_METADATA") {
    std::thread([callback](){
      const std::string failed="{\"ok\":false}";
      HINTERNET session=WinHttpOpen(L"NEXT Launcher",WINHTTP_ACCESS_TYPE_NO_PROXY,WINHTTP_NO_PROXY_NAME,WINHTTP_NO_PROXY_BYPASS,0);
      if(!session){RespondOk(callback,failed);return;}
      WinHttpSetTimeouts(session,300,300,750,1500);
      HINTERNET connection=WinHttpConnect(session,L"127.0.0.1",59012,0);
      HINTERNET req=connection?WinHttpOpenRequest(connection,L"GET",L"/v1/status",NULL,WINHTTP_NO_REFERER,WINHTTP_DEFAULT_ACCEPT_TYPES,0):NULL;
      std::string body,reply=failed;
      if(req && WinHttpSendRequest(req,WINHTTP_NO_ADDITIONAL_HEADERS,0,WINHTTP_NO_REQUEST_DATA,0,0,0) && WinHttpReceiveResponse(req,NULL)){
        DWORD status=0,size=sizeof(status);
        if(WinHttpQueryHeaders(req,WINHTTP_QUERY_STATUS_CODE|WINHTTP_QUERY_FLAG_NUMBER,WINHTTP_HEADER_NAME_BY_INDEX,&status,&size,WINHTTP_NO_HEADER_INDEX)&&status==200){
          bool complete=false;
          for(int i=0;i<32;i++){char buf[512];DWORD n=0;if(!WinHttpReadData(req,buf,sizeof(buf),&n))break;if(!n){complete=true;break;}body.append(buf,n);if(body.size()>8192)break;}
          launcherjson::JVal dto;
          if(complete&&launcherjson::Parse(body,&dto)){
            const auto* metadata=dto.Find("verifiedBuildMetadata");
            if(metadata&&metadata->type==launcherjson::JVal::kObj&&launcherjson::GetBool(*metadata,"signatureValid")&&launcherjson::GetBool(*metadata,"programFilesValid")){
              const auto* name=metadata->Find("build");const auto* version=metadata->Find("version");
              if(name&&version&&name->type==launcherjson::JVal::kStr&&version->type==launcherjson::JVal::kStr){
                launcherjson::JVal out;out.type=launcherjson::JVal::kObj;
                launcherjson::JVal ok;ok.type=launcherjson::JVal::kBool;ok.b=true;out.obj.emplace_back("ok",ok);
                out.obj.emplace_back("channel",*name);out.obj.emplace_back("release",*version);
                reply=launcherjson::Serialize(out);
              }
            }
          }
        }
      }
      if(req)WinHttpCloseHandle(req);if(connection)WinHttpCloseHandle(connection);WinHttpCloseHandle(session);
      RespondOk(callback,reply);
    }).detach();return true;
  }
  if (cmd == "LAUNCHER_GET_INSTALLED_BUILD_PRESENCE") {
    // Protected local installed identity is independent of account entitlement.
    // Only receipt channel/release are returned, never archive hashes or V2 data.
    std::thread([callback](){
      const auto installed=launchoverlay::ReadInstalledIdentity();
      if(installed.presence!=launchoverlay::InstalledPresence::Present){
        if(installed.presence==launchoverlay::InstalledPresence::Unknown){RespondOk(callback,"{\"ok\":true,\"presence\":\"unavailable\",\"localBuildEvidence\":\""+launchoverlay::LocalBuildEvidence()+"\"}");return;}if(installed.presence==launchoverlay::InstalledPresence::Error){RespondOk(callback,"{\"ok\":true,\"presence\":\"error\"}");return;}RespondOk(callback,installed.presence==launchoverlay::InstalledPresence::Absent?"{\"ok\":true,\"presence\":\"absent\"}":"{\"ok\":true,\"presence\":\"invalid\"}");return;
      }
      launcherjson::JVal out;out.type=launcherjson::JVal::kObj;
      launcherjson::JVal ok;ok.type=launcherjson::JVal::kBool;ok.b=true;out.obj.emplace_back("ok",ok);
      auto put=[&](const char* key,const std::string& value){launcherjson::JVal v;v.type=launcherjson::JVal::kStr;v.str=value;out.obj.emplace_back(key,std::move(v));};
      put("presence","present");put("channel",installed.channel);put("release",installed.release);RespondOk(callback,launcherjson::Serialize(out));
    }).detach();return true;
  }
  if (cmd == "LAUNCHER_GET_OVERLAY_ACCESS") {
    std::thread([callback](){
      const auto a=launchoverlay::ReadOverlayAccess();
      if(a==launchoverlay::OverlayAccess::Locked){launcherjson::JVal runtime;if(launcherjson::Parse(launcheraccount::Send("build_runtime_status","{}"),&runtime)&&launchoverlay::True(launchoverlay::Field(launchoverlay::Field(&runtime,"body"),"reconnectRequired"))){RespondOk(callback,"{\"ok\":true,\"allowed\":false,\"lane\":\"locked\",\"reconnectRequired\":true}");return;}}
       RespondOk(callback,a==launchoverlay::OverlayAccess::Product?"{\"ok\":true,\"allowed\":true,\"lane\":\"Product\"}":"{\"ok\":true,\"allowed\":false,\"lane\":\"locked\"}");
    }).detach();return true;
  }
  if (cmd == "LAUNCHER_SET_OVERLAY_UI") {
    const auto value=launcherjson::GetStr(req,"value");
    std::thread([callback,value](){
    if(launchoverlay::ReadOverlayAccess()==launchoverlay::OverlayAccess::Locked){RespondOk(callback,"{\"ok\":false}");return;}
    const auto root=launcherutil::GetRootDir();
    const bool valid=value=="next" || value=="legacy";
    const bool installed=value=="next" || (launcherutil::FileExists(launcherutil::JoinPath(root,L"Overlay On-Screen Control\\NEXT OSC73\\NEXT OSC.exe")) && launcherutil::FileExists(launcherutil::JoinPath(root,L"Overlay On-Screen Control\\NEXT WBHelper\\NEXT WBHelper.exe")) && launcherutil::FileExists(launcherutil::JoinPath(root,L"Runtime\\CEF\\libcef.dll")));
    const bool ok=valid && installed && !launcherutil::ReadConfigBool(L"OSC",L"Enabled",false) && launcherutil::WriteConfigString(L"Overlay",L"OverlayUi",value);
    RespondOk(callback,ok?"{\"ok\":true}":"{\"ok\":false}");}).detach();return true;
  }
  if (cmd == "LAUNCHER_SET_OVERLAY") {
    // Power toggle for the complete selected overlay engine. The WinForm
    // hub or NEXT Container owns starting/stopping its engine's service family.
    const bool value = launcherjson::GetBool(req, "value");
    LauncherSupervisor* supervisor = supervisor_;
    std::thread([callback,value,supervisor](){
    if(launchoverlay::ReadOverlayAccess()==launchoverlay::OverlayAccess::Locked){RespondOk(callback,"{\"ok\":false}");return;}
    const bool ok = launcherutil::WriteConfigBool(
        L"OSC", L"Enabled", value);
    if (ok && supervisor) {
      if (value) {
        supervisor->StartEngineOverlayChainAsync();
      } else {
        // A hung OSC HTTP handler must not block the CEF message loop.
        std::thread([supervisor]() { supervisor->StopCefOverlay(); }).detach();
      }
    }
    RespondOk(callback, ok ? "{\"ok\":true}" : "{\"ok\":false}");
    }).detach();return true;
  }

  if (cmd == "LAUNCHER_OPEN_OVERLAY") {
    auto* supervisor = supervisor_;
    std::thread([supervisor, callback]() {
      const bool ok = supervisor && supervisor->SendOpenOverlay(); // native supervisor performs fresh strict gate
      RespondOk(callback, ok ? "{\"ok\":true}" : "{\"ok\":false}");
    }).detach();
    return true;
  }

  if (cmd == "LAUNCHER_GET_LOCAL_LAUNCHER_VERSION") {
    if(req.obj.size()!=1){RespondFail(callback,-3,"invalid version request");return true;}
    const auto local=launchversion::LocalLauncherVersion();std::array<unsigned,4> parts{};
    if(!launchversion::Version(local,&parts)){RespondOk(callback,"{\"ok\":false}");return true;}
    auto v=launchannounce::Obj();v.obj.emplace_back("ok",launchannounce::Bool(true));v.obj.emplace_back("version",launchannounce::String(local));v.obj.emplace_back("qa",launchannounce::Bool(launchversion::Rc104TestFeed()));RespondOk(callback,launcherjson::Serialize(v));return true;
  }
  if (cmd == "LAUNCHER_GET_CHANNEL_CATALOG") {
    if(req.obj.size()!=1){RespondFail(callback,-3,"invalid catalog request");return true;}
    std::thread([callback](){
      std::vector<launchsplitv2::ChannelRow> rows;
      const auto body=launchsplitv2::Fetch("build");
      if(!launchsplitv2::Catalog(body,[](const std::string& channel){return launchupdate::Entitled({channel,{},{},{},{}});},&rows)){RespondOk(callback,"{\"ok\":false}");return;}
      const auto installed=launchoverlay::ReadInstalledIdentity();
      auto out=launchannounce::Obj();out.obj.emplace_back("ok",launchannounce::Bool(true));launcherjson::JVal list;list.type=launcherjson::JVal::kArr;
      for(const auto& row:rows){
        auto r=launchannounce::Obj();auto put=[&](const char* key,const std::string& x){r.obj.emplace_back(key,launchannounce::String(x));};auto flag=[&](const char* key,bool value){r.obj.emplace_back(key,launchannounce::Bool(value));};
        put("channel",row.id);put("visible",row.visible);put("version",row.version);flag("ok",true);flag("accessGranted",row.accessGranted);flag("installEligible",row.visible=="public"||row.accessGranted);flag("packageReady",row.available);flag("available",row.available);
        // Until the new signed Setup catalog is installed, no install command is enabled.
        flag("setupReady",false);flag("setupStageReady",false);
        const bool local=installed.presence==launchoverlay::InstalledPresence::Present&&installed.channel==row.id;flag("installed",local);if(local)put("installedVersion",installed.release);
        launchoverlay::IdentityMatch match;if(local&&row.available)match=launchoverlay::MatchCurrent(installed,row.id,row.version,row.sha256);flag("packageMatchKnown",match.known);flag("packageMatches",match.matches);
        list.arr.push_back(std::move(r));
      }
      out.obj.emplace_back("rows",std::move(list));RespondOk(callback,launcherjson::Serialize(out));
    }).detach();return true;
  }
  if (cmd == "LAUNCHER_GET_VERSION_STATUS") {
    const auto* tag=req.Find("channel");const std::string expected=tag?tag->AsString():"CBTTEST";if(launchversion::ChannelKey(expected).empty()||req.obj.size()>2){RespondFail(callback,-3,"bad update channel");return true;}std::thread([callback,expected](){if(expected=="Global"){
            launchsplitv2::Release launcher,runtime;
      const bool launcherOk=launchsplitv2::Parse(launchsplitv2::Fetch("launcher"),"launcher",&launcher)&&launcher.available;
      const bool runtimeOk=launchsplitv2::Parse(launchsplitv2::Fetch("runtime"),"runtime",&runtime)&&runtime.available;
      auto v=launchannounce::Obj();v.obj.emplace_back("ok",launchannounce::Bool(true));v.obj.emplace_back("channel",launchannounce::String("Global"));
      v.obj.emplace_back("version",launchannounce::String(launcherOk?launcher.version:std::string{}));v.obj.emplace_back("localVersion",launchannounce::String(launchversion::LocalLauncherVersion()));
      v.obj.emplace_back("packageReady",launchannounce::Bool(launcherOk));v.obj.emplace_back("setupReady",launchannounce::Bool(false));v.obj.emplace_back("setupStageReady",launchannounce::Bool(false));
      auto rt=launchannounce::Obj();rt.obj.emplace_back("ok",launchannounce::Bool(runtimeOk));rt.obj.emplace_back("version",launchannounce::String(runtimeOk?runtime.version:std::string{}));rt.obj.emplace_back("localVersion",launchannounce::String(launchsplitv2::LocalRuntimeDisplayVersion()));rt.obj.emplace_back("packageReady",launchannounce::Bool(runtimeOk));v.obj.emplace_back("runtime",std::move(rt));
      RespondOk(callback,launcherjson::Serialize(v));return;}
const auto publicBody=launchversion::ReadPublicBody();
      auto result=launchversion::Normalize(publicBody,expected,true);
      if(expected=="Global")result=launchversion::WithLocalLauncherVersion(std::move(result),launchversion::LocalLauncherVersion());
      if(expected=="CBTTEST"||expected=="CBT1"){launcherjson::JVal v;if(launcherjson::Parse(result,&v)&&launcherjson::GetBool(v,"ok")){
        const bool granted=launchupdate::Entitled({expected,{},{},{},{}});
        const auto local=launchoverlay::ReadInstalledIdentity();const bool installed=local.presence==launchoverlay::InstalledPresence::Present&&local.channel==expected;
        if(!granted&&!installed){RespondOk(callback,"{\"ok\":false,\"accessGranted\":false}");return;}
        const auto publicVersion=launcherjson::GetStr(v,"version");
        if(!granted){
          // Verified local installed exception: explicit read-only fields only.
          v=launchannounce::Obj();v.obj.emplace_back("ok",launchannounce::Bool(true));v.obj.emplace_back("channel",launchannounce::String(expected));v.obj.emplace_back("version",launchannounce::String(publicVersion));v.obj.emplace_back("readOnlyInstalled",launchannounce::Bool(true));
        }
        v.obj.emplace_back("accessGranted",launchannounce::Bool(granted));v.obj.emplace_back("installed",launchannounce::Bool(installed));
        launcherjson::JVal published;launchoverlay::IdentityMatch match;
        if(installed&&launcherjson::Parse(publicBody,&published)){
          const auto* u=launchoverlay::Field(launchversion::ReleaseObject(published,expected),"update");const auto* h=launchoverlay::Field(u,"sha256");
          const auto remote=h?h->AsString():"";match=launchoverlay::MatchCurrent(local,expected,publicVersion,remote);
        }
        if(!granted&&!launchoverlay::SameIdentity(local,launchoverlay::ReadInstalledIdentity())){RespondOk(callback,"{\"ok\":false,\"accessGranted\":false}");return;}
        if(installed)v.obj.emplace_back("installedVersion",launchannounce::String(local.release));
        v.obj.emplace_back("packageMatchKnown",launchannounce::Bool(match.known));
        v.obj.emplace_back("packageMatches",launchannounce::Bool(match.matches));
        result=launcherjson::Serialize(v);
      }}
      RespondOk(callback,result);}).detach();return true;
  }
  if (cmd == "LAUNCHER_BEGIN_UPDATE") {
    const auto channel=launcherjson::GetStr(req,"channel"),version=launcherjson::GetStr(req,"version");
    const bool uninstall=req.obj.size()==4&&launcherjson::GetStr(req,"operation")=="Uninstall";if(req.obj.size()!=3&&!uninstall){RespondFail(callback,-3,"bad update request");return true;}
    auto close=request_close_cb_;
    std::thread([callback,channel,version,close,uninstall](){launchoverlay::InstalledIdentity before;{before=launchoverlay::ReadInstalledIdentity();if(before.presence==launchoverlay::InstalledPresence::Invalid||before.presence==launchoverlay::InstalledPresence::Error||before.presence==launchoverlay::InstalledPresence::Unknown){RespondOk(callback,"{\"ok\":false,\"code\":\"installed_identity_unverified\"}");return;}if(before.presence==launchoverlay::InstalledPresence::Present&&before.channel==channel){std::array<unsigned,4> installed{},remote{};if(!launchversion::Version(before.release,&installed)||!launchversion::Version(version,&remote)||remote<installed){RespondOk(callback,"{\"ok\":false,\"code\":\"already_current\"}");return;}}}const bool selected=before.presence==launchoverlay::InstalledPresence::Present&&before.channel==channel;if(uninstall&&(!selected||before.release!=version)){RespondOk(callback,"{\"ok\":false,\"code\":\"installed_identity_unverified\"}");return;}const std::string operation=uninstall?"Uninstall":(channel=="Global"||selected?"Update":"Install");auto result=launchupdate::Begin(channel,version,[before](){const auto after=launchoverlay::ReadInstalledIdentity();return (before.presence==launchoverlay::InstalledPresence::Absent&&after.presence==launchoverlay::InstalledPresence::Absent)||launchoverlay::SameIdentity(before,after);},operation);const bool launched=result=="{\"ok\":true,\"launched\":true}";RespondOk(callback,result);if(launched&&close)CefPostTask(TID_UI,new QueryHandlerUiTask(close));}).detach();
    return true;
  }
  if (cmd == "LAUNCHER_GET_UPDATE_NOTIFICATIONS") {
    RespondOk(callback,launcherutil::ReadConfigString(L"Launcher",L"UpdateNotifications")=="off"?"{\"ok\":true,\"enabled\":false}":"{\"ok\":true,\"enabled\":true}");return true;
  }
  if (cmd == "LAUNCHER_SET_UPDATE_NOTIFICATIONS") {
    const auto* v=req.Find("enabled");if(!v||v->type!=launcherjson::JVal::kBool||req.obj.size()!=2){RespondFail(callback,-3,"bad notification preference");return true;}
    const bool ok=launcherutil::WriteConfigString(L"Launcher",L"UpdateNotifications",v->b?"on":"off");RespondOk(callback,ok?(v->b?"{\"ok\":true,\"enabled\":true}":"{\"ok\":true,\"enabled\":false}"):"{\"ok\":false}");return true;
  }
  if (cmd == "LAUNCHER_GET_CBT1_PUBLIC_STATUS") {
    std::thread([callback](){RespondOk(callback,launchercbt::ReadPublic());}).detach();
    return true;
  }
  if (cmd == "LAUNCHER_OPEN_DISCOVER_SITE") {
    // Fixed website destinations only, never a caller-supplied URL.
    const auto id=launcherjson::GetStr(req,"id");
    if(req.obj.size()!=2){RespondFail(callback,-3,"bad discover request");return true;}
    const wchar_t* url=nullptr;
    if(id=="d101")url=L"https://duluka-studios.pages.dev/";
    else if(id=="d102")url=L"https://duluka-community.pages.dev/";
    else if(id=="d103")url=L"https://nv-ontology.pages.dev/";
    else {RespondFail(callback,-3,"unknown discover site");return true;}
    const HINSTANCE r=ShellExecuteW(NULL,L"open",url,NULL,NULL,SW_SHOWNORMAL);
    RespondOk(callback,reinterpret_cast<INT_PTR>(r)>32?"{\"ok\":true}":"{\"ok\":false}");return true;
  }
  if (cmd == "LAUNCHER_OPEN_CBT1") {
    const HINSTANCE r=ShellExecuteW(NULL,L"open",L"https://shadowplay-next.pages.dev/cbt/",NULL,NULL,SW_SHOWNORMAL);
    RespondOk(callback,reinterpret_cast<INT_PTR>(r)>32?"{\"ok\":true}":"{\"ok\":false}");return true;
  }
  if (cmd == "LAUNCHER_OPEN_OBT3") {
    // Legacy OBT3 banner link (Main.vb OBT3_Click).
    HINSTANCE r = ShellExecuteW(NULL, L"open",
                                L"https://scotcsduluka.github.io/"
                                L"NVIDIA-Shadowplay/obt3.html",
                                NULL, NULL, SW_SHOWNORMAL);
    RespondOk(callback, reinterpret_cast<INT_PTR>(r) > 32 ? "{\"ok\":true}"
                                                          : "{\"ok\":false}");
    return true;
  }

  if (cmd == "LAUNCHER_ACCOUNT_COMMAND") {
    const std::string action=launcherjson::GetStr(req,"action");
    if(action=="build_identity_status"||action=="build_identity_match"||action=="setup_prepare"||action=="setup_install"||action=="setup_redeem"||action=="setup_retire"){RespondFail(callback,-3,"internal identity query");return true;}
    const auto* payload=req.Find("payload");
    if(!payload||payload->type!=launcherjson::JVal::kObj){RespondFail(callback,-3,"bad account payload");return true;}
    auto data=launcherjson::Serialize(*payload);
    std::thread([callback,action,data=std::move(data)]() mutable {RespondOk(callback,launcheraccount::Send(action,std::move(data)));}).detach();
    return true;
  }
  if (cmd == "LAUNCHER_OPEN_ACCOUNT_PORTAL") {
    const std::string mode=launcherjson::GetStr(req,"mode");
    const wchar_t* url=L"https://duluka-studios.pages.dev/account/?from=studio";
    if(mode=="register")url=L"https://duluka-studios.pages.dev/account/?mode=register";
    else if(mode=="forgot")url=L"https://duluka-community.pages.dev/auth/forgot/";
    else if(!mode.empty()&&mode!="login"){RespondFail(callback,-3,"bad portal mode");return true;}
    const HINSTANCE r=ShellExecuteW(NULL,L"open",url,NULL,NULL,SW_SHOWNORMAL);
    RespondOk(callback,reinterpret_cast<INT_PTR>(r)>32?"{\"ok\":true}":"{\"ok\":false}");
    return true;
  }

  if (cmd == "LAUNCHER_DRAG") {
    launcherwin::BeginWindowDrag(host_wnd_);
    RespondOk(callback, "{\"ok\":true}");
    return true;
  }

  if (cmd == "LAUNCHER_MINIMIZE") {
    launcherwin::Minimize(host_wnd_);
    RespondOk(callback, "{\"ok\":true}");
    return true;
  }

  if (cmd == "LAUNCHER_CLOSE") {
    // Plain close: processes keep running (Main.vb RadioButton1 contract).
    RespondOk(callback, "{\"ok\":true}");
    if (request_close_cb_) request_close_cb_();
    return true;
  }

  if (cmd == "LAUNCHER_EXIT_ALL") {
    // The browser can still receive input while cleanup runs; only start one
    // shutdown worker so repeated clicks cannot race multiple kill passes.
    if (InterlockedCompareExchange(&g_exit_all_started, 1, 0) != 0) {
      RespondOk(callback, "{\"ok\":true}");
      return true;
    }
    // Installer-mode exit: do process/file I/O away from the CEF UI thread,
    // then post the close back to CEF after cleanup has actually finished.
    LauncherSupervisor* supervisor = supervisor_;
    void (*close_callback)() = request_close_cb_;
    RespondOk(callback, "{\"ok\":true}");
    if (supervisor) {
      std::thread([supervisor, close_callback]() {
        // Stop the poll/watch thread first so it cannot respawn NEXT Container
        // while InstallerExit is shutting down the owned process family.
        supervisor->Stop();
        supervisor->InstallerExit();
        if (close_callback) {
          CefPostTask(TID_UI, new QueryHandlerUiTask(close_callback));
        }
      }).detach();
    } else if (close_callback) {
      close_callback();
    }
    return true;
  }

  RespondFail(callback, -1, "unknown command: " + cmd);
  return true;
}
