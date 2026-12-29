#pragma once
#include <windows.h>
#include <cmath>
#include <algorithm>
#include <cstddef>
#include <cstring>
namespace viewer {
// Read-only prefix of https://www.alcpu.com/CoreTemp/developers.html
struct CoreTempData {
    DWORD load[256],limit[128],cores,sockets;
    float temp[256],vid,speed,bus,multiplier;
    char model[100];
    BYTE fahrenheit,delta,tdp,power;
    DWORD version;
};
static_assert(offsetof(CoreTempData,temp)==1544 && sizeof(CoreTempData)==2692);
inline float coreMax(const CoreTempData& d){
    if(d.version<2 || !d.cores || d.cores>256 || d.sockets!=1 ||
       d.fahrenheit>1 || d.delta>1 || (d.fahrenheit && d.delta))return -1;
    if(d.delta && (!d.limit[0] || d.limit[0]>160))return -1;
    float hottest=-1;
    for(DWORD i=0;i<d.cores;i++){
        float c=d.temp[i];
        if(!std::isfinite(c) || c<0)return -1;
        if(d.delta)c=float(d.limit[0])-c;
        if(d.fahrenheit)c=(c-32.f)/1.8f;
        if(c<=0 || c>160)return -1;
        hottest=(std::max)(hottest,c);
    }
    return hottest;
}
class CoreTempReader {
    ULONGLONG retry=0;
public:
    float read(ULONGLONG now,const wchar_t* name=L"CoreTempMappingObjectEx"){
        if(now<retry)return -1;
        HANDLE h=OpenFileMappingW(FILE_MAP_READ,FALSE,name);
        if(!h){retry=now+5000;return -1;}
        const void* view=MapViewOfFile(h,FILE_MAP_READ,0,0,sizeof(CoreTempData));
        CoreTempData snapshot{};
        if(view){
            std::memcpy(&snapshot,view,sizeof(snapshot));
            UnmapViewOfFile(view);
        }
        CloseHandle(h); // Do not extend the producer lifetime between samples.
        return coreMax(snapshot);
    }
};
}