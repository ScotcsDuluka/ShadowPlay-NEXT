#pragma once
// Public announcement image transport. Fixed Google image host, bounded memory,
// no redirect/auth/cookies, no caller-controlled URL or disk access.
#include <windows.h>
#include <winhttp.h>
#include <bcrypt.h>
#include <algorithm>
#include <mutex>
#include <string>
#include <vector>
#include <future>
#pragma comment(lib,"winhttp.lib")
#pragma comment(lib,"bcrypt.lib")
namespace launchannounceimage {
inline constexpr const char* kRoute="/__next_announcement_image/";
struct Image {std::string key,token,mime,bytes;};
inline std::mutex& Mutex(){static std::mutex m;return m;}
inline std::vector<Image>& Cache(){static std::vector<Image> c;return c;}
inline bool Id(const std::string& id){return id.size()>=10&&id.size()<=150&&std::all_of(id.begin(),id.end(),[](char c){return(c>='A'&&c<='Z')||(c>='a'&&c<='z')||(c>='0'&&c<='9')||c=='_'||c=='-';});}
inline std::string DriveId(const std::string& url){const std::string p="https://drive.google.com/thumbnail?id=",s="&sz=w1600",d="https://lh3.googleusercontent.com/d/";std::string id;if(url.rfind(p,0)==0&&url.size()>p.size()+s.size()&&url.substr(url.size()-s.size())==s)id=url.substr(p.size(),url.size()-p.size()-s.size());else if(url.rfind(d,0)==0)id=url.substr(d.size());return Id(id)?id:std::string();}
inline std::string Mime(const std::string& b){if(b.size()>=8&&b.compare(0,8,"\x89PNG\r\n\x1a\n",8)==0)return "image/png";if(b.size()>=3&&(unsigned char)b[0]==0xff&&(unsigned char)b[1]==0xd8&&(unsigned char)b[2]==0xff)return "image/jpeg";if(b.size()>=12&&b.compare(0,4,"RIFF")==0&&b.compare(8,4,"WEBP")==0)return "image/webp";return {};}
inline std::string Token(){unsigned char a[16]{};if(BCryptGenRandom(nullptr,a,sizeof(a),BCRYPT_USE_SYSTEM_PREFERRED_RNG)<0)return {};std::string t;for(auto c:a){const char* h="0123456789abcdef";t+=h[c>>4];t+=h[c&15];}return t;}
inline std::string Download(const std::string& id,unsigned long long revision){if(!Id(id))return {};struct Close{HINTERNET h;~Close(){if(h)WinHttpCloseHandle(h);}};Close s{WinHttpOpen(L"ShadowPlay NEXT Banner",WINHTTP_ACCESS_TYPE_NO_PROXY,WINHTTP_NO_PROXY_NAME,WINHTTP_NO_PROXY_BYPASS,0)};if(!s.h)return {};WinHttpSetTimeouts(s.h,3000,3000,5000,5000);Close c{WinHttpConnect(s.h,L"lh3.googleusercontent.com",443,0)};if(!c.h)return {};auto u="/d/"+id+"=w1600?v="+std::to_string(revision);std::wstring path(u.begin(),u.end());Close r{WinHttpOpenRequest(c.h,L"GET",path.c_str(),nullptr,WINHTTP_NO_REFERER,WINHTTP_DEFAULT_ACCEPT_TYPES,WINHTTP_FLAG_SECURE)};if(!r.h)return {};DWORD disable=WINHTTP_DISABLE_COOKIES|WINHTTP_DISABLE_AUTHENTICATION|WINHTTP_DISABLE_REDIRECTS,never=WINHTTP_OPTION_REDIRECT_POLICY_NEVER;if(!WinHttpSetOption(r.h,WINHTTP_OPTION_DISABLE_FEATURE,&disable,4)||!WinHttpSetOption(r.h,WINHTTP_OPTION_REDIRECT_POLICY,&never,4)||!WinHttpSendRequest(r.h,L"Accept: image/png, image/jpeg, image/webp\r\nCache-Control: no-cache\r\n",DWORD(-1),WINHTTP_NO_REQUEST_DATA,0,0,0)||!WinHttpReceiveResponse(r.h,nullptr))return {};DWORD status=0,n=4;if(!WinHttpQueryHeaders(r.h,WINHTTP_QUERY_STATUS_CODE|WINHTTP_QUERY_FLAG_NUMBER,WINHTTP_HEADER_NAME_BY_INDEX,&status,&n,WINHTTP_NO_HEADER_INDEX)||status!=200)return {};std::string b;char chunk[8192];auto stop=GetTickCount64()+10000;while(GetTickCount64()<stop){DWORD got=0;if(!WinHttpReadData(r.h,chunk,sizeof(chunk),&got))return {};if(!got)return Mime(b).empty()?std::string():b;if(b.size()+got>4u*1024u*1024u)return {};b.append(chunk,got);}return {};}
// Private images travel only in the authorized announcement response. No local public cache route.
inline std::string InlinePrivate(const std::string& url,unsigned long long revision){
 const auto id=DriveId(url);if(id.empty())return url;const auto bytes=Download(id,revision);const auto mime=Mime(bytes);
 if(mime.empty()||bytes.size()>128u*1024u)return url;
 static constexpr char alphabet[]="ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
 std::string out="data:"+mime+";base64,";out.reserve(out.size()+((bytes.size()+2)/3)*4);
 for(size_t i=0;i<bytes.size();i+=3){const unsigned a=(unsigned char)bytes[i],b=i+1<bytes.size()?(unsigned char)bytes[i+1]:0,c=i+2<bytes.size()?(unsigned char)bytes[i+2]:0;const unsigned v=(a<<16)|(b<<8)|c;out+=alphabet[(v>>18)&63];out+=alphabet[(v>>12)&63];out+=i+1<bytes.size()?alphabet[(v>>6)&63]:'=';out+=i+2<bytes.size()?alphabet[v&63]:'=';}
 return out;
}
inline std::string Warm(const std::string& url,unsigned long long revision){const auto id=DriveId(url);if(id.empty())return url;const auto key=id+"|"+std::to_string(revision);{std::lock_guard<std::mutex> g(Mutex());for(auto& e:Cache())if(e.key==key)return std::string(kRoute)+e.token;}auto bytes=Download(id,revision);auto mime=Mime(bytes),token=Token();if(mime.empty()||token.empty())return {};std::lock_guard<std::mutex> g(Mutex());auto& cache=Cache();for(auto& e:cache)if(e.key==key)return std::string(kRoute)+e.token;size_t size=0;for(auto& x:cache)size+=x.bytes.size();while(!cache.empty()&&(cache.size()>=16||size+bytes.size()>16u*1024u*1024u)){size-=cache.front().bytes.size();cache.erase(cache.begin());}cache.push_back({key,token,mime,std::move(bytes)});return std::string(kRoute)+token;}
inline bool Read(const std::string& path,std::string* bytes,std::string* mime){const std::string prefix=kRoute;if(path.rfind(prefix,0)!=0)return false;const auto token=path.substr(prefix.size());if(token.size()!=32||!std::all_of(token.begin(),token.end(),[](char c){return(c>='0'&&c<='9')||(c>='a'&&c<='f');}))return false;std::lock_guard<std::mutex> g(Mutex());for(auto& e:Cache())if(e.token==token){*bytes=e.bytes;*mime=e.mime;return true;}return false;}
}