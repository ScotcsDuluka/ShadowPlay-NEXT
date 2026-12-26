#pragma once
#include <array>
#include <string>
#include <string_view>
#include <cstdint>

// This is the full export boundary. Raw logs, paths, free-form strings,
// timestamps, process/device identifiers, auth material and network details
// are NEVER copied into an outgoing body. Only these fixed categories leave.
namespace launchdiag {
enum Kind {
  Visible, Empty, PaintUnder30, Paint30To59, Paint60Plus, CallbackUnder30, Callback30To59, Callback60Plus, CefError,
  UnsupportedIpc, BackendUnavailable, BackendRestored, LauncherError,
  Count
};
inline constexpr std::array<const char*, Count> kNames{{
  "overlay.visibility.visible", "overlay.visibility.empty", "overlay.active.paint.lt30",
  "overlay.active.paint.30to59", "overlay.active.paint.ge60", "overlay.active.callback.lt30", "overlay.active.callback.30to59", "overlay.active.callback.ge60", "overlay.cef.error",
  "overlay.ipc.unsupported", "overlay.backend.unavailable",
  "overlay.backend.restored", "launcher.error"
}};
using Counts = std::array<unsigned, Count>;
struct PerfSummary {
  unsigned windows=0, durationMs=0, viewCallbackRateSum=0, presentRequested=0,
    presentAccepted=0, presentBusyDrops=0, callbackAvgUsSum=0, callbackMaxUsPeak=0;
};
inline bool ParseNumber(std::string_view line,std::string_view field,unsigned& out,char separator=' ') {
  const auto at=line.find(field);
  if(at==std::string_view::npos || (at>0 && line[at-1]!=' '))return false;
  const auto text=line.substr(at+field.size());size_t i=0;unsigned n=0;
  while(i<text.size()&&text[i]>='0'&&text[i]<='9'&&i<7)n=n*10+(text[i++]-'0');
  if(!i||i>=text.size()||text[i]!=separator)return false;out=n;return true;
}
// Strict numeric extraction only; one active 1–1.5s reporting window.
// These are producer rate and native Present call counters, NOT display FPS.
inline void ObservePerf(PerfSummary& p,std::string_view line) {
  unsigned ms=0,rate=0,requested=0,accepted=0,drops=0,avg=0,peak=0;
  if(p.windows>=64||!ParseNumber(line,"window_ms=",ms)||ms<1000||ms>1500||
     !ParseNumber(line,"view_cb/s=",rate)||rate<20||rate>1000||
     !ParseNumber(line,"present_n=",requested)||requested>2000||
     !ParseNumber(line,"present_ok=",accepted)||accepted>requested||
     !ParseNumber(line,"present_busy_drops=",drops)||drops>requested||
     !ParseNumber(line,"callback_us(avg/max)=",avg,'/')||avg>100000)return;
  const auto at=line.find("callback_us(avg/max)=");
  const auto end=line.find('/',at+sizeof("callback_us(avg/max)=")-1);
  if(end==std::string_view::npos)return;
  // Parse only the bounded number immediately following the slash.
  const auto text=line.substr(end+1);size_t i=0;
  while(i<text.size()&&text[i]>='0'&&text[i]<='9'&&i<7)peak=peak*10+(text[i++]-'0');
  if(!i||i>=text.size()||text[i]!=' '||peak<avg||peak>1000000)return;
  ++p.windows;p.durationMs+=ms;p.viewCallbackRateSum+=rate;p.presentRequested+=requested;
  p.presentAccepted+=accepted;p.presentBusyDrops+=drops;p.callbackAvgUsSum+=avg;
  if(peak>p.callbackMaxUsPeak)p.callbackMaxUsPeak=peak;
}
inline bool Has(std::string_view s, std::string_view v) { return s.find(v) != std::string_view::npos; }
inline void Bump(Counts& c, Kind k) { if (c[k] < 10000) ++c[k]; }
inline void Observe(Counts& c, std::string_view line, bool host, bool& hostVisible, PerfSummary& perf) {
  if (line.size() > 4096) return;
  // Only known native messages; classify, never preserve raw line text.
  if (host) {
    if (Has(line, "[presentation] alpha content -> visible")) { hostVisible=true; Bump(c, Visible); }
    else if (Has(line, "[presentation] alpha content -> empty")) { hostVisible=false; Bump(c, Empty); }
    else if (Has(line,"[oscperf]")) {if(hostVisible)ObservePerf(perf,line);}
    else if (const auto pos = line.find("[fpsdiag] paints/s total="); pos != std::string_view::npos) {
      auto tail = line.substr(pos + sizeof("[fpsdiag] paints/s total=") - 1);
      unsigned n = 0; size_t i = 0;
      while (i < tail.size() && tail[i] >= '0' && tail[i] <= '9' && i < 4) n = n*10 + (tail[i++]-'0');
      if (hostVisible && i && i < tail.size() && tail[i] == ' ' && n <= 1000)
        Bump(c, n < 30 ? PaintUnder30 : n < 60 ? Paint30To59 : Paint60Plus);
    } else if (hostVisible && Has(line,"(GPU path; not display FPS)")) {
      const auto pos=line.find("[cef-frame] callback rate ");
      if(pos!=std::string_view::npos){
        auto tail=line.substr(pos+sizeof("[cef-frame] callback rate ")-1);
        unsigned n=0;size_t i=0;
        while(i<tail.size()&&tail[i]>='0'&&tail[i]<='9'&&i<4)n=n*10+(tail[i++]-'0');
        if(i&&i<tail.size()&&tail[i]==' '&&n<=1000)Bump(c,n<30?CallbackUnder30:n<60?Callback30To59:Callback60Plus);
      }
    } else if (Has(line, "[state-sync] Backend temporarily unavailable")) Bump(c, BackendUnavailable);
    else if (Has(line, "[state-sync] Backend state restored")) Bump(c, BackendRestored);
    else if (Has(line, "Unsupported IPC")) Bump(c, UnsupportedIpc);
    else if (Has(line, "[page]") && Has(line, " ERROR ")) Bump(c, CefError);
  } else if (Has(line, " FAILED") || Has(line, "CefInitialize failed:") ||
      Has(line, "backend wait timeout")) Bump(c, LauncherError);
}
inline bool EmptyCounts(const Counts& c) { for (auto v : c) if (v) return false; return true; }
inline std::string Body(const Counts& c,const PerfSummary& p={}) {
  std::string result = "{\"schema\":1,\"consent\":true,\"events\":[";
  bool first = true;
  for (size_t i = 0; i < c.size(); ++i) if (c[i]) {
    if (!first) result += ",";
    first = false;
    result += "{\"kind\":\"" + std::string(kNames[i]) + "\",\"count\":" + std::to_string(c[i] > 10000 ? 10000 : c[i]) + "}";
  }
  result += "]";
  if(p.windows)result += ",\"perf\":{\"windows\":"+std::to_string(p.windows)+
    ",\"durationMs\":"+std::to_string(p.durationMs)+",\"viewCallbackRateSum\":"+std::to_string(p.viewCallbackRateSum)+
    ",\"presentRequested\":"+std::to_string(p.presentRequested)+",\"presentAccepted\":"+std::to_string(p.presentAccepted)+
    ",\"presentBusyDrops\":"+std::to_string(p.presentBusyDrops)+",\"callbackAvgUsSum\":"+std::to_string(p.callbackAvgUsSum)+
    ",\"callbackMaxUsPeak\":"+std::to_string(p.callbackMaxUsPeak)+"}";
  return result + "}";
}
}
