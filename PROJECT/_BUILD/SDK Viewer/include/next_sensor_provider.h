#pragma once
#include <stdint.h>
// Export DulukaReadCpuV1 by name (use a .def on x86). Return 1 on success.
// Package 0 only. Leave fields at -1 when unavailable. Never retain the pointer.
struct DulukaCpuValuesV1 {float tempC,packageW,coreV,fanRpm;};
typedef int (__cdecl *DulukaReadCpuV1Fn)(struct DulukaCpuValuesV1*,uint32_t);
