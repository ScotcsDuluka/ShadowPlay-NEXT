#include "../include/next_sensor_provider.h"
#include "../src/package_meter.hpp"
// Demonstrates the provider ABI using real measurements. Built-in EMI needs no DLL.
#ifdef _M_IX86
#pragma comment(linker,"/export:DulukaReadCpuV1=_DulukaReadCpuV1")
#endif
extern "C" __declspec(dllexport) int __cdecl DulukaReadCpuV1(DulukaCpuValuesV1* out,uint32_t bytes){
    if(!out || bytes!=sizeof(*out))return 0;
    static viewer::PackageMeter meter;
    out->packageW=meter.sample();
    return out->packageW>=0;
}
