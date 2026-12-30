#pragma once
#include "launcher_version_status.h"
#include "launcher_util.h"
#include "launcher_account_pipe_client.h"
#include <bcrypt.h>
#include <filesystem>
#include <atomic>
#include <algorithm>
#pragma comment(lib,"bcrypt.lib")
namespace launchupdate {
struct Plan{std::string channel,version,setupVersion,setupUrl,setupHash;unsigned setupSize=0;};
inline const launcherjson::JVal* Release(const launcherjson::JVal& root,const std::string& channel){
 if(channel=="Global")return root.Find("launcher");const auto* c=root.Find("channels");return c?c->Find(launchversion::ChannelKey(channel).c_str()):nullptr;
}
inline std::string Reason(const std::string& body,const std::string& channel,const std::string& version,Plan* plan){
 if(channel!="Global"&&channel!="CBTTEST"&&channel!="CBT1")return "invalid_channel";
 std::array<unsigned,4> v{};if(!launchversion::Version(version,&v))return "invalid_version";
 launcherjson::JVal normalized,root;if(!launcherjson::Parse(launchversion::Normalize(body,channel,true),&normalized)||!launcherjson::GetBool(normalized,"ok")||!launcherjson::Parse(body,&root))return "release_unavailable";
 if(launcherjson::GetStr(normalized,"version")!=version)return "version_changed";
 const auto* release=Release(root,channel);if(!release||!launchversion::DownloadReady(release->Find("update")))return "package_not_published";
 launchversion::Installer installer;if(!launchversion::SelectInstaller(root,channel,version,&installer))return "setup_not_published";
 *plan={channel,version,installer.version,installer.url,installer.hash,installer.size};
 return {};
}
inline std::string Fail(const std::string& code){return "{\"ok\":false,\"code\":\""+code+"\"}";}
inline bool Entitled(const Plan& p){
 if(p.channel=="Global")return true;
 launcherjson::JVal reply;if(!launcherjson::Parse(launcheraccount::Send("status","{}"),&reply)||!launcherjson::GetBool(reply,"ok"))return false;
 const auto* body=reply.Find("body");if(!body||launcherjson::GetStr(*body,"state")!="signed_in"||!launcherjson::GetBool(*body,"verified"))return false;
 if(p.channel=="CBT1"){launcherjson::JVal cbt;if(!launcherjson::Parse(launcheraccount::Send("cbt_status","{}"),&cbt)||!launcherjson::GetBool(cbt,"ok"))return false;const auto* b=cbt.Find("body");return b&&launcherjson::GetBool(*b,"accessGranted");}
 if(p.channel=="CBTTEST"){launcherjson::JVal cbt;if(!launcherjson::Parse(launcheraccount::Send("cbttest_status","{}"),&cbt)||!launcherjson::GetBool(cbt,"ok"))return false;const auto* b=cbt.Find("body");return b&&launcherjson::GetStr(*b,"channel")=="CBTTEST"&&launcherjson::GetBool(*b,"accessGranted");}
 return false;
}
inline std::string Sha(const std::string& bytes){
 BCRYPT_ALG_HANDLE alg=nullptr;if(BCryptOpenAlgorithmProvider(&alg,BCRYPT_SHA256_ALGORITHM,nullptr,0)<0)return {};
 BCRYPT_HASH_HANDLE h=nullptr;DWORD size=0,actual=0;std::string digest;
 if(BCryptGetProperty(alg,BCRYPT_OBJECT_LENGTH,reinterpret_cast<PUCHAR>(&size),sizeof(size),&actual,0)>=0&&size<=65536){
 std::vector<unsigned char> obj(size);unsigned char d[32]{};if(BCryptCreateHash(alg,&h,obj.data(),size,nullptr,0,0)>=0){
 if(BCryptHashData(h,reinterpret_cast<PUCHAR>(const_cast<char*>(bytes.data())),static_cast<ULONG>(bytes.size()),0)>=0&&BCryptFinishHash(h,d,32,0)>=0){for(auto c:d){constexpr char hex[]="0123456789abcdef";digest+=hex[c>>4];digest+=hex[c&15];}}BCryptDestroyHash(h);}}
 BCryptCloseAlgorithmProvider(alg,0);return digest;
}
inline bool Match(const std::string& bytes,const std::string& expected){auto hash=Sha(bytes);return !hash.empty()&&launcherutil::LowerAscii(expected)==hash;}
inline constexpr DWORD kLimit=launchversion::kMaxSetupBytes;
inline bool SafeDir(const std::wstring& d){DWORD a=GetFileAttributesW(d.c_str());return a!=INVALID_FILE_ATTRIBUTES&&(a&FILE_ATTRIBUTE_DIRECTORY)&&!(a&FILE_ATTRIBUTE_REPARSE_POINT);}
inline std::string ReadFileBytes(const std::wstring& path){
 HANDLE file=CreateFileW(path.c_str(),GENERIC_READ,FILE_SHARE_READ,nullptr,OPEN_EXISTING,FILE_FLAG_OPEN_REPARSE_POINT,nullptr);if(file==INVALID_HANDLE_VALUE)return {};
 BY_HANDLE_FILE_INFORMATION i{};std::string out;if(GetFileInformationByHandle(file,&i)&&!(i.dwFileAttributes&(FILE_ATTRIBUTE_DIRECTORY|FILE_ATTRIBUTE_REPARSE_POINT))&&i.nFileSizeHigh==0&&i.nFileSizeLow>0&&i.nFileSizeLow<=kLimit){out.resize(i.nFileSizeLow);DWORD n=0;if(!ReadFile(file,out.data(),i.nFileSizeLow,&n,nullptr)||n!=i.nFileSizeLow)out.clear();}CloseHandle(file);return out;
}
inline std::string Download(const std::string& url){
 if(!launchversion::SafeDownloadUrl(url))return {};
 struct Close{HINTERNET h;~Close(){if(h)WinHttpCloseHandle(h);}};
 Close s{WinHttpOpen(L"ShadowPlay NEXT Setup Update",WINHTTP_ACCESS_TYPE_NO_PROXY,WINHTTP_NO_PROXY_NAME,WINHTTP_NO_PROXY_BYPASS,0)};if(!s.h)return {};WinHttpSetTimeouts(s.h,3000,3000,5000,5000);
 Close c{WinHttpConnect(s.h,L"drive.usercontent.google.com",443,0)};if(!c.h)return {};
 const auto path=launcherutil::Utf8ToWide(url.substr(std::string("https://drive.usercontent.google.com").size()));
 Close r{WinHttpOpenRequest(c.h,L"GET",path.c_str(),nullptr,WINHTTP_NO_REFERER,WINHTTP_DEFAULT_ACCEPT_TYPES,WINHTTP_FLAG_SECURE)};if(!r.h)return {};
 DWORD disable=WINHTTP_DISABLE_COOKIES|WINHTTP_DISABLE_AUTHENTICATION|WINHTTP_DISABLE_REDIRECTS,never=WINHTTP_OPTION_REDIRECT_POLICY_NEVER;
 if(!WinHttpSetOption(r.h,WINHTTP_OPTION_DISABLE_FEATURE,&disable,sizeof(disable))||!WinHttpSetOption(r.h,WINHTTP_OPTION_REDIRECT_POLICY,&never,sizeof(never)))return {};
 if(!WinHttpSendRequest(r.h,WINHTTP_NO_ADDITIONAL_HEADERS,0,WINHTTP_NO_REQUEST_DATA,0,0,0)||!WinHttpReceiveResponse(r.h,nullptr))return {};
 DWORD status=0,n=sizeof(status);if(!WinHttpQueryHeaders(r.h,WINHTTP_QUERY_STATUS_CODE|WINHTTP_QUERY_FLAG_NUMBER,WINHTTP_HEADER_NAME_BY_INDEX,&status,&n,WINHTTP_NO_HEADER_INDEX)||status!=200)return {};
 std::string out;char buf[65536];auto until=GetTickCount64()+120000;while(GetTickCount64()<until){DWORD got=0;if(!WinHttpReadData(r.h,buf,sizeof(buf),&got))return {};if(!got)return out;if(out.size()+got>kLimit)return {};out.append(buf,got);}return {};
}
inline bool VerifySetup(const std::wstring& file,const Plan& p){const auto b=ReadFileBytes(file);return b.size()>2&&(!p.setupSize||b.size()==p.setupSize)&&b[0]=='M'&&b[1]=='Z'&&Match(b,p.setupHash)&&launchversion::FileVersion(file.c_str())==p.setupVersion;}
inline bool PrepareFile(const Plan& p,std::wstring* out){
 const auto root=launcherutil::GetLocalDataDir();if(!SafeDir(root))return false;
 const auto cache=launcherutil::JoinPath(root,L"Setup");CreateDirectoryW(cache.c_str(),nullptr);if(!SafeDir(cache))return false;
 // Fixed channel and numeric validated build/version isolate each Setup cache lane.
 std::array<unsigned,4> bp{},sp{};if((p.channel!="Global"&&p.channel!="CBTTEST"&&p.channel!="CBT1")||!launchversion::Version(p.version,&bp)||!launchversion::Version(p.setupVersion,&sp))return false;
 const auto dest=launcherutil::JoinPath(cache,launcherutil::Utf8ToWide("NEXT Setup-"+p.channel+"-"+p.version+"-"+p.setupVersion+".exe"));DWORD attr=GetFileAttributesW(dest.c_str());if(attr!=INVALID_FILE_ATTRIBUTES&&(attr&(FILE_ATTRIBUTE_DIRECTORY|FILE_ATTRIBUTE_REPARSE_POINT)))return false;
 if(VerifySetup(dest,p)){*out=dest;return true;}
 // Reject downgrade of a valid cached version. An invalid or corrupted file
 // can be replaced only with the exact digest from the owner feed.
 std::array<unsigned,4> old{},next{};if(launchversion::Version(launchversion::FileVersion(dest.c_str()),&old)&&launchversion::Version(p.setupVersion,&next)&&old>next)return false;
 auto bytes=Download(p.setupUrl);if(bytes.size()<2||(p.setupSize&&bytes.size()!=p.setupSize)||bytes[0]!='M'||bytes[1]!='Z'||!Match(bytes,p.setupHash))return false;
 const auto temp=dest+L".part-"+std::to_wstring(GetCurrentProcessId())+L"-"+std::to_wstring(GetTickCount64());
 HANDLE f=CreateFileW(temp.c_str(),GENERIC_WRITE,0,nullptr,CREATE_NEW,FILE_ATTRIBUTE_NORMAL,nullptr);if(f==INVALID_HANDLE_VALUE)return false;
 DWORD n=0;const bool written=WriteFile(f,bytes.data(),static_cast<DWORD>(bytes.size()),&n,nullptr)&&n==bytes.size()&&FlushFileBuffers(f);CloseHandle(f);
 if(!written||!VerifySetup(temp,p)||!MoveFileExW(temp.c_str(),dest.c_str(),MOVEFILE_REPLACE_EXISTING|MOVEFILE_WRITE_THROUGH)){DeleteFileW(temp.c_str());return false;}
 if(!VerifySetup(dest,p))return false;*out=dest;return true;
}
inline std::string Begin(const std::string& channel,const std::string& version){
 static std::atomic<bool> busy=false;if(busy.exchange(true))return Fail("busy");struct Clear{std::atomic<bool>& b;~Clear(){b=false;}} clear{busy};
 Plan p;const auto reason=Reason(launchversion::ReadPublicBody(),channel,version,&p);if(!reason.empty())return Fail(reason);
 if(channel=="Global"){std::array<unsigned,4> a{},b{};if(!launchversion::Version(launchversion::LocalLauncherVersion(),&a)||!launchversion::Version(version,&b)||b<=a)return Fail("already_current");}
 if(!Entitled(p))return Fail("account_access_required");std::wstring exe;if(!PrepareFile(p,&exe))return Fail("setup_validation_failed");
 // Hold the verified executable open without write/delete sharing across
 // CreateProcess to narrow the local replacement race.
 HANDLE file=CreateFileW(exe.c_str(),GENERIC_READ,FILE_SHARE_READ,nullptr,OPEN_EXISTING,FILE_FLAG_OPEN_REPARSE_POINT,nullptr);if(file==INVALID_HANDLE_VALUE)return Fail("setup_validation_failed");
 bool verified=VerifySetup(exe,p);if(!verified){CloseHandle(file);return Fail("setup_validation_failed");}
 if(!Entitled(p)){CloseHandle(file);return Fail("account_access_required");}
 std::wstring cmd=L"\""+exe+L"\" --launcher-channel "+launcherutil::Utf8ToWide(channel);STARTUPINFOW si{};si.cb=sizeof(si);PROCESS_INFORMATION pi{};
 const bool ok=CreateProcessW(exe.c_str(),cmd.data(),nullptr,nullptr,FALSE,0,nullptr,nullptr,&si,&pi)!=0;CloseHandle(file);
 if(!ok)return Fail("setup_launch_failed");CloseHandle(pi.hThread);bool running=WaitForSingleObject(pi.hProcess,800)==WAIT_TIMEOUT;CloseHandle(pi.hProcess);
 return running?"{\"ok\":true,\"launched\":true}":Fail("setup_launch_failed");
}
}