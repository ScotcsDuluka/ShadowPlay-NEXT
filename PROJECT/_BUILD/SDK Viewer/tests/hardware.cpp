#include <windows.h>
#include "../include/next_sensor_provider.h"
#include <cstdio>
#include <cmath>
int wmain(int argc,wchar_t** argv){
    if(argc!=2)return 1;
    auto lib=LoadLibraryExW(argv[1],nullptr,LOAD_LIBRARY_SEARCH_SYSTEM32);
    if(!lib)return 2;
    auto read=reinterpret_cast<DulukaReadCpuV1Fn>(GetProcAddress(lib,"DulukaReadCpuV1"));
    auto status=reinterpret_cast<int(__cdecl*)()>(GetProcAddress(lib,"NextPawnStatusV1"));
    DulukaCpuValuesV1 v{};
    if(!read||!status||read(nullptr,sizeof v)||read(&v,0))return 3;
    int state=status();
    if(state< -1||state>2)return 4;
    read(&v,sizeof v);Sleep(550);
    int ok=read(&v,sizeof v);
    printf("PawnIO %d available %d temperature %.1f package W %.3f\n",state,ok,v.tempC,v.packageW);
    if(!std::isfinite(v.tempC)||v.tempC>160||!std::isfinite(v.packageW)||v.packageW>5000)return 5;
    if(!ok && (v.tempC!=-1||v.packageW!=-1||v.coreV!=-1||v.fanRpm!=-1))return 6;
    return FreeLibrary(lib)?0:7;
}