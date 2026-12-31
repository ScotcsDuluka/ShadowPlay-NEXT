#pragma once
#include "next_stats.hpp"
#include <cstddef>
namespace next_stats {
struct GPU {
    char name[88]{};
    float sharedUsedMiB=-1, sharedTotalMiB=-1;
    float usage=-1, temp=-1, clock=-1, memoryClock=-1, watts=-1, fanPercent=-1, usedMiB=-1, totalMiB=-1;
};
struct Snapshot {
    uint64_t tick=0;
    uint32_t version=1, count=0;
    float cpu=-1, mhz=-1, usedMiB=-1, totalMiB=-1;
    detail::GamePacket game{};
    GPU gpu[8]{};
};
static_assert(sizeof(GPU)==128 && sizeof(Snapshot)==1128);
static_assert(offsetof(Snapshot,game)==32 && offsetof(Snapshot,gpu)==104 && offsetof(GPU,usage)==96);
class Reader {
    // Do not keep the mapping alive after the collector exits.
public:
    bool read(Snapshot& out) const {
        out=Snapshot{};
        HANDLE guard=OpenMutexW(SYNCHRONIZE|MUTEX_MODIFY_STATE,FALSE,L"Local\\Duluka.NEXT.Stats.1.lock");
        if(!guard)return false;
        HANDLE map=OpenFileMappingW(FILE_MAP_READ,FALSE,L"Local\\Duluka.NEXT.Stats.1");
        auto view=map?MapViewOfFile(map,FILE_MAP_READ,0,0,sizeof(Snapshot)):nullptr;
        Snapshot s;
        bool ok=false;
        if(view){
            DWORD w=WaitForSingleObject(guard,0);
            if(w==WAIT_OBJECT_0 || w==WAIT_ABANDONED){
                if(w==WAIT_OBJECT_0){std::memcpy(&s,view,sizeof s);ok=true;}
                ReleaseMutex(guard);
            }
            UnmapViewOfFile(view);
        }
        if(map)CloseHandle(map);
        CloseHandle(guard);
        const auto now=GetTickCount64();
        if(!ok || s.version!=1 || s.count>8 || !s.tick || now<s.tick || now-s.tick>1800)return false;
        if(!detail::fresh(s.game,now))s.game={};
        s.game.data.label[27]=0;
        for(auto& g:s.gpu)g.name[87]=0;
        out=s;
        return true;
    }
};
}