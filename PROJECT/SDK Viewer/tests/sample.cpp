#include "../src/telemetry.hpp"
#include <cstdio>
#include <cassert>
int main(int argc,char** argv){
    using namespace next_stats;
    if(argc==2 && !strcmp(argv[1],"--publish-test")){
        Publisher sdk;
        Metrics m;
        m.fps=121;m.low1=85;m.frameMs=8.26f;m.renderMs=4.25f;
        m.custom=42;strcpy_s(m.label,"Test queue");
        for(int i=0;i<32;i++){sdk.publish(m);Sleep(250);}
        return 0;
    }
    if(argc==2 && !strcmp(argv[1],"--read")){
        Reader reader;Snapshot snap;
        for(int i=0;i<40;i++){
            if(reader.read(snap) && snap.cpu>=0 && snap.count){
                printf("Read CPU %.1f GPUs %u PID %u FPS %.2f\n",snap.cpu,snap.count,snap.game.pid,snap.game.data.fps);
                return 0;
            }
            Sleep(100);
        }
        return 7;
    }
    detail::GamePacket p{1000,1,11,{}};
    assert(detail::fresh(p,3000));
    assert(!detail::fresh(p,3001) && !detail::fresh(p,999));
    p.version=2;assert(!detail::fresh(p,1500));
    const bool portable=argc==2 && !strcmp(argv[1],"--windows-only");
    viewer::Sampler sensors(!portable);
    if(portable) assert(GetModuleHandleW(L"nvml.dll")==nullptr);
    sensors.sample();Sleep(550);
    auto s=sensors.sample();
    printf("CPU %.1f%% %.0f MHz RAM %.0f/%.0f MiB GPUs %u\n",s.cpu,s.mhz,s.usedMiB,s.totalMiB,s.count);
    assert(s.cpu>=0 && s.cpu<=100 && s.totalMiB>0 && s.usedMiB<=s.totalMiB);
    for(unsigned i=0;i<s.count;i++){
        auto& g=s.gpu[i];
        if(portable) assert(g.watts<0 && g.fanPercent<0);
        printf("GPU%u %s %.0f%% %.0f C %.1f W %.0f MHz VRAM %.0f/%.0f MiB shared %.0f/%.0f MiB\n",i,g.name,g.usage,g.temp,g.watts,g.clock,g.usedMiB,g.totalMiB,g.sharedUsedMiB,g.sharedTotalMiB);
    }
    return 0;
}
