#pragma once
#ifndef NOMINMAX
#define NOMINMAX
#endif
#include <windows.h>
#include <algorithm>
#include <array>
#include <cmath>
#include <cstdint>
#include <cstring>

// Header-only SDK. One publisher per interactive session. All times are milliseconds.
namespace next_stats {
struct Metrics {
    float fps=-1, low1=-1, frameMs=-1, renderMs=-1, minFps=-1, maxFps=-1;
    float custom=-1;
    char label[28]{};
};
namespace detail {
struct GamePacket {
    uint64_t tick=0;
    uint32_t version=1, pid=0;
    Metrics data{};
};
static_assert(sizeof(GamePacket)==72);
template<class T> class Channel {
    HANDLE guard=nullptr, mapping=nullptr;
    void* view=nullptr;
    bool lock() {
        if (!view) return false;
        DWORD w=WaitForSingleObject(guard,0);
        return w==WAIT_OBJECT_0 || w==WAIT_ABANDONED;
    }
public:
    Channel(const wchar_t* lockName,const wchar_t* mapName) {
        guard=CreateMutexW(nullptr,FALSE,lockName);
        if (guard) mapping=CreateFileMappingW(INVALID_HANDLE_VALUE,nullptr,PAGE_READWRITE,0,sizeof(T),mapName);
        if (mapping) view=MapViewOfFile(mapping,FILE_MAP_WRITE,0,0,sizeof(T));
    }
    Channel(const Channel&)=delete;
    Channel& operator=(const Channel&)=delete;
    ~Channel(){
        if(view) UnmapViewOfFile(view);
        if(mapping) CloseHandle(mapping);
        if(guard) CloseHandle(guard);
    }
    bool ready() const {return view!=nullptr;}
    bool read(T& out){
        if (!lock()) return false;
        std::memcpy(&out,view,sizeof(T));
        ReleaseMutex(guard);
        return true;
    }
    bool write(const T& in){
        if (!lock()) return false;
        std::memcpy(view,&in,sizeof(T));
        ReleaseMutex(guard);
        return true;
    }
};
class GameChannel : public Channel<GamePacket> {
public:
    GameChannel():Channel(L"Local\\Duluka.NEXT.Game.1.lock",L"Local\\Duluka.NEXT.Game.1"){}
};
inline bool fresh(const GamePacket& sample,uint64_t now) {
    return sample.version==1 && sample.pid && sample.tick && now>=sample.tick && now-sample.tick<=2000;
}
}
class Publisher {
    detail::GameChannel channel;
    std::array<float,1024> intervals{};
    size_t count=0, cursor=0;
    uint64_t last=0;
public:
    explicit Publisher(uint32_t source=GetCurrentProcessId()):sourcePid(source){}
private:
    const uint32_t sourcePid;
public:
    bool publish(const Metrics& data) {
        detail::GamePacket packet{GetTickCount64(),1,sourcePid,data};
        packet.data.label[sizeof(packet.data.label)-1]=0;
        return channel.write(packet);
    }
    // Call once per presented frame on one thread. Publish at most four times/s.
    // 1% low is the reciprocal of the mean of the slowest 1% of recent intervals.
    void frame(float ms, float renderMs=-1) {
        if(!std::isfinite(ms) || ms<=0) return;
        const auto now=GetTickCount64();
        if(now-last>2000) count=cursor=0;
        intervals[cursor++%intervals.size()]=ms;
        count=std::min(count+1,intervals.size());
        if(last && now-last<250) return;
        last=now;
        auto sorted=intervals;
        std::sort(sorted.begin(),sorted.begin()+count);
        double sum=0, slow=0;
        const size_t n=(count+99)/100;
        for(size_t i=0;i<count;i++){
            sum+=sorted[i];
            if(i>=count-n) slow+=sorted[i];
        }
        Metrics m;
        m.fps=float(1000.*count/sum);
        m.frameMs=ms;
        m.renderMs=renderMs;
        m.minFps=1000.f/sorted[count-1];
        m.maxFps=1000.f/sorted[0];
        if(count>=100) m.low1=float(1000.*n/slow);
        publish(m);
    }
};
}
