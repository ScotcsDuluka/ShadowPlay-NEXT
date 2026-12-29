#pragma once
#include "NextVisualFrameBroker.h"
#include <bcrypt.h>
#include <fstream>
// Visual SL test producer. Explicit one-shot opt-in, exact executable identity,
// same interactive user/session. This module never attaches or loads a DLL.
namespace next_visual_sl_test {
static osc::next_visual::FrameBroker broker;static DWORD requestedPid=0;static HANDLE verifiedProcess=nullptr;static bool verified=false,reported=false;
static std::wstring Digest(const std::wstring& path){HANDLE f=CreateFileW(path.c_str(),GENERIC_READ,FILE_SHARE_READ|FILE_SHARE_DELETE,nullptr,OPEN_EXISTING,FILE_FLAG_SEQUENTIAL_SCAN,nullptr);if(f==INVALID_HANDLE_VALUE)return {};BCRYPT_ALG_HANDLE a=nullptr;BCRYPT_HASH_HANDLE hash=nullptr;std::wstring result;unsigned char out[32],buf[65536];DWORD n=0;if(BCryptOpenAlgorithmProvider(&a,BCRYPT_SHA256_ALGORITHM,nullptr,0)>=0&&BCryptCreateHash(a,&hash,nullptr,0,nullptr,0,0)>=0){bool ok=true;while(true){if(!ReadFile(f,buf,sizeof(buf),&n,nullptr)){ok=false;break;}if(!n)break;if(BCryptHashData(hash,buf,n,0)<0){ok=false;break;}}if(ok&&BCryptFinishHash(hash,out,sizeof(out),0)>=0){const wchar_t* hex=L"0123456789ABCDEF";for(auto v:out){result+=hex[v>>4];result+=hex[v&15];}}}if(hash)BCryptDestroyHash(hash);if(a)BCryptCloseAlgorithmProvider(a,0);CloseHandle(f);return result;}
static bool SameUser(HANDLE p){HANDLE a=nullptr,b=nullptr;bool ok=false;if(OpenProcessToken(p,TOKEN_QUERY,&a)&&OpenProcessToken(GetCurrentProcess(),TOKEN_QUERY,&b)){BYTE x[1024],y[1024];DWORD n;if(GetTokenInformation(a,TokenUser,x,sizeof(x),&n)&&GetTokenInformation(b,TokenUser,y,sizeof(y),&n))ok=EqualSid(reinterpret_cast<TOKEN_USER*>(x)->User.Sid,reinterpret_cast<TOKEN_USER*>(y)->User.Sid)!=FALSE;}if(a)CloseHandle(a);if(b)CloseHandle(b);return ok;}
static bool Verify(DWORD pid){DWORD session=0,ours=0;if(!pid||!ProcessIdToSessionId(pid,&session)||!ProcessIdToSessionId(GetCurrentProcessId(),&ours)||session!=ours)return false;HANDLE p=OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION|SYNCHRONIZE,FALSE,pid);if(!p)return false;wchar_t path[32768];DWORD n=32768;bool ok=QueryFullProcessImageNameW(p,0,path,&n)&&SameUser(p);if(ok){std::wstring s(path,n);ok=_wcsicmp(std::filesystem::path(s).filename().c_str(),L"Smash_Legends.exe")==0&&Digest(s)==L"7ECFB87F36A857B77DE50C15DA2FDB77D91D2DA2AB33A722364B26FC43E5DF1C"&&WaitForSingleObject(p,0)==WAIT_TIMEOUT;}if(ok){verifiedProcess=p;return true;}CloseHandle(p);return false;}
static void ConsumeOneShot(){wchar_t path[32768];auto n=GetModuleFileNameW(nullptr,path,32768);if(!n||n>=32768)return;auto flag=std::filesystem::path(std::wstring(path,n)).parent_path()/L"next-visual-sl-test.once";std::error_code ec;if(!std::filesystem::is_regular_file(flag,ec)||std::filesystem::file_size(flag,ec)>16)return;std::ifstream f(flag);std::string value;f>>value;f.close();if(!DeleteFileW(flag.c_str()))return;try{size_t used=0;unsigned long pid=std::stoul(value,&used);if(used!=value.size()||pid==0)return;requestedPid=static_cast<DWORD>(pid);}catch(...){return;}verified=Verify(requestedPid);if(!verified){Log("[next-visual-sl-test] identity rejected");return;}if(!broker.Begin(requestedPid)){verified=false;Log("[next-visual-sl-test] broker start failed");return;}Log("[next-visual-sl-test] verified SL identity; local broker ready; waiting for approved consumer");}
static void Observe(ID3D11Device* device,ID3D11Texture2D* frame,bool visible){
    if(!verified||!verifiedProcess)return;
    static std::uint64_t observeCount=0;
    static ULONGLONG lastStatus=0;
    ++observeCount;
    if(observeCount==1)Log(std::string("[next-visual-sl-test] Observe entered device=")+(device?"present":"null")+
        " frame="+(frame?"present":"null")+" visible="+(visible?"true":"false"));
    if(WaitForSingleObject(verifiedProcess,0)!=WAIT_TIMEOUT){verified=false;Log("[next-visual-sl-test] consumer exited; stopping broker");broker.Stop();return;}
    if(broker.Active())broker.Publish(device,frame,visible&&frame!=nullptr);
    else if(observeCount==1)Log("[next-visual-sl-test] Observe entered but broker is inactive");
    const auto now=GetTickCount64();
    if(now-lastStatus>=5000){
        lastStatus=now;
        Log("[next-visual-sl-test] status observe_n="+std::to_string(observeCount)+
            " broker_active="+(broker.Active()?"true":"false")+
            " offer_delivered="+(broker.Delivered()?"true":"false")+
            " draw_ack="+(broker.Drawn()?"true":"false"));
    }
    if(!reported&&broker.Drawn()){reported=true;Log("[next-visual-sl-test] SL verified consumer acknowledged actual DX11 Present draw");}
}
static void Stop(){broker.Stop();if(verifiedProcess){CloseHandle(verifiedProcess);verifiedProcess=nullptr;}verified=false;}
}