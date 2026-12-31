#pragma once
#include "next_stats.hpp"

namespace next_stats {
// The producer owns these events. A request is asynchronous and session-local.
inline constexpr DWORD intervals[]={250,500,1000,1500};
inline constexpr const wchar_t* intervalEvents[]={
    L"Local\\Duluka.NEXT.Interval.250",L"Local\\Duluka.NEXT.Interval.500",
    L"Local\\Duluka.NEXT.Interval.1000",L"Local\\Duluka.NEXT.Interval.1500"
};
inline bool setUpdateInterval(DWORD ms){
    for(unsigned i=0;i<4;i++)if(ms==intervals[i]){
        HANDLE h=OpenEventW(EVENT_MODIFY_STATE,FALSE,intervalEvents[i]);
        if(!h)return false;
        bool ok=SetEvent(h)!=FALSE;
        CloseHandle(h);
        return ok;
    }
    return false;
}
}
