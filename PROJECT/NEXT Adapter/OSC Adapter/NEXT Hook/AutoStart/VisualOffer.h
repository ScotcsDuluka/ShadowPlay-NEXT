#pragma once
#ifndef NOMINMAX
#define NOMINMAX
#endif
#include <windows.h>
#include <cstdint>
// Local, authenticated frame offer for the visual-only plugin. No arbitrary process memory.
struct NextVisualOffer {
    uint32_t magic=0x4E584F32,version=1,consumerPid=0,producerPid=0;
    uint32_t low=0;int32_t high=0;uint32_t width=0,height=0;
    uint64_t generation=0,sequence=0;BOOL visible=FALSE;
    wchar_t sharedName[128]{};
};
struct NextVisualStatus {uint32_t version=1,pid=0;BOOL authorized=FALSE,started=FALSE,drawn=FALSE;uint64_t draws=0;HRESULT last=S_FALSE;};
inline bool ValidOffer(const NextVisualOffer& t,DWORD source){return t.magic==0x4E584F32&&t.version==1&&t.consumerPid==GetCurrentProcessId()&&t.producerPid==source&&t.width>0&&t.width<=8192&&t.height>0&&t.height<=8192&&t.generation&&t.sequence&&t.sharedName[0]&&t.sharedName[127]==0;}