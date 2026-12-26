#include "../src/telemetry.hpp"
#include <cstdio>
#include <cassert>
#include "../include/next_interval.hpp"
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
    assert(viewer::packageWatts({1,1},{1000000001,3600001})==10.f);
    assert(viewer::packageWatts({10,100},{9,200})<0);
    assert(viewer::packageWatts({10,100},{20,100})<0);
    CpuSensors v{};v.tick=100;v.packageW=0;
    assert(viewer::usable(v,2600) && !viewer::usable(v,2601) && !viewer::usable(v,99));
    v.coreV=NAN;v.tempC=200;viewer::cleanSensors(v);assert(v.coreV<0 && v.tempC<0);
    viewer::acceptSensor(v,L"/acpi/0/",L"Temperature",L"CPU Package",35);
    assert(v.tempC<0);
    viewer::acceptSensor(v,L"/amdcpu/0/temperature/0",L"Temperature",L"Core (Tdie)",45);
    assert(v.tempC==45);
    CpuSnapshot test{};test.count=test.threads=2;test.tick=1;
    test.logical[0]={0,0,0,25,2000};test.logical[1]={0,1,0,75,4000};
    CpuThread rows[128]{};
    assert(effectiveMHz(test)==1750);
    assert(coreRows(test,rows)==1 && rows[0].busy==50 && effectiveMHz(rows[0])==1750);
    assert(detail::validCpu(test,1801) && !detail::validCpu(test,1802));
    if(argc==2 && !strcmp(argv[1],"--interval-test")){
        CpuReader reader;
        assert(!setUpdateInterval(123));
        for(DWORD ms:intervals){
            assert(setUpdateInterval(ms));
            Sleep(140);
            CpuSnapshot first{},second{};
            assert(reader.read(first));
            auto start=GetTickCount64();
            while(GetTickCount64()-start<2000){
                Sleep(15);
                if(reader.read(second) && second.tick>first.tick)break;
            }
            auto elapsed=second.tick-first.tick;
            printf("Requested %lu ms, observed %llu ms, power %.3f W, source %u\n",ms,elapsed,second.packageW,second.provider);
            assert(elapsed+80>=ms && elapsed<=ms+190);
        }
        return 0;
    }
    if(argc==2 && !strcmp(argv[1],"--cpu-read")){
        CpuReader reader;
        for(int i=0;i<40;i++){
            CpuSnapshot c;
            if(reader.read(c) && c.count && c.logical[0].busy>=0){
                printf("%s %u/%u L2 %u L3 %u %.0f MHz cores %u provider %u temp %.1f power %.1f V %.2f fan %.0f\n",
                    c.name,c.cores,c.threads,c.l2KiB,c.l3KiB,c.nominalMHz,coreRows(c,rows),c.provider,c.tempC,c.packageW,c.coreV,c.fanRpm);
                return 0;
            }
            Sleep(100);
        }
        return 8;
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
    printf("Package %.3f W provider %u\n",sensors.cpu.packageW,sensors.cpu.provider);
    printf("CPU %.1f%% %.0f MHz RAM %.0f/%.0f MiB GPUs %u\n",s.cpu,s.mhz,s.usedMiB,s.totalMiB,s.count);
    assert(s.cpu>=0 && s.cpu<=100 && s.totalMiB>0 && s.usedMiB<=s.totalMiB);
    for(unsigned i=0;i<s.count;i++){
        auto& g=s.gpu[i];
        if(portable) assert(g.watts<0 && g.fanPercent<0);
        printf("GPU%u %s %.0f%% %.0f C %.1f W %.0f MHz VRAM %.0f/%.0f MiB shared %.0f/%.0f MiB\n",i,g.name,g.usage,g.temp,g.watts,g.clock,g.usedMiB,g.totalMiB,g.sharedUsedMiB,g.sharedTotalMiB);
    }
    return 0;
}
