#include "pawn_cpu_temp.hpp"
#include "../include/next_cpu.hpp"
#include <shellapi.h>
#pragma comment(lib,"shell32.lib")
// User-authorized companion; read-only driver access, no network, service,
// device-control mutations or child launches. Exits after Viewer is absent.
int WINAPI wWinMain(HINSTANCE,HINSTANCE,LPWSTR,int){
    next_stats::CpuReader reader;
    next_stats::CpuSnapshot snapshot{};
    // Viewer must start first, so its ordinary-user channel already exists.
    if(!reader.read(snapshot)||snapshot.vendor!=1||snapshot.sockets!=1)return 2;
    next_stats::CpuPublisher publisher;
    viewer::PawnPackageSensor sensor;
    sensor.start(true);
    unsigned absent=0;
    for(;;){
        if(reader.read(snapshot)){
            absent=0;
            const float temp=sensor.sample(GetTickCount64());
            if(temp>=0){next_stats::CpuSensors s{};s.tempC=temp;publisher.publish(s);}
        }else if(++absent>=30)break;
        Sleep(1000);
    }
    return 0;
}