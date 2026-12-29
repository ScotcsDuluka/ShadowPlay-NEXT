#pragma once
#include "cpu_sensors.hpp"
#include "core_temp.hpp"
#include "package_meter.hpp"
#include <pdh.h>
#include <pdhmsg.h>
#include <vector>
#include <cstdio>
#pragma comment(lib,"pdh.lib")
#pragma comment(lib,"advapi32.lib")
namespace viewer {
using namespace next_stats;
class CpuOutput:public detail::Channel<CpuSnapshot>{
public:
    CpuOutput():Channel(L"Local\\Duluka.NEXT.Cpu.1.lock",L"Local\\Duluka.NEXT.Cpu.1"){}
};
class CpuMetrics {
    detail::CpuInput input;
    OptionalSensors optional;
    CoreTempReader coreTemp;
    PackageMeter meter;
    PDH_HQUERY query=nullptr;
    PDH_HCOUNTER usage=nullptr,performance=nullptr,totalPerformance=nullptr;
    std::vector<uint64_t> scratch;
    CpuSnapshot base{};
    CpuSensors recent{};
    std::vector<SYSTEM_CPU_SET_INFORMATION> sets;
    void topology(){
        DWORD len=0;
        GetSystemCpuSetInformation(nullptr,0,&len,nullptr,0);
        if(len && len<=8*1024*1024){
            std::vector<uint64_t> buf((len+7)/8);
            auto bytesPtr=reinterpret_cast<BYTE*>(buf.data());
            if(GetSystemCpuSetInformation(reinterpret_cast<PSYSTEM_CPU_SET_INFORMATION>(bytesPtr),len,&len,nullptr,0)){
                for(DWORD i=0;i+sizeof(SYSTEM_CPU_SET_INFORMATION)<=len;){
                    auto entry=reinterpret_cast<PSYSTEM_CPU_SET_INFORMATION>(bytesPtr+i);
                    if(entry->Size<sizeof(*entry)||entry->Size>len-i)break;
                    if(entry->Type==CpuSetInformation)sets.push_back(*entry);
                    i+=entry->Size;
                }
            }
        }
        wchar_t vendor[64]{};DWORD n=sizeof vendor;
        if(!RegGetValueW(HKEY_LOCAL_MACHINE,L"HARDWARE\\DESCRIPTION\\System\\CentralProcessor\\0",
            L"VendorIdentifier",RRF_RT_REG_SZ,nullptr,vendor,&n))
            base.vendor=!wcscmp(vendor,L"GenuineIntel")?1:!wcscmp(vendor,L"AuthenticAMD")?2:0;
        base.threads=GetActiveProcessorCount(ALL_PROCESSOR_GROUPS);
        wchar_t model[256]{};DWORD size=sizeof model;
        if(RegGetValueW(HKEY_LOCAL_MACHINE,L"HARDWARE\\DESCRIPTION\\System\\CentralProcessor\\0",
                         L"ProcessorNameString",RRF_RT_REG_SZ,nullptr,model,&size)==ERROR_SUCCESS){
            const auto first=model+wcsspn(model,L" ");
            WideCharToMultiByte(CP_UTF8,0,first,-1,base.name,int(sizeof base.name),nullptr,nullptr);
        }
        DWORD bytes=0;
        GetLogicalProcessorInformationEx(RelationAll,nullptr,&bytes);
        if(!bytes || bytes>8*1024*1024)return;
        std::vector<uint64_t> data((bytes+7)/8);
        auto p=reinterpret_cast<unsigned char*>(data.data());
        if(!GetLogicalProcessorInformationEx(RelationAll,reinterpret_cast<PSYSTEM_LOGICAL_PROCESSOR_INFORMATION_EX>(p),&bytes))return;
        for(DWORD pos=0;pos+8<=bytes;){
            const auto record=reinterpret_cast<PSYSTEM_LOGICAL_PROCESSOR_INFORMATION_EX>(p+pos);
            if(!record->Size || record->Size>bytes-pos)break;
            if(record->Relationship==RelationProcessorCore)base.cores++;
            if(record->Relationship==RelationProcessorPackage)base.sockets++;
            if(record->Relationship==RelationCache){
                auto& c=record->Cache;
                if(c.Level==2)base.l2KiB+=c.CacheSize/1024;
                if(c.Level==3)base.l3KiB+=c.CacheSize/1024;
            }
            pos+=record->Size;
        }
    }
    void logical(PDH_HCOUNTER counter,bool clock,CpuSnapshot& s){
        if(!counter)return;
        DWORD bytes=0,count=0;
        constexpr DWORD flags=PDH_FMT_DOUBLE|PDH_FMT_NOCAP100;
        if(PdhGetFormattedCounterArrayW(counter,flags,&bytes,&count,nullptr)!=PDH_MORE_DATA ||
            !bytes || bytes>4*1024*1024)return;
        scratch.resize((bytes+7)/8);
        auto rows=reinterpret_cast<PDH_FMT_COUNTERVALUE_ITEM_W*>(scratch.data());
        if(PdhGetFormattedCounterArrayW(counter,flags,&bytes,&count,rows)!=ERROR_SUCCESS)return;
        for(DWORD i=0;i<count;i++){
            unsigned group,index;wchar_t extra;
            const auto& item=rows[i];
            if(!item.szName || swscanf_s(item.szName,L"%u,%u%c",&group,&index,&extra,1u)!=2 ||
               group>65535 || index>255)continue;
            unsigned j=0;
            while(j<s.count && (s.logical[j].group!=group || s.logical[j].index!=index))++j;
            if(j>=128 || j>=s.threads)continue;
            if(j==s.count)++s.count;
            auto& l=s.logical[j];l.group=uint16_t(group);l.index=uint8_t(index);
            for(const auto& set:sets){
                const auto& c=set.CpuSet;
                if(c.Group==group && c.LogicalProcessorIndex==index){l.core=c.CoreIndex;break;}
            }
            const double v=item.FmtValue.doubleValue;
            if(item.FmtValue.CStatus>1 || !std::isfinite(v) || v<0)continue;
            if(clock){
                if(s.nominalMHz>0 && v>0 && v<1000)l.mhz=float(s.nominalMHz*v/100.);
            }else l.busy=float(std::min(100.,v));
        }
    }
public:
    bool hottestCore=false;
    bool loaded()const{return optional.loaded();}
    explicit CpuMetrics(const wchar_t* path=nullptr,bool wmi=false):optional(path,wmi){
        topology();
        if(PdhOpenQueryW(nullptr,0,&query)!=ERROR_SUCCESS)return;
        PdhAddEnglishCounterW(query,L"\\Processor Information(*)\\% Processor Time",0,&usage);
        PdhAddEnglishCounterW(query,L"\\Processor Information(*)\\% Processor Performance",0,&performance);
        PdhAddEnglishCounterW(query,L"\\Processor Information(_Total)\\% Processor Performance",0,&totalPerformance);
    }
    ~CpuMetrics(){if(query)PdhCloseQuery(query);}
    CpuSnapshot sample(uint64_t now,float nominal,float& aggregateMHz){
        aggregateMHz=-1;
        CpuSnapshot s=base;
        s.tick=now;s.nominalMHz=nominal;
        if(query && PdhCollectQueryData(query)==ERROR_SUCCESS){
            // Collect the total and per-thread CPU counters in the same PDH query.
            PDH_FMT_COUNTERVALUE perf{};
            if(totalPerformance && nominal>0 &&
               PdhGetFormattedCounterValue(totalPerformance,PDH_FMT_DOUBLE|PDH_FMT_NOCAP100,nullptr,&perf)==ERROR_SUCCESS &&
               perf.CStatus<=1 && perf.doubleValue>0 && perf.doubleValue<1000)
                aggregateMHz=float(nominal*perf.doubleValue/100.);
            logical(usage,false,s);logical(performance,true,s);
            std::sort(s.logical,s.logical+s.count,[](auto a,auto b){
                return a.group==b.group?a.index<b.index:a.group<b.group;
            });
        }
        input.read(recent);
        CpuSensors values=recent;
        unsigned source=3;
        if(!usable(values,now))source=optional.get(values);
        if(usable(values,now)){
            s.provider=source;s.tempC=values.tempC;s.packageW=values.packageW;
            s.coreV=values.coreV;s.fanRpm=values.fanRpm;
        }
        hottestCore=false;
        if(s.tempC<0){
            CpuSensors extra{};
            const auto id=optional.get(extra);
            if(id && usable(extra,now) && extra.tempC>=0){
                s.tempC=extra.tempC;
                if(!s.provider)s.provider=id;
            }else{
                s.tempC=coreTemp.read(now);
                hottestCore=s.tempC>=0;
                if(hottestCore && !s.provider)s.provider=3; // external shared memory
            }
        }
        const float watts=meter.sample();
        if(s.packageW<0 && watts>=0){s.packageW=watts;if(!s.provider)s.provider=4;}
        return s;
    }
};
}
