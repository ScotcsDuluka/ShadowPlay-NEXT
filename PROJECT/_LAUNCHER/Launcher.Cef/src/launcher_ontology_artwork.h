#pragma once
// Fixed-origin artwork, no game path/hash leaves the machine. Container User
// supplies artworkVerified only after locally hashing an approved executable.
#include <windows.h>
#include <winhttp.h>
#include <algorithm>
#include <map>
#include <mutex>
#include <string>
#include "launcher_json.h"
#include "launcher_util.h"
#pragma comment(lib,"winhttp.lib")
namespace launcher_ontology_artwork {
constexpr size_t kMaxImage=256*1024;
inline bool SafeId(const std::string& id){
 if(id.empty()||id.size()>128||id.front()=='.'||id.find("..")!=std::string::npos)return false;
 for(unsigned char c:id)if(!((c>='a'&&c<='z')||(c>='0'&&c<='9')||c=='.'||c=='-'||c=='_'))return false;
 return true;
}
inline bool ValidWebp(const std::string& image){
 if(image.size()<20||image.size()>kMaxImage||image.compare(0,4,"RIFF")||image.compare(8,4,"WEBP"))return false;
 unsigned length=0;for(unsigned i=0;i<4;++i)length|=static_cast<unsigned>(static_cast<unsigned char>(image[4+i]))<<(i*8);
 return length==image.size()-8&&(image.compare(12,4,"VP8 ")==0||image.compare(12,4,"VP8L")==0||image.compare(12,4,"VP8X")==0);
}
inline std::string DataUri(const std::string& bytes){
 static constexpr char alpha[]="ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
 std::string out="data:image/webp;base64,";out.reserve(out.size()+4*((bytes.size()+2)/3));
 for(size_t i=0;i<bytes.size();i+=3){unsigned a=static_cast<unsigned char>(bytes[i]),b=i+1<bytes.size()?static_cast<unsigned char>(bytes[i+1]):0,c=i+2<bytes.size()?static_cast<unsigned char>(bytes[i+2]):0;unsigned v=(a<<16)|(b<<8)|c;
 out+=alpha[(v>>18)&63];out+=alpha[(v>>12)&63];out+=i+1<bytes.size()?alpha[(v>>6)&63]:'=';out+=i+2<bytes.size()?alpha[v&63]:'=';}
 return out;
}
inline bool SafeDirectory(const std::wstring& p,bool create){
 if(p.empty())return false;DWORD attr=GetFileAttributesW(p.c_str());
 if(attr==INVALID_FILE_ATTRIBUTES&&create){CreateDirectoryW(p.c_str(),nullptr);attr=GetFileAttributesW(p.c_str());}
 return attr!=INVALID_FILE_ATTRIBUTES&&(attr&FILE_ATTRIBUTE_DIRECTORY)&&!(attr&FILE_ATTRIBUTE_REPARSE_POINT);
}
inline std::wstring CachePath(const std::string& id){
 if(!SafeId(id))return L"";
 auto root=launcherutil::GetLocalDataDir();if(!SafeDirectory(root,false))return L"";
 auto cache=launcherutil::JoinPath(root,L"Cache");if(!SafeDirectory(cache,true))return L"";
 auto artwork=launcherutil::JoinPath(cache,L"OntologyArtwork");if(!SafeDirectory(artwork,true))return L"";
 return launcherutil::JoinPath(artwork,launcherutil::Utf8ToWide(id)+L".webp");
}
struct Cached{std::string bytes;bool fresh=false;};
inline Cached ReadCache(const std::wstring& path){
 Cached out;if(path.empty())return out;
 HANDLE f=CreateFileW(path.c_str(),GENERIC_READ,FILE_SHARE_READ|FILE_SHARE_DELETE,nullptr,OPEN_EXISTING,FILE_FLAG_OPEN_REPARSE_POINT,nullptr);if(f==INVALID_HANDLE_VALUE)return out;
 BY_HANDLE_FILE_INFORMATION info{};if(GetFileInformationByHandle(f,&info)&&!(info.dwFileAttributes&(FILE_ATTRIBUTE_DIRECTORY|FILE_ATTRIBUTE_REPARSE_POINT))&&info.nFileSizeHigh==0&&info.nFileSizeLow<=kMaxImage&&info.nFileSizeLow>=20){
 out.bytes.resize(info.nFileSizeLow);DWORD got=0;if(!ReadFile(f,out.bytes.data(),info.nFileSizeLow,&got,nullptr)||got!=info.nFileSizeLow||!ValidWebp(out.bytes))out.bytes.clear();
 FILETIME now{};GetSystemTimeAsFileTime(&now);ULARGE_INTEGER t{},n{};t.LowPart=info.ftLastWriteTime.dwLowDateTime;t.HighPart=info.ftLastWriteTime.dwHighDateTime;n.LowPart=now.dwLowDateTime;n.HighPart=now.dwHighDateTime;
 out.fresh=!out.bytes.empty()&&n.QuadPart>=t.QuadPart&&n.QuadPart-t.QuadPart<864000000000ULL;
 }
 CloseHandle(f);return out;
}
inline void WriteCache(const std::wstring& path,const std::string& bytes){
 if(path.empty()||!ValidWebp(bytes))return;
 DWORD attr=GetFileAttributesW(path.c_str());if(attr!=INVALID_FILE_ATTRIBUTES&&(attr&(FILE_ATTRIBUTE_DIRECTORY|FILE_ATTRIBUTE_REPARSE_POINT)))return;
 auto temp=path+L".tmp-"+std::to_wstring(GetCurrentProcessId())+L"-"+std::to_wstring(GetCurrentThreadId())+L"-"+std::to_wstring(GetTickCount64());
 HANDLE f=CreateFileW(temp.c_str(),GENERIC_WRITE,0,nullptr,CREATE_NEW,FILE_ATTRIBUTE_NORMAL,nullptr);if(f==INVALID_HANDLE_VALUE)return;
 DWORD written=0;bool ok=WriteFile(f,bytes.data(),static_cast<DWORD>(bytes.size()),&written,nullptr)&&written==bytes.size()&&FlushFileBuffers(f);CloseHandle(f);
 if(!ok||!MoveFileExW(temp.c_str(),path.c_str(),MOVEFILE_REPLACE_EXISTING|MOVEFILE_WRITE_THROUGH))DeleteFileW(temp.c_str());
}
inline std::string Download(const std::string& id,ULONGLONG deadline){
 if(!SafeId(id)||GetTickCount64()>=deadline)return {};
 struct Close{HINTERNET h;~Close(){if(h)WinHttpCloseHandle(h);}};
 Close session{WinHttpOpen(L"ShadowPlay NEXT Ontology Artwork",WINHTTP_ACCESS_TYPE_NO_PROXY,WINHTTP_NO_PROXY_NAME,WINHTTP_NO_PROXY_BYPASS,0)};if(!session.h)return {};
 WinHttpSetTimeouts(session.h,1000,1000,1200,1200);
 Close conn{WinHttpConnect(session.h,L"nv-ontology.pages.dev",443,0)};if(!conn.h)return {};
 auto uri=L"/artwork/"+launcherutil::Utf8ToWide(id)+L".webp";
 Close req{WinHttpOpenRequest(conn.h,L"GET",uri.c_str(),nullptr,WINHTTP_NO_REFERER,WINHTTP_DEFAULT_ACCEPT_TYPES,WINHTTP_FLAG_SECURE)};if(!req.h)return {};
 DWORD disable=WINHTTP_DISABLE_COOKIES|WINHTTP_DISABLE_AUTHENTICATION|WINHTTP_DISABLE_REDIRECTS,never=WINHTTP_OPTION_REDIRECT_POLICY_NEVER;
 if(!WinHttpSetOption(req.h,WINHTTP_OPTION_DISABLE_FEATURE,&disable,sizeof(disable))||!WinHttpSetOption(req.h,WINHTTP_OPTION_REDIRECT_POLICY,&never,sizeof(never)))return {};
 if(!WinHttpSendRequest(req.h,L"Accept: image/webp\r\n",DWORD(-1),WINHTTP_NO_REQUEST_DATA,0,0,0)||!WinHttpReceiveResponse(req.h,nullptr))return {};
 DWORD status=0,sz=sizeof(status);if(!WinHttpQueryHeaders(req.h,WINHTTP_QUERY_STATUS_CODE|WINHTTP_QUERY_FLAG_NUMBER,WINHTTP_HEADER_NAME_BY_INDEX,&status,&sz,WINHTTP_NO_HEADER_INDEX)||status!=200)return {};
 wchar_t type[128]{};sz=sizeof(type);if(!WinHttpQueryHeaders(req.h,WINHTTP_QUERY_CONTENT_TYPE,WINHTTP_HEADER_NAME_BY_INDEX,type,&sz,WINHTTP_NO_HEADER_INDEX)||_wcsnicmp(type,L"image/webp",10)!=0||(type[10]&&type[10]!=L';'))return {};
 std::string bytes;char buf[4096];while(GetTickCount64()<deadline){DWORD n=0;if(!WinHttpReadData(req.h,buf,sizeof(buf),&n))return {};if(!n)return ValidWebp(bytes)?bytes:std::string();if(bytes.size()+n>kMaxImage)return {};bytes.append(buf,n);}return {};
}
inline std::string GetArtwork(const std::string& id,ULONGLONG deadline){
 const auto path=CachePath(id);auto existing=ReadCache(path);if(existing.fresh)return existing.bytes;
 // Retry failed refreshes only every five minutes; a stale cache remains usable.
 static std::mutex lock;static std::map<std::string,ULONGLONG> attempts;
 if(GetTickCount64()>=deadline)return existing.bytes;
 {std::lock_guard<std::mutex> guard(lock);auto i=attempts.find(id);auto now=GetTickCount64();if(i!=attempts.end()&&now-i->second<300000)return existing.bytes;if(attempts.size()>=64)attempts.clear();attempts[id]=now;}
 auto data=Download(id,deadline);if(data.empty())return existing.bytes;WriteCache(path,data);return data;
}
// Pure transport boundary: no artwork is acquired for missing/mismatched pins.
template<class Fetch> std::string Enrich(const std::string& body,Fetch fetch){
 launcherjson::JVal root;if(!launcherjson::Parse(body,&root)||root.type!=launcherjson::JVal::kObj)return body;
 bool changed=false;for(auto& field:root.obj){if(field.first!="games"||field.second.type!=launcherjson::JVal::kArr)continue;
 size_t index=0;for(auto& row:field.second.arr){if(row.type!=launcherjson::JVal::kObj)continue;
 auto removed=std::remove_if(row.obj.begin(),row.obj.end(),[](const auto& kv){return kv.first=="artworkDataUri";});if(removed!=row.obj.end()){row.obj.erase(removed,row.obj.end());changed=true;}
 if(index++>=12)continue;auto* verified=row.Find("artworkVerified");auto* id=row.Find("gameId");
 if(!verified||verified->type!=launcherjson::JVal::kBool||!verified->b||!id||id->type!=launcherjson::JVal::kStr||!SafeId(id->str))continue;
 auto image=fetch(id->str);if(!ValidWebp(image))continue;launcherjson::JVal value;value.type=launcherjson::JVal::kStr;value.str=DataUri(image);row.obj.emplace_back("artworkDataUri",std::move(value));changed=true;
 }}
 return changed?launcherjson::Serialize(root):body;
}
inline std::string EnrichHistory(const std::string& body){
 const auto deadline=GetTickCount64()+3500;return Enrich(body,[deadline](const std::string& id){return GetArtwork(id,deadline);});
}
}