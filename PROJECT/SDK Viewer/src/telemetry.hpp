#pragma once
#include "../include/next_reader.hpp"
#include <vector>
#include <cstdio>
#include <powrprof.h>
#include "windows_gpu.hpp"
#include "cpu_metrics.hpp"
#pragma comment(lib,"PowrProf.lib")
namespace viewer {
using namespace next_stats;
class Nvidia {
    HMODULE lib;
    struct Util { unsigned gpu, memory; };
    struct MemoryV2 {
        unsigned version, padding;
        uint64_t total, reserved, free, used;
    };
    static_assert(sizeof(MemoryV2)==40);
    template<class... Args> bool call(const char* name,Args... args) const {
        if(!lib) return false;
        auto fn=reinterpret_cast<int(*)(Args...)>(GetProcAddress(lib,name));
        return fn && fn(args...)==0;
    }
    bool initialized;
public:
    explicit Nvidia(bool enabled):lib(enabled?LoadLibraryExW(L"nvml.dll",nullptr,LOAD_LIBRARY_SEARCH_SYSTEM32):nullptr),
        initialized(call("nvmlInit_v2")){}
    ~Nvidia(){ if(initialized) call("nvmlShutdown"); if(lib) FreeLibrary(lib); }
    void collect(GPU& g,const D3DKMT_ADAPTERADDRESS& pci) const {
        if(!initialized || pci.BusNumber>255 || pci.DeviceNumber>31 || pci.FunctionNumber>7)return;
        char id[32];
        sprintf_s(id,"0000:%02X:%02X.%X",pci.BusNumber,pci.DeviceNumber,pci.FunctionNumber);
        void* d=nullptr;
        if(!call("nvmlDeviceGetHandleByPciBusId_v2",static_cast<const char*>(id),&d))return;
        unsigned value=0;
        Util util{};
        MemoryV2 mem{};
        mem.version=sizeof(mem)|(2u<<24);
        if(call("nvmlDeviceGetUtilizationRates",d,&util)) g.usage=float(util.gpu);
        if(call("nvmlDeviceGetTemperature",d,0u,&value)) g.temp=float(value);
        if(call("nvmlDeviceGetClockInfo",d,0u,&value)) g.clock=float(value);
        if(call("nvmlDeviceGetClockInfo",d,2u,&value)) g.memoryClock=float(value);
        if(call("nvmlDeviceGetPowerUsage",d,&value)) g.watts=value/1000.f;
        if(call("nvmlDeviceGetFanSpeed",d,&value)) g.fanPercent=float(value);
        if(call("nvmlDeviceGetMemoryInfo_v2",d,&mem) && mem.used<=mem.total && mem.total){
            g.usedMiB=float(mem.used/1048576.);
            g.totalMiB=float(mem.total/1048576.);
        }
    }
};
class Sampler {
    detail::GameChannel game;
    detail::GamePacket last{};
    Nvidia cards;
    WindowsGpu windows;
    CpuMetrics cpuMetrics;
    CpuOutput cpuOutput;
    uint64_t previousTotal=0, previousIdle=0;
    static uint64_t ticks(FILETIME t){ return (uint64_t(t.dwHighDateTime)<<32)|t.dwLowDateTime; }
public:
    CpuSnapshot cpu{};
    bool loaded()const{return cpuMetrics.loaded();}
    explicit Sampler(bool enableNvml=true,const wchar_t* path=nullptr,bool wmi=false):cards(enableNvml),cpuMetrics(path,wmi){}
    Snapshot sample(){
        Snapshot s;
        FILETIME idle,kernel,user;
        if(GetSystemTimes(&idle,&kernel,&user)){
            auto total=ticks(kernel)+ticks(user), free=ticks(idle);
            if(previousTotal && total>previousTotal && free>=previousIdle && free-previousIdle<=total-previousTotal)
                s.cpu=float(100.*(1.-double(free-previousIdle)/double(total-previousTotal)));
            previousTotal=total;previousIdle=free;
        }
        MEMORYSTATUSEX mem{};
        mem.dwLength=sizeof mem;
        if(GlobalMemoryStatusEx(&mem)){
            s.totalMiB=float(mem.ullTotalPhys/1048576.);
            s.usedMiB=float((mem.ullTotalPhys-mem.ullAvailPhys)/1048576.);
        }
        struct Power { ULONG number,maxMHz,currentMHz,limit,maxIdle,idle; };
        SYSTEM_INFO info{};
        GetSystemInfo(&info);
        std::vector<Power> clocks(info.dwNumberOfProcessors);
        if(!clocks.empty() && !CallNtPowerInformation(ProcessorInformation,nullptr,0,clocks.data(),ULONG(clocks.size()*sizeof(Power)))){
            if(clocks.front().maxMHz) s.mhz=float(clocks.front().maxMHz);
        }

        cpu=cpuMetrics.sample(GetTickCount64(),s.mhz);
        cpuOutput.write(cpu);
        windows.collect(s,cards);
        game.read(last);
        s.tick=GetTickCount64();
        if(detail::fresh(last,s.tick)){
            s.game=last;
            auto& label=s.game.data.label;
            label[sizeof label-1]=0;
            for(auto& c:label) if(c && (c<32 || c>126)) c='?';
        }
        return s;
    }
};
class Output : public detail::Channel<Snapshot> {
public:
    Output():Channel(L"Local\\Duluka.NEXT.Stats.1.lock",L"Local\\Duluka.NEXT.Stats.1"){}
};
}
