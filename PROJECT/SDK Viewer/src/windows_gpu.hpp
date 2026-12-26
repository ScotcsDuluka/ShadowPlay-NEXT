#pragma once
#include <dxgi1_2.h>
#include <d3dkmthk.h>
#pragma comment(lib,"gdi32.lib")
#include <pdh.h>
#include <pdhmsg.h>
#include <map>
#include <string>
#include <vector>
#include <cwchar>
#pragma comment(lib,"dxgi.lib")
#pragma comment(lib,"pdh.lib")

namespace viewer {
// Match DXGI adapters to Windows GPU counters by LUID, never by display order or model name.
class WindowsGpu {
    PDH_HQUERY query=nullptr;
    PDH_HCOUNTER busy=nullptr, dedicated=nullptr, shared=nullptr, performance=nullptr;
    struct Device {
        D3DKMT_OPENADAPTERFROMLUID open{};
        explicit Device(LUID id){
            open.AdapterLuid=id;
            if(D3DKMTOpenAdapterFromLuid(&open)!=0)open.hAdapter=0;
        }
        ~Device(){
            if(open.hAdapter){
                D3DKMT_CLOSEADAPTER close{open.hAdapter};
                D3DKMTCloseAdapter(&close);
            }
        }
        template<class T> bool get(KMTQUERYADAPTERINFOTYPE type,T& value){
            D3DKMT_QUERYADAPTERINFO q{};
            q.hAdapter=open.hAdapter;q.Type=type;
            q.pPrivateDriverData=&value;q.PrivateDriverDataSize=sizeof(T);
            return open.hAdapter && D3DKMTQueryAdapterInfo(&q)==0;
        }
    };
    bool renderAdapter(const DXGI_ADAPTER_DESC1& d){
        for(const auto& prev:adapters)
            if(prev.AdapterLuid.HighPart==d.AdapterLuid.HighPart && prev.AdapterLuid.LowPart==d.AdapterLuid.LowPart)return false;
        Device dev(d.AdapterLuid);
        D3DKMT_ADAPTERTYPE type{};
        return !dev.get(KMTQAITYPE_ADAPTERTYPE,type) ||
            (type.RenderSupported && !type.SoftwareDevice && !type.IndirectDisplayDevice);
    }
    std::vector<DXGI_ADAPTER_DESC1> adapters;
    bool started=false;
    void start() {
        started=true;
        IDXGIFactory1* factory=nullptr;
        if(FAILED(CreateDXGIFactory1(IID_PPV_ARGS(&factory))))return;
        for(UINT i=0;i<64;++i){
            IDXGIAdapter1* dev=nullptr;
            if(FAILED(factory->EnumAdapters1(i,&dev)))break;
            DXGI_ADAPTER_DESC1 d{};
            if(SUCCEEDED(dev->GetDesc1(&d)) && !(d.Flags&(DXGI_ADAPTER_FLAG_SOFTWARE|DXGI_ADAPTER_FLAG_REMOTE))
               
               && (d.DedicatedVideoMemory || d.SharedSystemMemory) && renderAdapter(d))
                adapters.push_back(d);
            dev->Release();
        }
        factory->Release();
        if(PdhOpenQueryW(nullptr,0,&query)!=ERROR_SUCCESS)return;
        PdhAddEnglishCounterW(query,L"\\Processor Information(_Total)\\% Processor Performance",0,&performance);
        if(adapters.empty())return;
        PdhAddEnglishCounterW(query,L"\\GPU Engine(*)\\Utilization Percentage",0,&busy);
        PdhAddEnglishCounterW(query,L"\\GPU Adapter Memory(*)\\Dedicated Usage",0,&dedicated);
        PdhAddEnglishCounterW(query,L"\\GPU Adapter Memory(*)\\Shared Usage",0,&shared);
    }
    template<class F> static void each(PDH_HCOUNTER counter,F consume){
        if(!counter)return;
        DWORD bytes=0,count=0;
        constexpr DWORD format=PDH_FMT_DOUBLE|PDH_FMT_NOCAP100;
        if(PdhGetFormattedCounterArrayW(counter,format,&bytes,&count,nullptr)!=PDH_MORE_DATA
           || !bytes || bytes>8*1024*1024)return;
        std::vector<uint64_t> storage((bytes+7)/8);
        auto values=reinterpret_cast<PDH_FMT_COUNTERVALUE_ITEM_W*>(storage.data());
        if(PdhGetFormattedCounterArrayW(counter,format,&bytes,&count,values)!=ERROR_SUCCESS)return;
        for(DWORD i=0;i<count;i++){
            auto& v=values[i];
            if(v.szName && v.FmtValue.CStatus<=1 && std::isfinite(v.FmtValue.doubleValue) && v.FmtValue.doubleValue>=0)
                consume(v.szName,v.FmtValue.doubleValue);
        }
    }
public:
    ~WindowsGpu(){if(query) PdhCloseQuery(query);}
    template<class T,class Vendor> void collect(T& s,Vendor& vendor){
        if(!started)start();
        const bool ok=query && PdhCollectQueryData(query)==ERROR_SUCCESS;
        PDH_FMT_COUNTERVALUE perf{};
        if(ok && performance && s.mhz>0 &&
           PdhGetFormattedCounterValue(performance,PDH_FMT_DOUBLE|PDH_FMT_NOCAP100,nullptr,&perf)==ERROR_SUCCESS &&
           perf.CStatus<=1 && perf.doubleValue>0 && perf.doubleValue<1000)
            s.mhz=float(s.mhz*perf.doubleValue/100.);
        else s.mhz=-1;
        for(const auto& d:adapters){
            if(s.count>=8)break;
            auto& g=s.gpu[s.count++];
            WideCharToMultiByte(CP_UTF8,0,d.Description,-1,g.name,int(sizeof g.name),nullptr,nullptr);
            Device device(d.AdapterLuid);
            // DXGI_ADAPTER_DESC1 caps memory on x86. Query the full WDDM segment.
            D3DKMT_SEGMENTSIZEINFO seg{};
            if(device.get(KMTQAITYPE_GETSEGMENTSIZE,seg)){
                if(seg.DedicatedVideoMemorySize)g.totalMiB=float(seg.DedicatedVideoMemorySize/1048576.);
                if(seg.SharedSystemMemorySize)g.sharedTotalMiB=float(seg.SharedSystemMemorySize/1048576.);
            }else if(sizeof(SIZE_T)==8){
                if(d.DedicatedVideoMemory)g.totalMiB=float(d.DedicatedVideoMemory/1048576.);
                if(d.SharedSystemMemory)g.sharedTotalMiB=float(d.SharedSystemMemory/1048576.);
            }
            D3DKMT_ADAPTER_PERFDATA perfData{};
            if(device.get(KMTQAITYPE_ADAPTERPERFDATA,perfData)){
                if(perfData.Temperature>0 && perfData.Temperature<2000)g.temp=perfData.Temperature/10.f;
                if(perfData.MemoryFrequency && perfData.MemoryFrequency<100000000000ULL)
                    g.memoryClock=float(perfData.MemoryFrequency/1e6);
                // Power here is tenths of a percentage. Never display it as watts.
            }
            D3DKMT_NODE_PERFDATA node{};
            if(device.get(KMTQAITYPE_NODEPERFDATA,node) && node.Frequency && node.Frequency<100000000000ULL)
                g.clock=float(node.Frequency/1e6);
            D3DKMT_ADAPTERADDRESS pci{};
            const bool nv=d.VendorId==0x10de && device.get(KMTQAITYPE_ADAPTERADDRESS,pci);
            if(!ok){if(nv)vendor.collect(g,pci);continue;}
            wchar_t id[48];
            swprintf_s(id,L"luid_0x%08X_0x%08X_phys_",unsigned(d.AdapterLuid.HighPart),unsigned(d.AdapterLuid.LowPart));
            std::map<std::wstring,double> engines;
            each(busy,[&](const wchar_t* name,double v){
                const auto p=std::wcsstr(name,id);
                if(!p)return;
                const auto end=std::wcsstr(p,L"_engtype_");
                if(end)engines[std::wstring(p,end)]+=v;
            });
            // Busiest aggregate engine, not the sum of independent engines.
            for(const auto& item:engines)g.usage=std::max(g.usage,float(std::min(item.second,100.)));
            each(shared,[&](const wchar_t* name,double v){
                if(std::wcsstr(name,id))g.sharedUsedMiB=std::max(0.f,g.sharedUsedMiB)+float(v/1048576.);
            });
            each(dedicated,[&](const wchar_t* name,double v){
                if(std::wcsstr(name,id))g.usedMiB=std::max(0.f,g.usedMiB)+float(v/1048576.);
            });
            if(nv)vendor.collect(g,pci);
        }
    }
};
}
