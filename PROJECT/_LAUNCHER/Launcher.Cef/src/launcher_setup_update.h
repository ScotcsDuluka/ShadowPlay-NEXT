#pragma once
#include <functional>
#include "launcher_version_status.h"
#include "launcher_util.h"
#include "launcher_account_pipe_client.h"
#include <bcrypt.h>
#include <filesystem>
#include <atomic>
#include <algorithm>
#pragma comment(lib,"bcrypt.lib")
namespace launchupdate {
struct Plan{std::string channel,version,setupVersion,setupUrl,setupHash;unsigned setupSize=0;std::string catalogHash;bool dynamic=false;std::string catalogUrl;};
inline const launcherjson::JVal* Release(const launcherjson::JVal& root,const std::string& channel){
 if(channel=="Global")return root.Find("launcher");const auto* c=root.Find("channels");return c?c->Find(launchversion::ChannelKey(channel).c_str()):nullptr;
}
inline bool VerifyDynamicMetadata(const launchversion::Installer& installer,const std::string& catalog,const std::string& key);
inline constexpr char kDynamicReleaseKey[]="4d988fdb5a632bdcbe1a9b112dfaefa0a9fdba7d0f18e617414b41dcf2f5abc266de177eb56a443973f2b18d29547ae3ee090b04da0429415fbe5939136100fb";
inline std::string Reason(const std::string& body,const std::string& channel,const std::string& version,Plan* plan){
 if(channel!="Global"&&channel!="CBTTEST"&&channel!="CBT1")return "invalid_channel";
 std::array<unsigned,4> v{};if(!launchversion::Version(version,&v))return "invalid_version";
 launcherjson::JVal normalized,root;if(!launcherjson::Parse(launchversion::Normalize(body,channel,true),&normalized)||!launcherjson::GetBool(normalized,"ok")||!launcherjson::Parse(body,&root))return "release_unavailable";
 if(launcherjson::GetStr(normalized,"version")!=version)return "version_changed";
 const auto* release=Release(root,channel);if(!release||!launchversion::DownloadReady(release->Find("update")))return "package_not_published";
  launchversion::Installer installer;std::string catalog;const bool dynamic=true;
 if(dynamic){if(!launchversion::SelectDynamicInstaller(root,&installer,&catalog))return "dynamic_setup_not_published";if(!VerifyDynamicMetadata(installer,catalog,kDynamicReleaseKey))return "dynamic_setup_signature_invalid";}

 *plan={channel,version,installer.version,installer.url,launcherutil::LowerAscii(installer.hash),installer.size,launcherutil::LowerAscii(catalog),dynamic};
 if(dynamic){const auto* cat=root.Find("dynamic_catalog");if(!cat)return "dynamic_catalog_unavailable";plan->catalogUrl=launcherjson::GetStr(*cat,"download_url");if(!launchversion::SafeDownloadUrl(plan->catalogUrl))return "dynamic_catalog_unavailable";}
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
inline std::vector<unsigned char> HexBytes(const std::string& s){std::vector<unsigned char> b;if(s.size()%2)return b;const auto digit=[](char c)->int{if(c>='0'&&c<='9')return c-'0';if(c>='a'&&c<='f')return c-'a'+10;return -1;};for(size_t i=0;i<s.size();i+=2){int x=digit(s[i]),y=digit(s[i+1]);if(x<0||y<0)return {};b.push_back(static_cast<unsigned char>(x*16+y));}return b;}
inline std::string DynamicMetadataMessage(const launchversion::Installer& d,const std::string& catalog){
 std::string m="ShadowPlay-NEXT-Dynamic-Setup-v1";m.push_back('\0');return m+d.version+"\n"+launcherutil::LowerAscii(d.hash)+"\n"+std::to_string(d.size)+"\n"+d.url+"\n"+launcherutil::LowerAscii(catalog);
}
inline bool VerifyDynamicMetadata(const launchversion::Installer& installer,const std::string& catalog,const std::string& key){
 if(!launchversion::Hash64(installer.hash)||!launchversion::Hash64(catalog)||!launchversion::SafeDownloadUrl(installer.url)||installer.size<3||installer.size>launchversion::kMaxSetupBytes)return false;
 std::array<unsigned,4> v{};if(!launchversion::Version(installer.version,&v))return false;
 auto xy=HexBytes(key),sig=HexBytes(installer.signature),hash=HexBytes(Sha(DynamicMetadataMessage(installer,catalog)));
 if(xy.size()!=64||sig.size()!=64||hash.size()!=32)return false;
 BCRYPT_ECCKEY_BLOB header{BCRYPT_ECDSA_PUBLIC_P256_MAGIC,32};std::vector<unsigned char> blob(sizeof(header)+xy.size());memcpy(blob.data(),&header,sizeof(header));memcpy(blob.data()+sizeof(header),xy.data(),xy.size());
 BCRYPT_ALG_HANDLE alg=nullptr;if(BCryptOpenAlgorithmProvider(&alg,BCRYPT_ECDSA_P256_ALGORITHM,nullptr,0)<0)return false;
 BCRYPT_KEY_HANDLE pub=nullptr;bool ok=false;if(BCryptImportKeyPair(alg,nullptr,BCRYPT_ECCPUBLIC_BLOB,&pub,blob.data(),static_cast<ULONG>(blob.size()),0)>=0){ok=BCryptVerifySignature(pub,nullptr,hash.data(),32,sig.data(),64,0)>=0;BCryptDestroyKey(pub);}BCryptCloseAlgorithmProvider(alg,0);return ok;
}
inline bool Match(const std::string& bytes,const std::string& expected){auto hash=Sha(bytes);return !hash.empty()&&launcherutil::LowerAscii(expected)==hash;}
inline constexpr DWORD kLimit=launchversion::kMaxSetupBytes;
inline bool SafeDir(const std::wstring& d){DWORD a=GetFileAttributesW(d.c_str());return a!=INVALID_FILE_ATTRIBUTES&&(a&FILE_ATTRIBUTE_DIRECTORY)&&!(a&FILE_ATTRIBUTE_REPARSE_POINT);}
inline std::string ReadFileBytes(const std::wstring& path){
 HANDLE file=CreateFileW(path.c_str(),GENERIC_READ,FILE_SHARE_READ,nullptr,OPEN_EXISTING,FILE_FLAG_OPEN_REPARSE_POINT,nullptr);if(file==INVALID_HANDLE_VALUE)return {};
 BY_HANDLE_FILE_INFORMATION i{};std::string out;if(GetFileInformationByHandle(file,&i)&&!(i.dwFileAttributes&(FILE_ATTRIBUTE_DIRECTORY|FILE_ATTRIBUTE_REPARSE_POINT))&&i.nNumberOfLinks==1&&i.nFileSizeHigh==0&&i.nFileSizeLow>0&&i.nFileSizeLow<=kLimit){out.resize(i.nFileSizeLow);DWORD n=0;if(!ReadFile(file,out.data(),i.nFileSizeLow,&n,nullptr)||n!=i.nFileSizeLow)out.clear();}CloseHandle(file);return out;
}
inline std::string Download(const std::string& url,size_t limit=kLimit){
 if(!launchversion::SafeDownloadUrl(url))return {};
 struct Close{HINTERNET h;~Close(){if(h)WinHttpCloseHandle(h);}};
 Close s{WinHttpOpen(L"ShadowPlay NEXT Setup Update",WINHTTP_ACCESS_TYPE_NO_PROXY,WINHTTP_NO_PROXY_NAME,WINHTTP_NO_PROXY_BYPASS,0)};if(!s.h)return {};WinHttpSetTimeouts(s.h,15000,20000,30000,45000);
 Close c{WinHttpConnect(s.h,L"drive.usercontent.google.com",443,0)};if(!c.h)return {};
 const auto path=launcherutil::Utf8ToWide(url.substr(std::string("https://drive.usercontent.google.com").size())+"&confirm=t"); // Fixed provider transfer option; final PE size and SHA remain mandatory.
 Close r{WinHttpOpenRequest(c.h,L"GET",path.c_str(),nullptr,WINHTTP_NO_REFERER,WINHTTP_DEFAULT_ACCEPT_TYPES,WINHTTP_FLAG_SECURE)};if(!r.h)return {};
 DWORD disable=WINHTTP_DISABLE_COOKIES|WINHTTP_DISABLE_AUTHENTICATION|WINHTTP_DISABLE_REDIRECTS,never=WINHTTP_OPTION_REDIRECT_POLICY_NEVER;
 if(!WinHttpSetOption(r.h,WINHTTP_OPTION_DISABLE_FEATURE,&disable,sizeof(disable))||!WinHttpSetOption(r.h,WINHTTP_OPTION_REDIRECT_POLICY,&never,sizeof(never)))return {};
 if(!WinHttpSendRequest(r.h,WINHTTP_NO_ADDITIONAL_HEADERS,0,WINHTTP_NO_REQUEST_DATA,0,0,0)||!WinHttpReceiveResponse(r.h,nullptr))return {};
 DWORD status=0,n=sizeof(status);if(!WinHttpQueryHeaders(r.h,WINHTTP_QUERY_STATUS_CODE|WINHTTP_QUERY_FLAG_NUMBER,WINHTTP_HEADER_NAME_BY_INDEX,&status,&n,WINHTTP_NO_HEADER_INDEX)||status!=200)return {};
 std::string out;char buf[65536];auto until=GetTickCount64()+120000;while(GetTickCount64()<until){DWORD got=0;if(!WinHttpReadData(r.h,buf,sizeof(buf),&got))return {};if(!got)return out;if(out.size()+got>limit)return {};out.append(buf,got);}return {};
}
inline bool DecodeCatalog64(const std::string& encoded,std::string* out){
 if(!out||encoded.empty()||encoded.size()%4==1)return false;out->clear();unsigned bits=0,acc=0;
 for(unsigned char c:encoded){int v=c>='A'&&c<='Z'?c-'A':c>='a'&&c<='z'?c-'a'+26:c>='0'&&c<='9'?c-'0'+52:c=='-'?62:c=='_'?63:-1;if(v<0)return false;acc=(acc<<6)|unsigned(v);bits+=6;if(bits>=8){bits-=8;out->push_back(char((acc>>bits)&255));acc&=(1u<<bits)-1;}}
 return acc==0;
}
inline bool VerifyCatalogEnvelope(const Plan& p,const std::string& bytes,const std::string& key=kDynamicReleaseKey){
 if(bytes.empty()||bytes.size()>65536||!Match(bytes,p.catalogHash))return false;
 launcherjson::JVal envelope,body;if(!launcherjson::Parse(bytes,&envelope)||envelope.type!=launcherjson::JVal::kObj||envelope.obj.size()!=2)return false;
 std::string raw,sig;if(!DecodeCatalog64(launcherjson::GetStr(envelope,"catalog_b64"),&raw)||!DecodeCatalog64(launcherjson::GetStr(envelope,"signature_b64"),&sig)||sig.size()!=64)return false;
 std::string message="ShadowPlay-NEXT-Release-v1";message.push_back('\0');message+="Dynamic-Catalog-v1";message.push_back('\0');message+=raw;auto xy=HexBytes(key),hash=HexBytes(Sha(message));if(xy.size()!=64||hash.size()!=32)return false;
 BCRYPT_ECCKEY_BLOB header{BCRYPT_ECDSA_PUBLIC_P256_MAGIC,32};std::vector<unsigned char> blob(sizeof(header)+xy.size());memcpy(blob.data(),&header,sizeof(header));memcpy(blob.data()+sizeof(header),xy.data(),xy.size());
 BCRYPT_ALG_HANDLE alg=nullptr;if(BCryptOpenAlgorithmProvider(&alg,BCRYPT_ECDSA_P256_ALGORITHM,nullptr,0)<0)return false;BCRYPT_KEY_HANDLE pub=nullptr;bool verified=false;
 if(BCryptImportKeyPair(alg,nullptr,BCRYPT_ECCPUBLIC_BLOB,&pub,blob.data(),static_cast<ULONG>(blob.size()),0)>=0){verified=BCryptVerifySignature(pub,nullptr,hash.data(),32,reinterpret_cast<PUCHAR>(sig.data()),64,0)>=0;BCryptDestroyKey(pub);}BCryptCloseAlgorithmProvider(alg,0);
 if(!verified||!launcherjson::Parse(raw,&body)||body.type!=launcherjson::JVal::kObj||launcherjson::GetStr(body,"product")!="ShadowPlay NEXT")return false;
 const auto* setup=body.Find("setup");const auto* size=setup?setup->Find("size_bytes"):nullptr;
 if(!(setup&&size&&size->type==launcherjson::JVal::kNum&&size->num==p.setupSize&&launcherjson::GetStr(*setup,"version")==p.setupVersion&&launcherjson::GetStr(*setup,"sha256")==p.setupHash))return false;
 // The UI/unsigned availability row cannot select a different signed version.
 if(p.channel=="Global"){const auto* role=body.Find("launcher");return role&&launcherjson::GetStr(*role,"version")==p.version;}
 if(p.channel!="CBTTEST"&&p.channel!="CBT1")return false;
 const auto* rows=body.Find("builds");if(!rows||rows->type!=launcherjson::JVal::kArr)return false;unsigned matches=0;
 for(const auto& row:rows->arr){const auto* role=row.Find("package");if(role&&launcherjson::GetStr(*role,"channel")==p.channel&&launcherjson::GetStr(*role,"version")==p.version)++matches;}
 return matches==1;
}
inline bool VerifySetup(const std::wstring& file,const Plan& p){const auto b=ReadFileBytes(file);return b.size()>2&&(!p.setupSize||b.size()==p.setupSize)&&b[0]=='M'&&b[1]=='Z'&&Match(b,p.setupHash)&&launchversion::FileVersion(file.c_str())==p.setupVersion;}
inline bool PrepareFile(const Plan& p,std::wstring* out){
 const auto root=launcherutil::GetLocalDataDir();if(!SafeDir(root))return false;
 auto cache=launcherutil::JoinPath(root,L"Setup");CreateDirectoryW(cache.c_str(),nullptr);if(!SafeDir(cache))return false;if(p.dynamic){cache=launcherutil::JoinPath(cache,L"Dynamic");CreateDirectoryW(cache.c_str(),nullptr);if(!SafeDir(cache))return false;}
 // Fixed channel and numeric validated build/version isolate each Setup cache lane.
 std::array<unsigned,4> bp{},sp{};if((p.channel!="Global"&&p.channel!="CBTTEST"&&p.channel!="CBT1")||!launchversion::Version(p.version,&bp)||!launchversion::Version(p.setupVersion,&sp))return false;
 const auto dest=launcherutil::JoinPath(cache,launcherutil::Utf8ToWide(p.dynamic?"NEXT Dynamic Setup-"+p.setupHash+".exe":"NEXT Setup-"+p.channel+"-"+p.version+"-"+p.setupVersion+".exe"));DWORD attr=GetFileAttributesW(dest.c_str());if(attr!=INVALID_FILE_ATTRIBUTES&&(attr&(FILE_ATTRIBUTE_DIRECTORY|FILE_ATTRIBUTE_REPARSE_POINT)))return false;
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
inline std::string Begin(const std::string& channel,const std::string& version,const std::function<bool()>& verifyIdentity={},const std::string& operation="Update"){
 static std::atomic<bool> busy=false;if(busy.exchange(true))return Fail("busy");struct Clear{std::atomic<bool>& b;~Clear(){b=false;}} clear{busy};
 Plan p;const auto reason=Reason(launchversion::ReadPublicBody(),channel,version,&p);if(!reason.empty())return Fail(reason);const bool stageReady=p.setupVersion=="4.10.1001.8";if(operation!="Install"&&operation!="Update"&&operation!="Uninstall")return Fail("invalid_setup_operation");if(operation=="Uninstall"&&(!stageReady||channel=="Global"))return Fail("uninstall_setup_not_ready");
 if(channel=="Global"){std::array<unsigned,4> a{},b{};if(!launchversion::Version(launchversion::LocalLauncherVersion(),&a)||!launchversion::Version(version,&b)||b<a)return Fail("downgrade_refused");}
 if(!Entitled(p))return Fail("account_access_required");if(p.dynamic&&!VerifyCatalogEnvelope(p,Download(p.catalogUrl,65536)))return Fail("dynamic_catalog_invalid");std::wstring exe;if(!PrepareFile(p,&exe))return Fail("setup_validation_failed");
 // Hold the verified executable open without write/delete sharing across
 // CreateProcess to narrow the local replacement race.
 HANDLE file=CreateFileW(exe.c_str(),GENERIC_READ,FILE_SHARE_READ,nullptr,OPEN_EXISTING,FILE_FLAG_OPEN_REPARSE_POINT,nullptr);if(file==INVALID_HANDLE_VALUE)return Fail("setup_validation_failed");
 bool verified=VerifySetup(exe,p);if(!verified){CloseHandle(file);return Fail("setup_validation_failed");}
 if(!Entitled(p)){CloseHandle(file);return Fail("account_access_required");}
 if(!verifyIdentity||!verifyIdentity()){CloseHandle(file);return Fail("installed_identity_unverified");}
 if(p.dynamic){
  // Container, not Launcher, owns the installation. The native account pipe
  // is image/session checked; grant inputs come only from the signed catalog.
  auto payload="{\"channel\":\""+(p.channel=="Global"?"GLOBAL":p.channel)+"\",\"version\":\""+p.version+"\",\"catalogSha256\":\""+p.catalogHash+"\",\"setupSha256\":\""+p.setupHash+"\"}";
  if(stageReady){payload.pop_back();payload+=",\"operation\":\""+operation+"\"}";}launcherjson::JVal result;const auto raw=launcheraccount::Send("setup_install",payload);
  CloseHandle(file);
  if(!launcherjson::Parse(raw,&result)||!launcherjson::GetBool(result,"ok"))return Fail("container_install_denied");
  const auto* b=result.Find("body");if(!b||!launcherjson::GetBool(*b,"accepted"))return Fail("container_install_denied");
  // Existing caller closes Launcher cooperatively on this accepted response.
  // Container has already quiesced the product and will start the exact Setup
  // only after this Launcher process exits. No user-controlled executable path.
  return "{\"ok\":true,\"launched\":true}";
 }
 return Fail("dynamic_setup_required");
}
}