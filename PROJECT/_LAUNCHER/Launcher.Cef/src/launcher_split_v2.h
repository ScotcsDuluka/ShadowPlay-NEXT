#pragma once
// V2 split authoring documents. Display metadata only; never authorizes install.
// Signed catalog, package identity, entitlement, and signed latest policy must
// be independently verified by the existing privileged installation path.
#include "launcher_version_status.h"
namespace launchsplitv2 {
using launcherjson::JVal;
struct Release { std::string role, channel, version, url, sha256, manifest_sha256, required_launcher, required_runtime; unsigned files=0; unsigned long long size=0; bool available=false, anti_rollback=true; };
inline const JVal* Unique(const JVal& v,const char* key){if(v.type!=JVal::kObj)return nullptr;const JVal* match=nullptr;for(const auto& kv:v.obj)if(kv.first==key){if(match)return nullptr;match=&kv.second;}return match;}
inline const JVal* One(const JVal* v){return v&&v->type==JVal::kArr&&v->arr.size()==1&&v->arr.front().type==JVal::kObj?&v->arr.front():nullptr;}
inline bool String(const JVal& v,const char* key,std::string* out){auto p=Unique(v,key);if(!p||p->type!=JVal::kStr)return false;*out=p->str;return true;}
inline bool Parse(const std::string& body,const std::string& role,Release* out){
 if(!out||body.size()>65536||(role!="launcher"&&role!="runtime"&&role!="build"))return false;
 JVal root;if(!launcherjson::Parse(body,&root))return false;
 auto schema=Unique(root,"schema_version");std::string found;if(!schema||schema->type!=JVal::kNum||schema->num!=2||!String(root,"role",&found)||found!=role)return false;
 auto groups=One(Unique(root,"package"));if(!groups)return false;
 auto global=Unique(*groups,"GLOBAL");if(!global||global->type!=JVal::kArr)return false;
 const std::string channel=role=="build"?"CBT1":"Stable";const JVal* entry=nullptr;
 for(const auto& item:global->arr){if(item.type!=JVal::kObj)return false;unsigned count=0;for(const auto& kv:item.obj)if(kv.first==channel)++count;if(count){if(count!=1||entry)return false;entry=One(Unique(item,channel.c_str()));if(!entry)return false;}}
 if(!entry)return false;Release r;r.role=role;r.channel=channel;
 if(!String(*entry,"version",&r.version)||!String(*entry,"download_url",&r.url))return false;
 auto info=One(Unique(*entry,"package_info"));if(!info||!String(*info,"sha256",&r.sha256)||!String(*info,"manifest_sha256",&r.manifest_sha256))return false;
 auto files=Unique(*info,"files"),size=Unique(*info,"size_bytes");if(!files||files->type!=JVal::kNum||files->num<0||files->num>1000000||files->num!=static_cast<unsigned>(files->num)||!size||size->type!=JVal::kNum||size->num<0||size->num>9007199254740991.0||size->num!=static_cast<unsigned long long>(size->num))return false;
 r.files=static_cast<unsigned>(files->num);r.size=static_cast<unsigned long long>(size->num);
 if(role=="build"){
  std::string status;auto maint=Unique(*entry,"maintenance"),anti=Unique(*entry,"anti_rollback");
  if(!String(*entry,"server_status",&status)||(status!="online"&&status!="offline")||!maint||maint->type!=JVal::kBool||!anti||anti->type!=JVal::kBool||!anti->b||!String(*info,"required_launcher_version",&r.required_launcher)||!String(*info,"required_runtime_version",&r.required_runtime))return false;
  if(status=="offline"||maint->b){*out=std::move(r);return true;}
  std::array<unsigned,4> parts{};if(!launchversion::Version(r.required_launcher,&parts)||!launchversion::Version(r.required_runtime,&parts))return false;
 }
 std::array<unsigned,4> parts{};if(!launchversion::Version(r.version,&parts)||!launchversion::SafeDownloadUrl(r.url)||!launchversion::Hash64(r.sha256)||!launchversion::Hash64(r.manifest_sha256)||!r.files||!r.size)return false;
 r.available=true;*out=std::move(r);return true;
}
inline bool Compatible(const Release& launcher,const Release& runtime,const Release& build){return launcher.role=="launcher"&&launcher.channel=="Stable"&&runtime.role=="runtime"&&runtime.channel=="Stable"&&build.role=="build"&&build.channel=="CBT1"&&launcher.available&&runtime.available&&build.available&&build.anti_rollback&&launcher.version==build.required_launcher&&runtime.version==build.required_runtime;}
}
namespace launchsplitv2 {
inline std::string Fetch(const std::string& role){
 const wchar_t* url=role=="build"?L"/download?id=1lQgd0gEvwgXadSAcQ6GaZwJfrEGiL9i7&export=download":role=="launcher"?L"/download?id=1PFLhspXTi5Ora--bRs0LoJCLMwc4IPQ3&export=download":role=="runtime"?L"/download?id=1p_hJb903c_Q2SOaJHFVjSpvquw0CjWGg&export=download":nullptr;
 if(!url)return {};struct Close{HINTERNET h;~Close(){if(h)WinHttpCloseHandle(h);}};
 Close s{WinHttpOpen(L"ShadowPlay NEXT Version V2",WINHTTP_ACCESS_TYPE_NO_PROXY,WINHTTP_NO_PROXY_NAME,WINHTTP_NO_PROXY_BYPASS,0)};if(!s.h)return {};WinHttpSetTimeouts(s.h,5000,10000,15000,20000);
 Close c{WinHttpConnect(s.h,L"drive.usercontent.google.com",443,0)};if(!c.h)return {};Close q{WinHttpOpenRequest(c.h,L"GET",url,nullptr,WINHTTP_NO_REFERER,WINHTTP_DEFAULT_ACCEPT_TYPES,WINHTTP_FLAG_SECURE)};if(!q.h)return {};
 DWORD disable=WINHTTP_DISABLE_COOKIES|WINHTTP_DISABLE_AUTHENTICATION|WINHTTP_DISABLE_REDIRECTS,never=WINHTTP_OPTION_REDIRECT_POLICY_NEVER;
 if(!WinHttpSetOption(q.h,WINHTTP_OPTION_DISABLE_FEATURE,&disable,sizeof(disable))||!WinHttpSetOption(q.h,WINHTTP_OPTION_REDIRECT_POLICY,&never,sizeof(never)))return {};
 if(!WinHttpSendRequest(q.h,L"Accept: application/json, application/octet-stream\r\nCache-Control: no-cache\r\n",DWORD(-1),WINHTTP_NO_REQUEST_DATA,0,0,0)||!WinHttpReceiveResponse(q.h,nullptr))return {};
 DWORD code=0,n=sizeof(code);if(!WinHttpQueryHeaders(q.h,WINHTTP_QUERY_STATUS_CODE|WINHTTP_QUERY_FLAG_NUMBER,WINHTTP_HEADER_NAME_BY_INDEX,&code,&n,WINHTTP_NO_HEADER_INDEX)||code!=200)return {};
 std::string body;char bytes[1024];auto deadline=GetTickCount64()+45000;while(GetTickCount64()<deadline){DWORD got=0;if(!WinHttpReadData(q.h,bytes,sizeof(bytes),&got))return {};if(!got)return body;if(body.size()+got>65536)return {};body.append(bytes,got);}return {};
}
// A display-only installed Runtime version record, created after package verification.
// This record is never a package pin or an authorization/installation decision.
inline std::string LocalRuntimeDisplayVersion(){
 wchar_t module[32768]{};DWORD n=GetModuleFileNameW(nullptr,module,32768);if(!n||n>=32768)return {};
 std::wstring path(module,n);auto sep=path.find_last_of(L"\\/");if(sep==std::wstring::npos)return {};path.resize(sep+1);path+=L"Runtime.version.json";
 HANDLE file=CreateFileW(path.c_str(),GENERIC_READ,FILE_SHARE_READ,nullptr,OPEN_EXISTING,FILE_FLAG_OPEN_REPARSE_POINT,nullptr);
 if(file==INVALID_HANDLE_VALUE)return {};BY_HANDLE_FILE_INFORMATION info{};char buffer[8192]{};DWORD got=0;
 bool ok=GetFileInformationByHandle(file,&info)&&!(info.dwFileAttributes&FILE_ATTRIBUTE_REPARSE_POINT)&&!info.nFileSizeHigh&&info.nFileSizeLow>0&&info.nFileSizeLow<sizeof(buffer)&&ReadFile(file,buffer,info.nFileSizeLow,&got,nullptr)&&got==info.nFileSizeLow;CloseHandle(file);if(!ok)return {};
 JVal j;if(!launcherjson::Parse(std::string(buffer,got),&j))return {};std::string role,distribution,channel,version,hash;std::array<unsigned,4> parts{};
 auto schema=Unique(j,"schema");auto auth=Unique(j,"authorizesInstallation");if(!schema||schema->type!=JVal::kNum||schema->num!=1||!auth||auth->type!=JVal::kBool||auth->b||!String(j,"role",&role)||role!="runtime"||!String(j,"distribution",&distribution)||distribution!="Global"||!String(j,"channel",&channel)||channel!="Stable"||!String(j,"installedVersion",&version)||!launchversion::Version(version,&parts)||!String(j,"manifestSha256",&hash)||!launchversion::Hash64(hash))return {};return version;
}
struct ChannelRow {std::string id,visible,version,sha256;bool accessGranted=false,available=false;};
inline bool ValidChannel(const std::string& n){return !n.empty()&&n.size()<=32&&std::all_of(n.begin(),n.end(),[](char c){return(c>='A'&&c<='Z')||(c>='a'&&c<='z')||(c>='0'&&c<='9')||c=='_'||c=='-';});}
template<class Entitled> inline bool Catalog(const std::string& body,Entitled entitled,std::vector<ChannelRow>* result){
 if(!result||body.size()>65536)return false;JVal root;if(!launcherjson::Parse(body,&root))return false;
 auto schema=Unique(root,"schema_version");std::string role;if(!schema||schema->type!=JVal::kNum||schema->num!=2||!String(root,"role",&role)||role!="build")return false;
 auto groups=One(Unique(root,"package"));if(!groups)return false;auto global=Unique(*groups,"GLOBAL");if(!global||global->type!=JVal::kArr||global->arr.size()>64)return false;
 std::vector<std::string> seen;std::vector<ChannelRow> rows;
 for(const auto& item:global->arr){if(item.type!=JVal::kObj||item.obj.size()!=1)return false;const auto& channel=item.obj.front();if(!ValidChannel(channel.first)||std::find(seen.begin(),seen.end(),channel.first)!=seen.end())return false;seen.push_back(channel.first);auto entry=One(&channel.second);if(!entry)return false;
  ChannelRow r;r.id=channel.first;if(!String(*entry,"visible",&r.visible)||(r.visible!="public"&&r.visible!="private"))continue;
  r.accessGranted=entitled(r.id);if(r.visible=="private"&&!r.accessGranted)continue;
  std::string status;if(!String(*entry,"version",&r.version)||!String(*entry,"server_status",&status)||(status!="online"&&status!="offline"))return false;
  auto maint=Unique(*entry,"maintenance"),anti=Unique(*entry,"anti_rollback");if(!maint||maint->type!=JVal::kBool||!anti||anti->type!=JVal::kBool)return false;
  std::array<unsigned,4> ver{};if(!r.version.empty()&&!launchversion::Version(r.version,&ver))return false;
  std::string url,manifest,rl,rr;auto info=One(Unique(*entry,"package_info"));auto files=info?Unique(*info,"files"):nullptr,size=info?Unique(*info,"size_bytes"):nullptr;
  r.available=status=="online"&&!maint->b&&anti->b&&launchversion::Version(r.version,&ver)&&String(*entry,"download_url",&url)&&launchversion::SafeDownloadUrl(url)&&info&&String(*info,"sha256",&r.sha256)&&launchversion::Hash64(r.sha256)&&String(*info,"manifest_sha256",&manifest)&&launchversion::Hash64(manifest)&&files&&files->type==JVal::kNum&&files->num>0&&files->num<=1000000&&files->num==static_cast<unsigned>(files->num)&&size&&size->type==JVal::kNum&&size->num>0&&size->num<=9007199254740991.0&&size->num==static_cast<unsigned long long>(size->num)&&String(*info,"required_launcher_version",&rl)&&launchversion::Version(rl,&ver)&&String(*info,"required_runtime_version",&rr)&&launchversion::Version(rr,&ver);
  rows.push_back(std::move(r));
 }*result=std::move(rows);return true;
}
}