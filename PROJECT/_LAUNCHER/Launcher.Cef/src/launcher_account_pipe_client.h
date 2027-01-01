#pragma once
#include <windows.h>
#include <shellapi.h>
#include <string>
#include <vector>
#include <algorithm>
#include <atomic>
#include "launcher_util.h"
#include "launcher_json.h"
#pragma comment(lib,"advapi32.lib")
namespace launcheraccount {
inline void ConnectionDiagnostic(const char* phase,DWORD code=0){
 // Fixed phase labels and OS error numbers only. Never log request/response contents,
 // account credentials, peer identities or endpoint names.
 static std::atomic<ULONGLONG> last{0};
 const auto now=GetTickCount64();auto previous=last.load(std::memory_order_relaxed);
 if(previous && now-previous<5000)return;
 if(!last.compare_exchange_strong(previous,now,std::memory_order_relaxed))return;
 const auto saved=GetLastError();
 launcherutil::LogLine(std::string("account connection unavailable: phase=")+phase+" code="+std::to_string(code));
 SetLastError(saved);
}
struct Handle { HANDLE h=INVALID_HANDLE_VALUE; explicit Handle(HANDLE x=INVALID_HANDLE_VALUE):h(x){} ~Handle(){if(h&&h!=INVALID_HANDLE_VALUE)CloseHandle(h);} Handle(const Handle&)=delete; Handle& operator=(const Handle&)=delete; explicit operator bool() const{return h&&h!=INVALID_HANDLE_VALUE;} };
inline bool SameUser(HANDLE proc){
 HANDLE a=nullptr,b=nullptr;if(!OpenProcessToken(GetCurrentProcess(),TOKEN_QUERY,&a))return false;Handle ta(a);
 if(!OpenProcessToken(proc,TOKEN_QUERY,&b))return false;Handle tb(b);
 DWORD n=0,m=0;GetTokenInformation(a,TokenUser,nullptr,0,&n);GetTokenInformation(b,TokenUser,nullptr,0,&m);
 if(!n||!m||n>65536||m>65536)return false;std::vector<unsigned char> x(n),y(m);
 return GetTokenInformation(a,TokenUser,x.data(),n,&n)&&GetTokenInformation(b,TokenUser,y.data(),m,&m)&&EqualSid(reinterpret_cast<TOKEN_USER*>(x.data())->User.Sid,reinterpret_cast<TOKEN_USER*>(y.data())->User.Sid);
}
inline bool VerifyPeer(HANDLE pipe,DWORD session){
 ULONG pid=0; DWORD peer=0;if(!GetNamedPipeServerProcessId(pipe,&pid)||!pid||!ProcessIdToSessionId(pid,&peer)||peer!=session)return false;
 Handle proc(OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION,FALSE,pid));if(!proc||!SameUser(proc.h))return false;
 wchar_t actual[32768];DWORD n=32768;if(!QueryFullProcessImageNameW(proc.h,0,actual,&n))return false;
 const auto expected=launcherutil::JoinPath(launcherutil::GetRootDir(),L"NEXT Container\\NEXT Container User.exe");
 return _wcsicmp(actual,expected.c_str())==0;
}
inline bool Transfer(HANDLE h,void* buf,DWORD size,bool writing,ULONGLONG deadline){
 auto* p=static_cast<unsigned char*>(buf);
 while(size){Handle ev(CreateEventW(nullptr,TRUE,FALSE,nullptr));if(!ev)return false;OVERLAPPED ov={};ov.hEvent=ev.h;DWORD got=0;
 BOOL ok=writing?WriteFile(h,p,size,&got,&ov):ReadFile(h,p,size,&got,&ov);
 if(!ok){if(GetLastError()!=ERROR_IO_PENDING)return false;ULONGLONG now=GetTickCount64();DWORD wait=now>=deadline?0:static_cast<DWORD>(deadline-now);
 if(WaitForSingleObject(ev.h,wait)!=WAIT_OBJECT_0){CancelIoEx(h,&ov);GetOverlappedResult(h,&ov,&got,TRUE);return false;}
 if(!GetOverlappedResult(h,&ov,&got,FALSE))return false;}
 if(!got||got>size)return false;p+=got;size-=got;}
 return true;
}
inline bool LaunchUrl(const std::string& s){
 const std::string prefix="http://127.0.0.1:";if(s.rfind(prefix,0)!=0)return false;auto end=s.find("/#",prefix.size());
 if(end==std::string::npos||end-prefix.size()<4||end-prefix.size()>5||s.size()!=end+2+43)return false;
 unsigned port=0;for(auto i=prefix.size();i<end;++i){if(s[i]<'0'||s[i]>'9')return false;port=port*10+unsigned(s[i]-'0');}
 if(port<1024||port>65535)return false;for(auto i=end+2;i<s.size();i++){char c=s[i];if(!((c>='a'&&c<='z')||(c>='A'&&c<='Z')||(c>='0'&&c<='9')||c=='-'||c=='_'))return false;}return true;
}
inline bool StudioUrl(const std::string& s){const std::string fixed="https://duluka-studios.pages.dev/account/#next_desktop=";if(s.rfind(fixed,0)!=0||s.size()!=fixed.size()+8)return false;for(size_t i=fixed.size();i<s.size();i++){const char c=s[i];if(!((c>='A'&&c<='Z')||(c>='0'&&c<='9')))return false;}return true;}
inline void Sanitize(launcherjson::JVal& v){
 if(v.type==launcherjson::JVal::kObj){auto& a=v.obj;a.erase(std::remove_if(a.begin(),a.end(),[](auto& e){auto k=launcherutil::LowerAscii(e.first);return k=="browserurl"||k.find("token")!=std::string::npos||k.find("password")!=std::string::npos||k=="devicekey"||k=="secret"||k=="emailproof";}),a.end());for(auto& e:a)Sanitize(e.second);}
 else if(v.type==launcherjson::JVal::kArr)for(auto& x:v.arr)Sanitize(x);
}
inline HANDLE ConnectBeforeWrite(const std::wstring& name){
 const auto stop=GetTickCount64()+3000;
 for(;;){
  HANDLE h=CreateFileW(name.c_str(),0x0012019B,0,nullptr,OPEN_EXISTING,FILE_FLAG_OVERLAPPED|SECURITY_SQOS_PRESENT|SECURITY_IDENTIFICATION,nullptr);
  if(h!=INVALID_HANDLE_VALUE)return h;
  if(GetLastError()!=ERROR_PIPE_BUSY)return INVALID_HANDLE_VALUE;
  const auto now=GetTickCount64();if(now>=stop)return INVALID_HANDLE_VALUE;
  const DWORD wait=static_cast<DWORD>(std::min<ULONGLONG>(stop-now,250));
  if(!WaitNamedPipeW(name.c_str(),wait)&&GetLastError()!=ERROR_SEM_TIMEOUT)return INVALID_HANDLE_VALUE;
 }
}
inline std::string Send(const std::string& action,std::string payload){
 const std::string fail="{\"ok\":false,\"error\":\"Account service unavailable\"}";
 static const char* allowed[]={"status","login","forgot","register_email_send","register_email_verify","register","provider_begin","provider_cancel","provider_resend","browser_begin","browser_resend","browser_cancel","feedback_status","feedback_submit","cbt_status","cbttest_status","build_runtime_status","build_identity_status","build_identity_match","setup_prepare","setup_install","cbttest_notification_shown","profile_media","profile_motion","profile_media_chunk","logout"};
 bool valid=false;for(auto t:allowed)if(action==t)valid=true;if(!valid||payload.size()>32000)return fail;
 std::string message="{\"v\":1,\"command\":\""+action+"\",\"payload\":"+payload+"}";
 if(!payload.empty())SecureZeroMemory(&payload[0],payload.size());
 struct Wipe{std::string& s;~Wipe(){if(!s.empty())SecureZeroMemory(&s[0],s.size());}} wipe{message};
 DWORD session=0;if(!ProcessIdToSessionId(GetCurrentProcessId(),&session)){ConnectionDiagnostic("session",GetLastError());return fail;}
 const std::wstring name=L"\\\\.\\pipe\\Duluka.ShadowPlay.Next.Account.v1."+std::to_wstring(session);
 Handle pipe(ConnectBeforeWrite(name));if(!pipe){ConnectionDiagnostic("connect",GetLastError());return fail;}if(!VerifyPeer(pipe.h,session)){ConnectionDiagnostic("peer_verification");return fail;}
 DWORD length=static_cast<DWORD>(message.size());ULONGLONG deadline=GetTickCount64()+((action=="build_identity_status"||action=="build_identity_match")?3500:25000);
 if(!Transfer(pipe.h,&length,4,true,deadline)||!Transfer(pipe.h,&message[0],length,true,deadline)||!Transfer(pipe.h,&length,4,false,deadline)||!length||length>32768){ConnectionDiagnostic("request_response");return fail;}
 std::string out(length,'\0');if(!Transfer(pipe.h,&out[0],length,false,deadline)){ConnectionDiagnostic("response_read");return fail;}
 launcherjson::JVal result;if(!launcherjson::Parse(out,&result)||result.type!=launcherjson::JVal::kObj){ConnectionDiagnostic("response_format");return fail;}
 const auto* ok=result.Find("ok");if(!ok||ok->type!=launcherjson::JVal::kBool){ConnectionDiagnostic("response_status");return fail;}
 if(ok->b&&action=="setup_install"){const auto* body=result.Find("body");const auto* accepted=body?body->Find("accepted"):nullptr;if(!accepted||accepted->type!=launcherjson::JVal::kBool||!accepted->b)return fail;auto ack=launcherjson::GetStr(*body,"receiptToken");if(ack.size()!=43||!std::all_of(ack.begin(),ack.end(),[](char c){return (c>='A'&&c<='Z')||(c>='a'&&c<='z')||(c>='0'&&c<='9')||c=='-'||c=='_';})||!Transfer(pipe.h,ack.data(),43,true,deadline))return fail;}
 if(ok->b&&(action=="provider_begin"||action=="provider_resend"||action=="browser_begin"||action=="browser_resend")){
 const auto* body=result.Find("body");const auto url=body?launcherjson::GetStr(*body,"browserUrl"):"";
 if((action=="browser_begin"||action=="browser_resend"? !StudioUrl(url):!LaunchUrl(url))||reinterpret_cast<INT_PTR>(ShellExecuteW(nullptr,L"open",launcherutil::Utf8ToWide(url).c_str(),nullptr,nullptr,SW_SHOWNORMAL))<=32)return "{\"ok\":false,\"error\":\"Unable to open browser\"}";
 }
 Sanitize(result);return launcherjson::Serialize(result);
}
}

