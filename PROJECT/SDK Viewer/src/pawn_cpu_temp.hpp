#pragma once
// Optional read-only package temperature from the installed signed PawnIO
// driver and official IntelMSR 0.2.11 module. No service changes or writes.
#ifndef NOMINMAX
#define NOMINMAX
#endif
#include <windows.h>
#include <shlobj.h>
#include <intrin.h>
#include <bcrypt.h>
#include <atomic>
#include <thread>
#include <array>
#include <cmath>
#include <string>
#pragma comment(lib,"shell32.lib")
#pragma comment(lib,"ole32.lib")
#pragma comment(lib,"bcrypt.lib")
namespace viewer {
inline float intelPackageTemp(uint64_t target,uint64_t status){
    const unsigned tj=unsigned((target>>16)&0xff),delta=unsigned((status>>16)&0x7f);
    if(!(status&(uint64_t(1)<<31))||tj<50||tj>125||delta>tj)return -1;
    return float(tj-delta);
}
class PawnPackageSensor {
    using OpenFn=HRESULT(WINAPI*)(PHANDLE);
    using LoadFn=HRESULT(WINAPI*)(HANDLE,const UCHAR*,SIZE_T);
    using ExecFn=HRESULT(WINAPI*)(HANDLE,PCSTR,const ULONG64*,SIZE_T,PULONG64,SIZE_T,PSIZE_T);
    using CloseFn=HRESULT(WINAPI*)(HANDLE);
    HMODULE library=nullptr;HANDLE handle=nullptr,stop=nullptr;
    ExecFn execute=nullptr;CloseFn closeFn=nullptr;
    std::thread worker;
    std::atomic<float> temp{-1};std::atomic<uint64_t> tick{0};
    uint64_t target=0;
    static bool intelDts(){
        int a[4]{};__cpuid(a,0);
        if(a[0]<6||a[1]!=0x756e6547||a[3]!=0x49656e69||a[2]!=0x6c65746e)return false;
        __cpuid(a,6);return (a[0]&(1<<6))!=0; // CPU package thermal sensor
    }
    static bool digest(const UCHAR* bytes,ULONG size){
        const std::array<UCHAR,32> expected={0xd6,0xed,0x85,0xd6,0x5a,0xb1,0x7a,0x22,0xf8,0x13,0xef,0x98,0x20,0x7d,0x6d,0x53,0x71,0x55,0xee,0x2d,0xed,0x59,0x76,0xa2,0x1c,0xb4,0x84,0x13,0xc9,0xb9,0x2e,0x5f};
        BCRYPT_ALG_HANDLE alg=nullptr;std::array<UCHAR,32> actual{};
        if(BCryptOpenAlgorithmProvider(&alg,BCRYPT_SHA256_ALGORITHM,nullptr,0)<0)return false;
        bool ok=BCryptHash(alg,nullptr,0,const_cast<PUCHAR>(bytes),size,actual.data(),ULONG(actual.size()))>=0;
        BCryptCloseAlgorithmProvider(alg,0);return ok&&actual==expected;
    }
    static bool module(std::array<UCHAR,5324>& bytes){
        wchar_t exe[32768]{};DWORD len=GetModuleFileNameW(nullptr,exe,32768);
        if(!len||len>=32768)return false;
        std::wstring name(exe,len);auto pos=name.find_last_of(L"\\/");
        if(pos==std::wstring::npos)return false;
        name.resize(pos+1);name+=L"IntelMSR.bin";
        HANDLE file=CreateFileW(name.c_str(),GENERIC_READ,FILE_SHARE_READ,nullptr,OPEN_EXISTING,FILE_ATTRIBUTE_NORMAL,nullptr);
        if(file==INVALID_HANDLE_VALUE)return false;
        LARGE_INTEGER size{};DWORD got=0;bool ok=GetFileSizeEx(file,&size)&&size.QuadPart==static_cast<LONGLONG>(bytes.size())&&ReadFile(file,bytes.data(),DWORD(bytes.size()),&got,nullptr)&&got==bytes.size();
        CloseHandle(file);return ok&&digest(bytes.data(),ULONG(bytes.size()));
    }
    bool read(ULONG64 index,uint64_t& value){
        // Exactly two fixed, read-only Intel sensor registers. No arbitrary
        // MSR requests and no write function export available to this class.
        if(index!=0x1a2&&index!=0x1b1)return false;
        ULONG64 result=0;SIZE_T count=0;
        if(!handle||!execute||FAILED(execute(handle,"ioctl_read_msr",&index,1,&result,1,&count))||count!=1)return false;
        value=result;return true;
    }
    void reset(){if(handle&&closeFn)closeFn(handle);handle=nullptr;execute=nullptr;closeFn=nullptr;if(library)FreeLibrary(library);library=nullptr;target=0;}
    bool open(){
        std::array<UCHAR,5324> bytes{};if(!module(bytes))return false;
        PWSTR pf=nullptr;if(FAILED(SHGetKnownFolderPath(FOLDERID_ProgramFiles,0,nullptr,&pf))||!pf)return false;
        std::wstring dll(pf);CoTaskMemFree(pf);dll+=L"\\PawnIO\\PawnIOLib.dll";
        library=LoadLibraryExW(dll.c_str(),nullptr,LOAD_LIBRARY_SEARCH_DLL_LOAD_DIR|LOAD_LIBRARY_SEARCH_SYSTEM32);
        if(!library)return false;
        auto openFn=reinterpret_cast<OpenFn>(GetProcAddress(library,"pawnio_open"));
        auto loadFn=reinterpret_cast<LoadFn>(GetProcAddress(library,"pawnio_load"));
        execute=reinterpret_cast<ExecFn>(GetProcAddress(library,"pawnio_execute"));
        closeFn=reinterpret_cast<CloseFn>(GetProcAddress(library,"pawnio_close"));
        if(!openFn||!loadFn||!execute||!closeFn||FAILED(openFn(&handle))||!handle||
           FAILED(loadFn(handle,bytes.data(),bytes.size()))||!read(0x1a2,target)){reset();return false;}
        return true;
    }
    void run(){
        while(WaitForSingleObject(stop,0)==WAIT_TIMEOUT){
            DWORD delay=1000;float value=-1;
            if(handle||open()){
                uint64_t status=0;
                if(read(0x1b1,status))value=intelPackageTemp(target,status);
                else{reset();delay=15000;}
            }else delay=15000;
            temp.store(value,std::memory_order_relaxed);tick.store(GetTickCount64(),std::memory_order_release);
            if(WaitForSingleObject(stop,delay)!=WAIT_TIMEOUT)break;
        }
        reset();
    }
public:
    void start(bool singleSocketIntel){
        if(!singleSocketIntel||!intelDts()||stop)return;
        stop=CreateEventW(nullptr,TRUE,FALSE,nullptr);if(stop)worker=std::thread([this]{run();});
    }
    float sample(uint64_t now)const{
        auto at=tick.load(std::memory_order_acquire);
        return at&&now>=at&&now-at<=2500?temp.load(std::memory_order_relaxed):-1;
    }
    ~PawnPackageSensor(){if(stop){SetEvent(stop);if(worker.joinable())worker.join();CloseHandle(stop);}}
};
}