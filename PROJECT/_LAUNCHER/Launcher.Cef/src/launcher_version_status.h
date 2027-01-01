#pragma once
#include <windows.h>
#include <winhttp.h>
#include <string>
#include <array>
#include <algorithm>
#include <vector>
#include <winver.h>
#pragma comment(lib,"version.lib")
#include "launcher_json.h"
#pragma comment(lib,"winhttp.lib")
namespace launchversion {
inline bool Version(const std::string& s,std::array<unsigned,4>* out){
 if(s.empty()||s.size()>23)return false;std::array<unsigned,4> a{};size_t p=0;
 for(size_t i=0;i<4;i++){size_t start=p;unsigned n=0;while(p<s.size()&&s[p]>='0'&&s[p]<='9'){n=n*10u+static_cast<unsigned>(s[p++]-'0');if(n>65535||p-start>5)return false;}if(p==start||((p-start)>1&&s[start]=='0'))return false;a[i]=n;if(i<3){if(p>=s.size()||s[p++]!='.')return false;}else if(p!=s.size())return false;}*out=a;return true;
}
// Channel selection comes from the packaged build tag, never from a remote feed. The v2 keys
// are fixed strings; an OBT/Beta/Stable release must not notify a CBT build.
inline std::string ChannelKey(const std::string& tag){
 if(tag=="Global")return "launcher";if(tag=="Stable")return "stable";if(tag=="Beta")return "beta";if(tag=="CBTTEST")return "cbt_test";if(tag=="CBT1")return "cbt1";
 for(const auto* prefix:{"OBT"}){std::string p(prefix);if(tag==p)return p=="OBT"?"obt":"cbt";if(tag.size()<=p.size()||tag.size()>p.size()+4||tag.compare(0,p.size(),p))continue;bool digits=true;for(size_t i=p.size();i<tag.size();i++)if(tag[i]<'0'||tag[i]>'9')digits=false;if(digits)return p=="OBT"?"obt":"cbt";}return {};
}
inline bool SafeDownloadUrl(const std::string& url){
 const std::string prefix="https://drive.usercontent.google.com/download?id=",suffix="&export=download";
 if(url.size()<=prefix.size()+suffix.size()||url.size()>512||url.rfind(prefix,0)!=0||url.substr(url.size()-suffix.size())!=suffix)return false;
 auto id=url.substr(prefix.size(),url.size()-prefix.size()-suffix.size());if(id.size()<10||id.size()>128)return false;
 for(char c:id)if(!((c>='A'&&c<='Z')||(c>='a'&&c<='z')||(c>='0'&&c<='9')||c=='_'||c=='-'))return false;
 return true;
}
inline bool Hash64(const std::string& h){if(h.size()!=64)return false;for(char c:h)if(!((c>='0'&&c<='9')||(c>='A'&&c<='F')||(c>='a'&&c<='f')))return false;return true;}
inline bool DownloadReady(const launcherjson::JVal* update){if(!update||update->type!=launcherjson::JVal::kObj)return false;const auto* url=update->Find("download_url");const auto* hash=update->Find("sha256");return url&&hash&&SafeDownloadUrl(url->AsString())&&Hash64(hash->AsString());}
inline constexpr unsigned kMaxSetupBytes=32*1024*1024;
struct Installer {std::string version,url,hash;unsigned size=0;std::string signature;};
inline const launcherjson::JVal* ReleaseObject(const launcherjson::JVal& root,const std::string& channel){
 if(channel=="Global")return root.Find("launcher");
 const auto* channels=root.Find("channels");const auto key=ChannelKey(channel);return channels&&!key.empty()?channels->Find(key.c_str()):nullptr;
}
// The descriptor is scoped to exactly this published channel/build. A malformed or
// missing CBT descriptor must never fall back to the generic top-level Setup.
inline bool PinnedInstaller(const launcherjson::JVal& descriptor,const std::string& expected,const std::string& release,Installer* result){
 if(descriptor.type!=launcherjson::JVal::kObj||!result)return false;
 const auto* tag=descriptor.Find("channel");const auto* build=descriptor.Find("build_version");const auto* version=descriptor.Find("version");const auto* size=descriptor.Find("size_bytes");
 if(!tag||!build||!version||!size||size->type!=launcherjson::JVal::kNum||size->num<3||size->num>kMaxSetupBytes||size->num!=static_cast<unsigned>(size->num))return false;
 if(tag->AsString()!=expected||build->AsString()!=release||!DownloadReady(&descriptor))return false;
 std::array<unsigned,4> parts{},rp{};if(!Version(version->AsString(),&parts)||!Version(release,&rp))return false;
 *result={version->AsString(),launcherjson::GetStr(descriptor,"download_url"),launcherjson::GetStr(descriptor,"sha256"),static_cast<unsigned>(size->num)};return true;
}
inline bool SelectInstaller(const launcherjson::JVal& root,const std::string& expected,const std::string& version,Installer* out){
 if(!out)return false;
 const auto* release=ReleaseObject(root,expected);if(!release||launcherjson::GetStr(*release,"version")!=version)return false;
 const auto* pinned=release->Find("installer");
 if(pinned)return PinnedInstaller(*pinned,expected,version,out);
 if(expected!="Global")return false;
 // Legacy Global generic Setup is intentionally accepted only when no channel
 // advertises it as its own pinned installer. Explicit malformed Global pins fail closed.
 const auto* setup=root.Find("setup");if(!setup||setup->type!=launcherjson::JVal::kObj)return false;
 const auto* sv=setup->Find("version");const auto* update=setup->Find("update");std::array<unsigned,4> parts{};
 if(!sv||!Version(sv->AsString(),&parts)||!DownloadReady(update))return false;
 auto url=launcherjson::GetStr(*update,"download_url"),hash=launcherjson::GetStr(*update,"sha256");
 auto lower=[](std::string s){for(auto& c:s)if(c>='A'&&c<='F')c+=32;return s;};
 const auto* channels=root.Find("channels");
 if(channels&&channels->type==launcherjson::JVal::kObj)for(const auto& item:channels->obj){
   const auto* d=item.second.Find("installer");if(d&&(launcherjson::GetStr(*d,"download_url")==url||lower(launcherjson::GetStr(*d,"sha256"))==lower(hash)))return false;
 }
 *out={sv->AsString(),url,hash,0};return true;
}
inline bool SelectDynamicInstaller(const launcherjson::JVal& root,Installer* out,std::string* catalogHash){
 if(!out||!catalogHash)return false;
 const auto* setup=root.Find("dynamic_setup");const auto* catalog=root.Find("dynamic_catalog");
 if(!setup||!catalog||setup->type!=launcherjson::JVal::kObj||catalog->type!=launcherjson::JVal::kObj||!DownloadReady(setup)||!DownloadReady(catalog))return false;
 const auto* size=setup->Find("size_bytes");auto v=launcherjson::GetStr(*setup,"version");std::array<unsigned,4> parts{};
 if(!size||size->type!=launcherjson::JVal::kNum||size->num<3||size->num>kMaxSetupBytes||size->num!=static_cast<unsigned>(size->num)||!Version(v,&parts))return false;
 const auto sig=launcherjson::GetStr(*setup,"signature");if(sig.size()!=128||!std::all_of(sig.begin(),sig.end(),[](char c){return(c>='0'&&c<='9')||(c>='a'&&c<='f');}))return false;
 *out={v,launcherjson::GetStr(*setup,"download_url"),launcherjson::GetStr(*setup,"sha256"),static_cast<unsigned>(size->num),sig};
 *catalogHash=launcherjson::GetStr(*catalog,"sha256");return true;
}
inline bool SetupReady(const launcherjson::JVal& root,const std::string& channel,const std::string& release){Installer installer;std::string hash;return SelectDynamicInstaller(root,&installer,&hash);}
inline bool SetupStageReady(const launcherjson::JVal& root){Installer installer;std::string hash;return SelectDynamicInstaller(root,&installer,&hash)&&installer.version=="4.10.1001.8";}
inline std::string Normalize(const std::string& body,const std::string& expected="CBT1",bool requireV2=false){
 const std::string fail="{\"ok\":false}";const auto key=ChannelKey(expected);if(key.empty())return fail;
 launcherjson::JVal v;if(!launcherjson::Parse(body,&v)||v.type!=launcherjson::JVal::kObj)return fail;
 const auto* schema=v.Find("schema_version");if(!schema||schema->type!=launcherjson::JVal::kNum||(requireV2&&schema->num!=2))return fail;
 const launcherjson::JVal* releaseObject=&v;
 if(schema->num==2){if(expected=="Global"){releaseObject=v.Find("launcher");}else{const auto* channels=v.Find("channels");if(!channels||channels->type!=launcherjson::JVal::kObj)return fail;releaseObject=channels->Find(key.c_str());}if(!releaseObject||releaseObject->type!=launcherjson::JVal::kObj)return fail;}
 else if(schema->num!=1||expected=="Global")return fail;
 const auto* channel=releaseObject->Find("version_stats");const auto* version=releaseObject->Find("version");const auto* update=releaseObject->Find("update");
 if(!channel||channel->type!=launcherjson::JVal::kStr||channel->str.empty()||channel->str.size()>32||!version||!update||update->type!=launcherjson::JVal::kObj)return fail;
 // In v2 the channel key is authoritative; version_stats is a publisher-defined display label.
 // V1 has no channel map, so its stage must match the build.
 if((schema->num==1||expected=="CBTTEST"||expected=="CBT1"||expected=="Global")&&channel->str!=expected)return fail;
 // Offline and maintenance are not new-release notifications. V1 may omit service status in an older stored fixture.
 const auto* status=releaseObject->Find("server_status");const auto* maintenance=releaseObject->Find("maintenance");
 if((schema->num==2&&(!status||!maintenance))||(status&&status->AsString()!="online")||(maintenance&&(maintenance->type!=launcherjson::JVal::kBool||maintenance->b)))return fail;
 const auto* required=update->Find("required");const auto* minimum=update->Find("minimum_version");std::array<unsigned,4> release{},min{};
 if(!required||required->type!=launcherjson::JVal::kBool||!minimum||!Version(version->AsString(),&release)||!Version(minimum->AsString(),&min)||min>release)return fail;
 return "{\"ok\":true,\"channel\":\""+expected+"\",\"version\":\""+version->str+"\",\"minimumVersion\":\""+minimum->str+"\",\"required\":"+(required->b?"true":"false")+",\"packageReady\":"+(DownloadReady(update)?"true":"false")+",\"setupReady\":"+(schema->num==2&&SetupReady(v,expected,version->str)?"true":"false")+",\"setupStageReady\":"+(schema->num==2&&SetupStageReady(v)?"true":"false")+"}";
}
// The installed Launcher version is obtained from the executable's resource,
// not from the ShadowPlay package marker or the remote version feed.
inline std::string FileVersion(const wchar_t* file){
 DWORD handle=0;const DWORD size=GetFileVersionInfoSizeW(file,&handle);if(!size||size>1048576)return {};
 std::vector<unsigned char> data(size);if(!GetFileVersionInfoW(file,0,size,data.data()))return {};
 VS_FIXEDFILEINFO* info=nullptr;UINT length=0;if(!VerQueryValueW(data.data(),L"\\",reinterpret_cast<void**>(&info),&length)||!info||length<sizeof(*info)||info->dwSignature!=0xFEEF04BD)return {};
 return std::to_string(HIWORD(info->dwFileVersionMS))+"."+std::to_string(LOWORD(info->dwFileVersionMS))+"."+std::to_string(HIWORD(info->dwFileVersionLS))+"."+std::to_string(LOWORD(info->dwFileVersionLS));
}
inline std::string LocalLauncherVersion(){wchar_t file[32768]{};const DWORD n=GetModuleFileNameW(nullptr,file,32768);return n&&n<32768?FileVersion(file):std::string{};}
inline std::string WithLocalLauncherVersion(std::string result,const std::string& local){
 std::array<unsigned,4> parsed{};if(!Version(local,&parsed)||result.rfind("{\"ok\":true",0)!=0||result.empty()||result.back()!='}')return "{\"ok\":false}";
 result.pop_back();return result+",\"localVersion\":\""+local+"\"}";
}
#pragma comment(lib,"advapi32.lib")
// Deliberate administrator-only QA opt-in, fixed owner-controlled test file.
// No arbitrary URLs, no bypass of release signatures or CBT entitlement.
inline bool Rc104TestFeed(){DWORD value=0,size=sizeof(value);return RegGetValueW(HKEY_LOCAL_MACHINE,L"SOFTWARE\\Duluka Studios\\ShadowPlay NEXT\\ReleaseTest",L"RC104",RRF_RT_REG_DWORD|RRF_SUBKEY_WOW6464KEY,nullptr,&value,&size)==ERROR_SUCCESS&&size==sizeof(value)&&value==1;}
inline std::string ReadPublicBody(){
 const std::string fail="{\"ok\":false}";
 // Owner-provided public manifest; direct observed download host and fixed file ID. No cookies, auth, redirect, download execution or arbitrary response URLs.
 HINTERNET session=WinHttpOpen(L"ShadowPlay NEXT Version",WINHTTP_ACCESS_TYPE_NO_PROXY,WINHTTP_NO_PROXY_NAME,WINHTTP_NO_PROXY_BYPASS,0);if(!session)return fail;
 struct Close{HINTERNET h;~Close(){if(h)WinHttpCloseHandle(h);}} a{session};WinHttpSetTimeouts(session,5000,10000,15000,20000);
 HINTERNET conn=WinHttpConnect(session,L"drive.usercontent.google.com",443,0);if(!conn)return fail;Close b{conn};
 HINTERNET req=WinHttpOpenRequest(conn,L"GET",L"/download?id=1zbmz412Upo1bKZFZRszyhov5S6fP0MmM&export=download",nullptr,WINHTTP_NO_REFERER,WINHTTP_DEFAULT_ACCEPT_TYPES,WINHTTP_FLAG_SECURE);if(!req)return fail;Close c{req};
 DWORD disable=WINHTTP_DISABLE_COOKIES|WINHTTP_DISABLE_AUTHENTICATION|WINHTTP_DISABLE_REDIRECTS,never=WINHTTP_OPTION_REDIRECT_POLICY_NEVER;
 if(!WinHttpSetOption(req,WINHTTP_OPTION_DISABLE_FEATURE,&disable,sizeof(disable))||!WinHttpSetOption(req,WINHTTP_OPTION_REDIRECT_POLICY,&never,sizeof(never)))return fail;
 if(!WinHttpSendRequest(req,L"Accept: application/json, application/octet-stream\r\nCache-Control: no-cache\r\n",DWORD(-1),WINHTTP_NO_REQUEST_DATA,0,0,0)||!WinHttpReceiveResponse(req,nullptr))return fail;
 DWORD code=0,n=sizeof(code);if(!WinHttpQueryHeaders(req,WINHTTP_QUERY_STATUS_CODE|WINHTTP_QUERY_FLAG_NUMBER,WINHTTP_HEADER_NAME_BY_INDEX,&code,&n,WINHTTP_NO_HEADER_INDEX)||code!=200)return fail;
 std::string body;char bytes[1024];auto stop=GetTickCount64()+45000;while(GetTickCount64()<stop){DWORD got=0;if(!WinHttpReadData(req,bytes,sizeof(bytes),&got))return fail;if(!got)return body;if(body.size()+got>65536)return fail;body.append(bytes,got);}return fail;
}
inline std::string ReadPublic(const std::string& expected="CBTTEST"){auto result=Normalize(ReadPublicBody(),expected,true);return expected=="Global"?WithLocalLauncherVersion(std::move(result),LocalLauncherVersion()):result;}
}