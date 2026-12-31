#pragma once
#include <dxgi1_2.h>
#include <d3dkmthk.h>
#pragma comment(lib,"gdi32.lib")
#include <pdh.h>
#include <pdhmsg.h>
#include <map>
#include <memory>
#include <string_view>
#include <string>
#include <vector>
#include <cwchar>
#pragma comment(lib,"dxgi.lib")
#pragma comment(lib,"pdh.lib")

namespace viewer {
// Match DXGI adapters to Windows GPU counters by LUID, never by display order or model name.
class WindowsGpu {
    PDH_HQUERY query=nullptr;
    PDH_HCOUNTER busy=nullptr, dedicated=nullptr, shared=nullptr;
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
    std::unique_ptr<Device> devices[8];
    bool renderAdapter(const DXGI_ADAPTER_DESC1& d){
        for(const auto& prev:adapters)
            if(prev.AdapterLuid.HighPart==d.AdapterLuid.HighPart && prev.AdapterLuid.LowPart==d.AdapterLuid.LowPart)return false;
        Device dev(d.AdapterLuid);
        D3DKMT_ADAPTERTYPE type{};
        return !dev.get(KMTQAITYPE_ADAPTERTYPE,type) ||
            (type.RenderSupported && !type.SoftwareDevice && !type.IndirectDisplayDevice);
    }
    std::vector<DXGI_ADAPTER_DESC1> adapters;
    wchar_t ids[8][48]{};
    std::vector<uint64_t> storage;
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
        if(adapters.size()>8)adapters.resize(8);
        for(size_t i=0;i<adapters.size();++i){
            const auto id=adapters[i].AdapterLuid;
            swprintf_s(ids[i],L"luid_0x%08X_0x%08X_phys_",unsigned(id.HighPart),unsigned(id.LowPart));
        }
        if(PdhOpenQueryW(nullptr,0,&query)!=ERROR_SUCCESS)return;
        if(adapters.empty())return;

        PdhAddEnglishCounterW(query,L"\\GPU Adapter Memory(*)\\Dedicated Usage",0,&dedicated);
        PdhAddEnglishCounterW(query,L"\\GPU Adapter Memory(*)\\Shared Usage",0,&shared);
    }
    template<class F> void each(PDH_HCOUNTER counter,F consume){
        if(!counter)return;
        DWORD bytes=0,count=0;
        constexpr DWORD format=PDH_FMT_DOUBLE|PDH_FMT_NOCAP100;
        if(PdhGetFormattedCounterArrayW(counter,format,&bytes,&count,nullptr)!=PDH_MORE_DATA
           || !bytes || bytes>8*1024*1024)return;
        storage.resize((bytes+7)/8);
        auto values=reinterpret_cast<PDH_FMT_COUNTERVALUE_ITEM_W*>(storage.data());
        if(PdhGetFormattedCounterArrayW(counter,format,&bytes,&count,values)!=ERROR_SUCCESS)return;
        for(DWORD i=0;i<count;i++){
            auto& v=values[i];
            if(!v.szName || v.FmtValue.CStatus>1 || !std::isfinite(v.FmtValue.doubleValue) || v.FmtValue.doubleValue<0)continue;
            const auto luid=std::wcsstr(v.szName,L"luid_");
            if(!luid)continue;
            for(size_t j=0;j<adapters.size();++j){
                if(!std::wcsstr(luid,ids[j]))continue;
                consume(j,luid,v.FmtValue.doubleValue);
                break;
            }
        }
    }
public:
    ~WindowsGpu(){if(query) PdhCloseQuery(query);}
    template<class T,class Vendor> void collect(T& s,Vendor& vendor){
        if(!started)start();
        bool needEngine=false;
        for(const auto& d:adapters){
            if(s.count>=8)break;
            auto& g=s.gpu[s.count++];
            WideCharToMultiByte(CP_UTF8,0,d.Description,-1,g.name,int(sizeof g.name),nullptr,nullptr);
            auto& handle=devices[s.count-1];
            if(!handle)handle=std::make_unique<Device>(d.AdapterLuid);
            auto& device=*handle;
            // DXGI_ADAPTER_DESC1 caps memory on x86. Query the full WDDM segment.
            D3DKMT_SEGMENTSIZEINFO seg{};
            const bool segment=device.get(KMTQAITYPE_GETSEGMENTSIZE,seg);
            if(segment){
                if(seg.DedicatedVideoMemorySize)g.totalMiB=float(seg.DedicatedVideoMemorySize/1048576.);
                if(seg.SharedSystemMemorySize)g.sharedTotalMiB=float(seg.SharedSystemMemorySize/1048576.);
            }else if(sizeof(SIZE_T)==8){
                if(d.DedicatedVideoMemory)g.totalMiB=float(d.DedicatedVideoMemory/1048576.);
                if(d.SharedSystemMemory)g.sharedTotalMiB=float(d.SharedSystemMemory/1048576.);
            }
            D3DKMT_ADAPTERADDRESS pci{};
            if(d.VendorId==0x10de && device.get(KMTQAITYPE_ADAPTERADDRESS,pci))vendor.collect(g,pci);
            if(g.usage<0)needEngine=true;
            D3DKMT_ADAPTER_PERFDATA perfData{};
            if((g.temp<0 || g.memoryClock<0) && device.get(KMTQAITYPE_ADAPTERPERFDATA,perfData)){
                if(g.temp<0 && perfData.Temperature>0 && perfData.Temperature<2000)g.temp=perfData.Temperature/10.f;
                if(g.memoryClock<0 && perfData.MemoryFrequency && perfData.MemoryFrequency<100000000000ULL)
                    g.memoryClock=float(perfData.MemoryFrequency/1e6);
                // Power here is tenths of a percentage. Never display it as watts.
            }
            D3DKMT_NODE_PERFDATA node{};
            if(g.clock<0 && device.get(KMTQAITYPE_NODEPERFDATA,node) && node.Frequency && node.Frequency<100000000000ULL)
                g.clock=float(node.Frequency/1e6);
            if(!segment)handle.reset();
        }
        // Keep the expensive per-process engine counter off fully covered NVML systems.
        // On first fallback PDH may need a second sample. Leave usage unavailable until valid.
        if(query && needEngine && !busy)
            PdhAddEnglishCounterW(query,L"\\GPU Engine(*)\\Utilization Percentage",0,&busy);
        const bool ok=query && PdhCollectQueryData(query)==ERROR_SUCCESS;
        if(!ok)return;
        // Format each counter array only once, even on multi-GPU machines.
        each(shared,[&](size_t j,const wchar_t*,double v){
            auto& used=s.gpu[j].sharedUsedMiB;
            used=std::max(0.f,used)+float(v/1048576.);
        });
        bool needMemory[8]{};
        bool any=false;
        for(unsigned i=0;i<s.count;i++){
            needMemory[i]=s.gpu[i].usedMiB<0;
            any|=needMemory[i];
        }
        if(any)each(dedicated,[&](size_t j,const wchar_t*,double v){
            if(!needMemory[j])return;
            auto& used=s.gpu[j].usedMiB;
            used=std::max(0.f,used)+float(v/1048576.);
        });
        if(!needEngine)return;
        // Views point into storage until the next each() call.
        std::map<std::wstring_view,double> engines[8];
        each(busy,[&](size_t j,const wchar_t* name,double v){
            if(s.gpu[j].usage>=0)return;
            const auto end=std::wcsstr(name,L"_engtype_");
            if(end)engines[j][std::wstring_view(name,size_t(end-name))]+=v;
        });
        for(unsigned i=0;i<s.count;i++)
            for(const auto& item:engines[i])
                s.gpu[i].usage=std::max(s.gpu[i].usage,float(std::min(item.second,100.)));
    }
};
}
