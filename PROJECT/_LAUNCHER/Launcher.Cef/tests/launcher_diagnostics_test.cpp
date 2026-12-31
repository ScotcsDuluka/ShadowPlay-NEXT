#include <cassert>
#include <iostream>
#include <fstream>
#include <filesystem>
#include "../src/launcher_diagnostics.cpp"
namespace launcherutil {
std::wstring g_testDir;
std::wstring GetLocalDataDir(){return g_testDir;}
std::wstring JoinPath(const std::wstring& a,const std::wstring& b){return (std::filesystem::path(a)/b).wstring();}
}
int wmain(int argc,wchar_t** argv){
 using namespace launchdiag;
 assert(argc==2);launcherutil::g_testDir=argv[1];
 const auto dir=std::filesystem::path(argv[1]);std::filesystem::create_directories(dir/L"Logs");
 const auto log=dir/L"Logs"/L"NEXT OSC128.log";
 auto append=[&](const char* text){std::ofstream f(log,std::ios::app|std::ios::binary);f<<text;};
 append("[presentation] alpha content -> visible\n[fpsdiag] paints/s total=30 dirty=30\nsecret=oldPartial ");
 Counts c{};PerfSummary perf{};Tail tail{log.wstring()};tail.Read(c,perf,true,true);assert(EmptyCounts(c));
 append("[presentation] alpha content -> visible\n[fpsdiag] paints/s total=11 dirty=11\n");tail.Read(c,perf,true);
 assert(EmptyCounts(c)); // previously partial line and hidden sample excluded
 append("[presentation] alpha content -> visible source=GPU alpha\n[fpsdiag] paints/s total=27 empty-rescued=0 dirty=27\n[cef-frame] callback rate 24 fps (GPU path; not display FPS)\n[page] ERROR token=SECRETFIXTURE C:\\Users\\Private\\file\n[presentation] alpha content -> empty source=GPU alpha\n[fpsdiag] paints/s total=2 dirty=2\n");
 tail.Read(c,perf,true);
 assert(c[Visible]==1&&c[PaintUnder30]==1&&c[CallbackUnder30]==1&&c[CefError]==1&&c[Empty]==1);
 auto body=Body(c,perf);assert(body.find("SECRETFIXTURE")==std::string::npos&&body.find("Private")==std::string::npos&&body.find("overlay.active.callback.lt30")!=std::string::npos);
 c.fill(0);tail.Read(c,perf,true);assert(EmptyCounts(c)); // no resend
 std::filesystem::rename(log,dir/L"Logs"/L"old.log");
 append("[presentation] alpha content -> visible\n[fpsdiag] paints/s total=60 dirty=60\n");tail.Read(c,perf,true);assert(EmptyCounts(c)); // dropped rotated history
 append("[presentation] alpha content -> visible\n[fpsdiag] paints/s total=75 dirty=75\n");tail.Read(c,perf,true);assert(c[Paint60Plus]==1);
 // Exact native oscperf shape: active window gating and numeric export only.
 bool visible=true;PerfSummary p{};
 Observe(c,"2026-12-25 22:16:40 [oscperf] window_ms=1000 view_cb/s=53 empty_dirty/s=0 skipped_empty/s=0 rate_limited/s=0 processed/s=53 callback_us(avg/max)=465/1318 composite_n=53 composite_us(avg/max)=454/1305 publish_n=0 publish_us(avg/max)=0/0 present_n=53 present_ok=53 present_busy_retries=0 present_busy_drops=0 copy_n=53 copy_call_us(avg/max)=420/1403 present_us(avg/max)=261/746 commit_us(avg/max)=29/95 capacity_wait_n=13 capacity_wait_us(avg/max)=4948/7977 present_gap_us(avg/max)=19035/111029 present_gap_over5ms=53 mode=GPU_SHARED SECRET-FIXTURE",true,visible,p);
 assert(p.windows==1&&p.durationMs==1000&&p.viewCallbackRateSum==53&&p.presentRequested==53&&p.presentAccepted==53&&p.presentBusyDrops==0&&p.callbackAvgUsSum==465&&p.callbackMaxUsPeak==1318);
 Observe(c,"[oscperf] window_ms=90000 view_cb/s=10 callback_us(avg/max)=100/300 present_n=1 present_ok=1 present_busy_drops=0 ",true,visible,p);
 assert(p.windows==1);assert(Body(c,p).find("SECRET-FIXTURE")==std::string::npos);
 assert(!ReadConsent());assert(SaveConsent(true)&&ReadConsent());assert(SaveConsent(false)&&!ReadConsent());
 Start(false);assert(Status().find("\"enabled\":false")!=std::string::npos);assert(Set(nullptr,true).find("\"ok\":false")!=std::string::npos);Stop();
 std::cout<<"PASS fresh tail, partial-line privacy, no resend, rotation, active sample gating, allowlisted body, consent OFF by default, isolated preview export blocked\n";
}
