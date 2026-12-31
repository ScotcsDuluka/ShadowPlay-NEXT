#pragma once
#include "../include/next_cpu.hpp"
#include <cfgmgr32.h>
#include <winioctl.h>
#include <string>
#include <initguid.h>
#include <emi.h>
#undef INITGUID
#include <guiddef.h>
#include <vector>
#pragma comment(lib,"cfgmgr32.lib")

namespace viewer {
// EMI reports cumulative pWh and timestamps in 100 ns ticks.
inline float packageWatts(EMI_CHANNEL_MEASUREMENT_DATA a,EMI_CHANNEL_MEASUREMENT_DATA b){
    if(!a.AbsoluteTime || b.AbsoluteTime<=a.AbsoluteTime || b.AbsoluteEnergy<=a.AbsoluteEnergy)return -1;
    const auto dt=b.AbsoluteTime-a.AbsoluteTime;
    if(dt>50000000)return -1; // suspend or a stalled counter
    double watts=double(b.AbsoluteEnergy-a.AbsoluteEnergy)*0.036/double(dt);
    return watts<=5000?float(watts):-1;
}
class PackageMeter {
    HANDLE device=INVALID_HANDLE_VALUE;
    std::vector<EMI_CHANNEL_MEASUREMENT_DATA> samples;
    size_t channel=0;
    EMI_CHANNEL_MEASUREMENT_DATA previous{};
    bool read(DWORD code,void* dst,DWORD size)const{
        DWORD got=0;
        return DeviceIoControl(device,code,nullptr,0,dst,size,&got,nullptr) && got==size;
    }
    bool identify(){
        EMI_VERSION v{};EMI_METADATA_SIZE size{};
        if(!read(IOCTL_EMI_GET_VERSION,&v,sizeof v) || v.EmiVersion!=EMI_VERSION_V2 ||
           !read(IOCTL_EMI_GET_METADATA_SIZE,&size,sizeof size) ||
           size.MetadataSize<sizeof(EMI_METADATA_V2) || size.MetadataSize>65536)return false;
        std::vector<BYTE> bytes(size.MetadataSize);
        if(!read(IOCTL_EMI_GET_METADATA,bytes.data(),size.MetadataSize))return false;
        auto meta=reinterpret_cast<const EMI_METADATA_V2*>(bytes.data());
        size_t pos=offsetof(EMI_METADATA_V2,Channels);
        for(unsigned i=0;i<meta->ChannelCount;i++){
            constexpr auto prefix=offsetof(EMI_CHANNEL_V2,ChannelName);
            if(pos+prefix>bytes.size())return false;
            EMI_CHANNEL_V2 header{};
            std::memcpy(&header,bytes.data()+pos,prefix);
            pos+=prefix;
            auto len=header.ChannelNameSize;
            if(!len || len%2 || pos+len>bytes.size())return false;
            std::wstring name(reinterpret_cast<const wchar_t*>(bytes.data()+pos),len/2);
            pos+=len;
            name.resize(wcsnlen(name.data(),name.size()));
            if(header.MeasurementUnit==EmiMeasurementUnitPicowattHours && name==L"RAPL_Package0_PKG"){
                samples.resize(meta->ChannelCount);
                channel=i;
                return true;
            }
        }
        return false;
    }
public:
    PackageMeter(){
        GUID id=GUID_DEVICE_ENERGY_METER;
        ULONG length=0;
        if(CM_Get_Device_Interface_List_SizeW(&length,&id,nullptr,CM_GET_DEVICE_INTERFACE_LIST_PRESENT)!=CR_SUCCESS ||
           length<2 || length>65536)return;
        std::vector<wchar_t> paths(length+1);
        if(CM_Get_Device_Interface_ListW(&id,nullptr,paths.data(),length,CM_GET_DEVICE_INTERFACE_LIST_PRESENT)!=CR_SUCCESS)return;
        for(auto path=paths.data();*path;path+=wcslen(path)+1){
            device=CreateFileW(path,GENERIC_READ,FILE_SHARE_READ|FILE_SHARE_WRITE,nullptr,OPEN_EXISTING,0,nullptr);
            if(device==INVALID_HANDLE_VALUE)continue;
            if(identify())return;
            CloseHandle(device);device=INVALID_HANDLE_VALUE;
        }
    }
    PackageMeter(const PackageMeter&)=delete;
    ~PackageMeter(){if(device!=INVALID_HANDLE_VALUE)CloseHandle(device);}
    float sample(){
        if(device==INVALID_HANDLE_VALUE || !read(IOCTL_EMI_GET_MEASUREMENT,samples.data(),DWORD(samples.size()*sizeof(samples[0])))){
            previous={};return -1;
        }
        const auto current=samples[channel];
        float value=packageWatts(previous,current);
        previous=current;
        return value;
    }
};
}
