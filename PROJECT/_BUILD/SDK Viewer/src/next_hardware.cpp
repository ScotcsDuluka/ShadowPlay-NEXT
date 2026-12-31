#include "cpu_sensors.hpp"
#include "package_meter.hpp"
#pragma comment(lib,"advapi32.lib")
#ifdef _M_IX86
#pragma comment(linker,"/export:DulukaReadCpuV1=_DulukaReadCpuV1")
#pragma comment(linker,"/export:NextPawnStatusV1=_NextPawnStatusV1")
#endif

// Query-only. No service creation, start, device access or module loading.
extern "C" __declspec(dllexport) int __cdecl NextPawnStatusV1(){
    auto scm=OpenSCManagerW(nullptr,nullptr,SC_MANAGER_CONNECT);
    if(!scm)return -1;
    auto svc=OpenServiceW(scm,L"PawnIO",SERVICE_QUERY_STATUS);
    int result=-1;
    if(!svc){
        if(GetLastError()==ERROR_SERVICE_DOES_NOT_EXIST)result=0;
    }else{
        SERVICE_STATUS status{};
        if(QueryServiceStatus(svc,&status))result=status.dwCurrentState==SERVICE_RUNNING?2:1;
        CloseServiceHandle(svc);
    }
    CloseServiceHandle(scm);
    return result;
}

extern "C" __declspec(dllexport) int __cdecl DulukaReadCpuV1(DulukaCpuValuesV1* out,uint32_t bytes){
    if(!out || bytes!=sizeof(*out))return 0;
    *out={-1,-1,-1,-1};
    try{
        static std::mutex gate;
        std::lock_guard<std::mutex> lock(gate);
        static viewer::PackageMeter meter;
        static ULONGLONG nextProbe=0;
        static unsigned provider=0;
        const auto now=GetTickCount64();
        if(now>=nextProbe){
            provider=viewer::OptionalSensors::detect();
            nextProbe=now+15000;
        }
        next_stats::CpuSensors values{};
        if(provider){
            const auto hr=CoInitializeEx(nullptr,COINIT_MULTITHREADED);
            struct ComScope{HRESULT hr;~ComScope(){if(SUCCEEDED(hr))CoUninitialize();}} scope{hr};
            if((SUCCEEDED(hr)||hr==RPC_E_CHANGED_MODE) &&
               viewer::OptionalSensors::query(provider,values) &&
               viewer::usable(values,GetTickCount64()))
                *out={values.tempC,values.packageW,values.coreV,values.fanRpm};
        }
        const auto watts=meter.sample();
        if(out->packageW<0)out->packageW=watts;
        return out->tempC>=0 || out->packageW>=0 || out->coreV>=0 || out->fanRpm>=0;
    }catch(...){*out={-1,-1,-1,-1};return 0;}
}