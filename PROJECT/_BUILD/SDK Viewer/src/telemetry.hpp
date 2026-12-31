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
    // Bound to this NVML module only. Missing exports leave individual metrics unavailable.
    template<class... Args> struct Api {
        using Fn=int(__cdecl*)(Args...);
        Fn fn;
        Api(HMODULE module,const char* name)
            :fn(module?reinterpret_cast<Fn>(GetProcAddress(module,name)):nullptr){}
        bool operator()(Args... args) const {return fn && fn(args...)==0;}
    };
    Api<> init{lib,"nvmlInit_v2"},shutdown{lib,"nvmlShutdown"};
    Api<const char*,void**> byPci{lib,"nvmlDeviceGetHandleByPciBusId_v2"};
    Api<void*,unsigned*> power{lib,"nvmlDeviceGetPowerUsage"},fan{lib,"nvmlDeviceGetFanSpeed"};
    Api<void*,unsigned,unsigned*> temperature{lib,"nvmlDeviceGetTemperature"},clockInfo{lib,"nvmlDeviceGetClockInfo"};
    Api<void*,Util*> utilization{lib,"nvmlDeviceGetUtilizationRates"};
    Api<void*,MemoryV2*> memoryInfo{lib,"nvmlDeviceGetMemoryInfo_v2"};
    bool initialized;
    struct Entry { unsigned address=0; void* handle=nullptr; };
    Entry devices[8]{};
public:
    explicit Nvidia(bool enabled):lib(enabled?LoadLibraryExW(L"nvml.dll",nullptr,LOAD_LIBRARY_SEARCH_SYSTEM32):nullptr),
        initialized(init()){}
    ~Nvidia(){ if(initialized) shutdown(); if(lib) FreeLibrary(lib); }
    void collect(GPU& g,const D3DKMT_ADAPTERADDRESS& pci) {
        if(!initialized || pci.BusNumber>255 || pci.DeviceNumber>31 || pci.FunctionNumber>7)return;
        const unsigned address=(pci.BusNumber<<8)|(pci.DeviceNumber<<3)|pci.FunctionNumber;
        Entry* slot=nullptr;
        for(auto& e:devices){
            if(e.handle && e.address==address){slot=&e;break;}
            if(!e.handle && !slot)slot=&e;
        }
        if(!slot)return;
        if(!slot->handle){
            char id[32];
            sprintf_s(id,"0000:%02X:%02X.%X",pci.BusNumber,pci.DeviceNumber,pci.FunctionNumber);
            void* found=nullptr;
            if(!byPci(id,&found) || !found)return;
            *slot={address,found};
        }
        void* d=slot->handle;
        unsigned value=0;
        Util util{};
        MemoryV2 mem{};
        mem.version=sizeof(mem)|(2u<<24);
        if(utilization(d,&util)) g.usage=float(util.gpu);
        if(temperature(d,0u,&value)) g.temp=float(value);
        if(clockInfo(d,0u,&value)) g.clock=float(value);
        if(clockInfo(d,2u,&value)) g.memoryClock=float(value);

        // Read board power once per device per sample. Never carry watts across samples.
        unsigned milliwatts=0;
        if(power(d,&milliwatts))g.watts=milliwatts/1000.f;
        if(fan(d,&value)) g.fanPercent=float(value);
        if(memoryInfo(d,&mem) && mem.used<=mem.total && mem.total){
            g.usedMiB=float(mem.used/1048576.);
            g.totalMiB=float(mem.total/1048576.);
        }
        // Retry PCI resolution after loss of the device or driver.
        if(g.usage<0 && g.watts<0 && g.clock<0 && g.usedMiB<0)slot->handle=nullptr;
    }
};
class Sampler {
    detail::GameChannel game;
    detail::GamePacket last{};
    Nvidia cards;
    WindowsGpu windows;
    CpuMetrics cpuMetrics;
    CpuOutput cpuOutput;
    struct Power { ULONG number,maxMHz,currentMHz,limit,maxIdle,idle; };
    std::vector<Power> clocks;
    uint64_t previousTotal=0, previousIdle=0;
    static uint64_t ticks(FILETIME t){ return (uint64_t(t.dwHighDateTime)<<32)|t.dwLowDateTime; }
public:
    CpuSnapshot cpu{};
    bool hottestCore()const{return cpuMetrics.hottestCore;}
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

        SYSTEM_INFO info{};
        GetSystemInfo(&info);
        clocks.resize(info.dwNumberOfProcessors);
        if(!clocks.empty() && !CallNtPowerInformation(ProcessorInformation,nullptr,0,clocks.data(),ULONG(clocks.size()*sizeof(Power)))){
            if(clocks.front().maxMHz) s.mhz=float(clocks.front().maxMHz);
        }

        const float nominal=s.mhz;
        cpu=cpuMetrics.sample(GetTickCount64(),nominal,s.mhz);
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
