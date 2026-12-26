#pragma once
#include "next_stats.hpp"
#include <cstddef>

// Separate channel keeps the 1128-byte Stats.1 contract usable by old readers.
namespace next_stats {
struct CpuThread {
    uint16_t group=0;
    uint8_t index=0, core=255; // group-relative, 255 unknown
    float busy=-1, mhz=-1;
};
struct CpuSnapshot {
    uint64_t tick=0;
    uint32_t version=1, cores=0, threads=0, sockets=0, l2KiB=0, l3KiB=0;
    float nominalMHz=-1, tempC=-1, packageW=-1, coreV=-1, fanRpm=-1;
    uint32_t provider=0, count=0, vendor=0;
    char name[96]{};
    CpuThread logical[128]{};
};
static_assert(sizeof(CpuThread)==12 && offsetof(CpuSnapshot,logical)==160 && sizeof(CpuSnapshot)==1696);
struct CpuSensors {
    uint64_t tick=0;
    uint32_t version=1, reserved=0;
    float tempC=-1, packageW=-1, coreV=-1, fanRpm=-1;
};
static_assert(sizeof(CpuSensors)==32);
inline float effectiveMHz(const CpuThread& t){
    return t.busy>=0 && t.busy<=100 && t.mhz>0 ? t.busy*t.mhz/100.f : -1.f;
}
inline float effectiveMHz(const CpuSnapshot& s){
    if(!s.count || s.count!=s.threads || s.count>128)return -1;
    float sum=0;
    for(unsigned i=0;i<s.count;i++){
        float v=effectiveMHz(s.logical[i]);
        if(v<0)return -1;
        sum+=v;
    }
    return sum/s.count;
}
// Mean sibling utilization and active clock, weighted by busy time.
// Only aggregate complete topology to avoid reporting partial cores.
inline unsigned coreRows(const CpuSnapshot& s,CpuThread (&rows)[128]){
    if(s.count!=s.threads || s.count>128)return 0;
    unsigned n=0, siblings[128]{};
    for(unsigned i=0;i<s.count;i++){
        const auto& t=s.logical[i];
        if(t.core==255)return 0;
        unsigned j=0;
        while(j<n && (rows[j].group!=t.group || rows[j].core!=t.core))++j;
        if(j==n){rows[n++]={t.group,0,t.core,0,0};}
        auto& r=rows[j];
        ++siblings[j];
        if(r.busy<0 || !(t.busy>=0 && t.busy<=100)){r.busy=-1;continue;}
        r.busy+=t.busy;
        if(t.busy>0 && r.mhz>=0)r.mhz=t.mhz>0?t.mhz*t.busy+r.mhz:-1;
    }
    for(unsigned i=0;i<n;i++){
        auto& r=rows[i];
        r.mhz=r.busy>0 && r.mhz>=0?r.mhz/r.busy:-1;
        if(r.busy>=0)r.busy/=siblings[i];
    }
    return n;
}
namespace detail {
class CpuInput : public Channel<CpuSensors> {
public:
    CpuInput():Channel(L"Local\\Duluka.NEXT.CpuInput.1.lock",L"Local\\Duluka.NEXT.CpuInput.1"){}
};
inline bool validCpu(const CpuSnapshot& s,uint64_t now){
    return s.version==1 && s.tick && s.tick<=now && now-s.tick<=1800 &&
           s.count<=128 && s.count<=s.threads && s.threads<=4096 && s.cores<=s.threads;
}
}
// One optional hardware provider per session. Publish actual measurements only.
class CpuPublisher {
    detail::CpuInput channel;
public:
    bool publish(CpuSensors s){
        s.tick=GetTickCount64();s.version=1;
        return channel.write(s);
    }
};
class CpuReader {
public:
    bool read(CpuSnapshot& out) const {
        out=CpuSnapshot{};
        HANDLE guard=OpenMutexW(SYNCHRONIZE|MUTEX_MODIFY_STATE,FALSE,L"Local\\Duluka.NEXT.Cpu.1.lock");
        if(!guard)return false;
        HANDLE map=OpenFileMappingW(FILE_MAP_READ,FALSE,L"Local\\Duluka.NEXT.Cpu.1");
        auto view=map?MapViewOfFile(map,FILE_MAP_READ,0,0,sizeof(out)):nullptr;
        bool ok=false;
        if(view){
            DWORD w=WaitForSingleObject(guard,0);
            if(w==WAIT_OBJECT_0 || w==WAIT_ABANDONED){
                if(w==WAIT_OBJECT_0){
                    CpuSnapshot copy;
                    std::memcpy(&copy,view,sizeof copy);
                    if(detail::validCpu(copy,GetTickCount64())){
                        copy.name[95]=0;out=copy;ok=true;
                    }
                }
                ReleaseMutex(guard);
            }
            UnmapViewOfFile(view);
        }
        if(map)CloseHandle(map);
        CloseHandle(guard);
        return ok;
    }
};
}
