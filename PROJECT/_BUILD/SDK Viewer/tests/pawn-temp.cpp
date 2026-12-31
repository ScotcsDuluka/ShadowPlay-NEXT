#include "../src/pawn_cpu_temp.hpp"
#include <cassert>
#include <cstdio>
int main(){
 assert(viewer::intelPackageTemp(100ull<<16,(1ull<<31)|(40ull<<16))==60);
 assert(viewer::intelPackageTemp(100ull<<16,40ull<<16)<0);
 assert(viewer::intelPackageTemp(0,1ull<<31)<0);
 assert(viewer::intelPackageTemp(100ull<<16,(1ull<<31)|(110ull<<16))<0);
 viewer::PawnPackageSensor reader;reader.start(true);
 Sleep(1800);
 float temperature=reader.sample(GetTickCount64());
 std::printf("PawnIO package temperature: %.1f C\n",temperature);
 return temperature>=0?0:2;
}