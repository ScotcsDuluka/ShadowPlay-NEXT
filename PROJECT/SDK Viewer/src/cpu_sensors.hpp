#pragma once
#include "../include/next_cpu.hpp"
#include "../include/next_sensor_provider.h"
#include <wbemidl.h>
#include <wrl/client.h>
#include <tlhelp32.h>
#include <mutex>
#include <thread>
#include <string>
#pragma comment(lib,"ole32.lib")
#pragma comment(lib,"oleaut32.lib")
#pragma comment(lib,"wbemuuid.lib")

namespace viewer {
using next_stats::CpuSensors;
inline void cleanSensors(CpuSensors& s){
    auto check=[](float& v,float cap){if(!std::isfinite(v)||v<0||v>cap)v=-1;};
    check(s.tempC,160);check(s.packageW,5000);check(s.coreV,3);check(s.fanRpm,60000);
    if(s.coreV==0)s.coreV=-1;
}
inline bool usable(CpuSensors& s,uint64_t now){
    cleanSensors(s);
    return s.version==1 && s.tick && now>=s.tick && now-s.tick<=2500 &&
        (s.tempC>=0 || s.packageW>=0 || s.coreV>=0 || s.fanRpm>=0);
}
inline void acceptSensor(CpuSensors& s,const std::wstring& id,const std::wstring& type,
                         const std::wstring& label,float v){
    auto is=[&](const wchar_t* name){return !_wcsicmp(label.c_str(),name);};
    // A board fan has to be explicitly identified as CPU. Do not substitute Fan #1.
    if(type==L"Fan" && (is(L"CPU Fan") || is(L"CPU_FAN") || is(L"CPU Fan #1"))){
        s.fanRpm=v;return;
    }
    if(id.find(L"/intelcpu/0/")!=0 && id.find(L"/amdcpu/0/")!=0 && id.find(L"/cpu/0/")!=0)return;
    if(type==L"Temperature" && (is(L"CPU Package") || is(L"Core (Tctl/Tdie)") ||
       is(L"CPU (Tctl/Tdie)") || is(L"Core (Tdie)")))s.tempC=v;
    if(type==L"Power" && (is(L"CPU Package") || is(L"Package")))s.packageW=v;
    if(type==L"Voltage" && (is(L"CPU Core") || is(L"CPU VCore") || is(L"CPU Core Voltage")))s.coreV=v;
}
class OptionalSensors {
    using Sensor=Microsoft::WRL::ComPtr<IWbemClassObject>;
    struct StringArg {
        BSTR text;
        explicit StringArg(const wchar_t* s):text(SysAllocString(s)){}
        ~StringArg(){SysFreeString(text);}
    };
    static std::wstring field(IWbemClassObject* row,const wchar_t* key){
        VARIANT v{};std::wstring s;
        if(SUCCEEDED(row->Get(key,0,&v,nullptr,nullptr)) && v.vt==VT_BSTR && v.bstrVal)s=v.bstrVal;
        VariantClear(&v);return s;
    }
public:
    static bool query(unsigned provider,CpuSensors& out){
        using Microsoft::WRL::ComPtr;
        ComPtr<IWbemLocator> loc;
        ComPtr<IWbemServices> svc;
        ComPtr<IEnumWbemClassObject> rows;
        if(FAILED(CoCreateInstance(CLSID_WbemLocator,nullptr,CLSCTX_INPROC_SERVER,IID_PPV_ARGS(&loc))))return false;
        StringArg ns(provider==1?L"ROOT\\LibreHardwareMonitor":L"ROOT\\OpenHardwareMonitor");
        if(FAILED(loc->ConnectServer(ns.text,nullptr,nullptr,nullptr,WBEM_FLAG_CONNECT_USE_MAX_WAIT,
                                     nullptr,nullptr,&svc)))return false;
        if(FAILED(CoSetProxyBlanket(svc.Get(),RPC_C_AUTHN_WINNT,RPC_C_AUTHZ_NONE,nullptr,
            RPC_C_AUTHN_LEVEL_CALL,RPC_C_IMP_LEVEL_IMPERSONATE,nullptr,EOAC_NONE)))return false;
        StringArg lang(L"WQL"), sql(L"SELECT Identifier, Name, SensorType, Value FROM Sensor WHERE "
            L"SensorType='Temperature' OR SensorType='Power' OR SensorType='Voltage' OR SensorType='Fan'");
        if(FAILED(svc->ExecQuery(lang.text,sql.text,WBEM_FLAG_RETURN_IMMEDIATELY|WBEM_FLAG_FORWARD_ONLY,
                                 nullptr,&rows)))return false;
        const auto start=GetTickCount64();
        for(unsigned i=0;i<512 && GetTickCount64()-start<750;i++){
            Sensor row;ULONG n=0;
            if(rows->Next(100,1,row.GetAddressOf(),&n)!=WBEM_S_NO_ERROR || !n)break;
            VARIANT value{};
            if(SUCCEEDED(row->Get(L"Value",0,&value,nullptr,nullptr)) &&
               (value.vt==VT_R4 || value.vt==VT_R8))
                acceptSensor(out,field(row.Get(),L"Identifier"),field(row.Get(),L"SensorType"),
                             field(row.Get(),L"Name"),value.vt==VT_R4?value.fltVal:float(value.dblVal));
            VariantClear(&value);
        }
        out.tick=start;
        return usable(out,GetTickCount64());
    }
    static unsigned detect(){
        HANDLE h=CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS,0);
        if(h==INVALID_HANDLE_VALUE)return 0;
        PROCESSENTRY32W e{};e.dwSize=sizeof e;
        unsigned provider=0;
        if(Process32FirstW(h,&e))do{
            if(!_wcsicmp(e.szExeFile,L"LibreHardwareMonitor.exe")){provider=1;break;}
            if(!_wcsicmp(e.szExeFile,L"OpenHardwareMonitor.exe"))provider=2;
        }while(Process32NextW(h,&e));
        CloseHandle(h);
        return provider;
    }
private:
    HANDLE stop=nullptr;
    std::mutex mutex;
    CpuSensors cached{};
    unsigned active=0;
    std::thread worker;
    HMODULE plugin=nullptr;
    DulukaReadCpuV1Fn readPlugin=nullptr;
    void run(){
        if(readPlugin){
            do{
                DulukaCpuValuesV1 v{-1,-1,-1,-1};
                CpuSensors s{};
                s.tick=GetTickCount64();
                if(readPlugin(&v,sizeof v)==1){
                    s.tempC=v.tempC;s.packageW=v.packageW;s.coreV=v.coreV;s.fanRpm=v.fanRpm;
                    if(usable(s,GetTickCount64())){
                        std::lock_guard<std::mutex> guard(mutex);cached=s;active=5;
                    }
                }
            }while(WaitForSingleObject(stop,1000)==WAIT_TIMEOUT);
            return;
        }
        // No COM or WMI work on the sampling or UI thread. Stay idle without a provider.
        bool initialized=false;
        while(WaitForSingleObject(stop,0)==WAIT_TIMEOUT){
            unsigned provider=detect();
            if(provider && !initialized) initialized=SUCCEEDED(CoInitializeEx(nullptr,COINIT_MULTITHREADED));
            if(provider && initialized){
                for(int i=0;i<15;i++){
                    CpuSensors s{};
                    if(!query(provider,s))break;
                    {std::lock_guard<std::mutex> guard(mutex);cached=s;active=provider;}
                    if(WaitForSingleObject(stop,1000)!=WAIT_TIMEOUT)break;
                }
            }else if(WaitForSingleObject(stop,15000)!=WAIT_TIMEOUT)break;
            if(provider && WaitForSingleObject(stop,1000)!=WAIT_TIMEOUT)break;
        }
        if(initialized)CoUninitialize();
    }
public:
    explicit OptionalSensors(const wchar_t* path,bool wmi){
        // Default: only connect to WMI when a supported monitor is running.
        // Retain --wmi for existing launchers.
        (void)wmi;
        stop=CreateEventW(nullptr,TRUE,FALSE,nullptr);
        if(path){
            plugin=LoadLibraryExW(path,nullptr,LOAD_LIBRARY_SEARCH_DLL_LOAD_DIR|LOAD_LIBRARY_SEARCH_SYSTEM32);
            if(!plugin)return;
            readPlugin=reinterpret_cast<DulukaReadCpuV1Fn>(GetProcAddress(plugin,"DulukaReadCpuV1"));
            if(!readPlugin)return;
        }
        if(stop)worker=std::thread([this]{run();});}
    ~OptionalSensors(){if(stop){SetEvent(stop);if(worker.joinable())worker.join();CloseHandle(stop);}if(plugin)FreeLibrary(plugin);}
    bool loaded()const{return readPlugin!=nullptr && stop!=nullptr;}
    unsigned get(CpuSensors& out){
        std::lock_guard<std::mutex> guard(mutex);
        out=cached;return active;
    }
};
}
