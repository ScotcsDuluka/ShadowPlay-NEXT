#include <cassert>
#include <iostream>
#include "launcher_setup_update.h"
static const std::string hash(64,'a'), gh(64,'b'), bh(64,'c'), url="https://drive.usercontent.google.com/download?id=abcdefghijklmnop&export=download", gu="https://drive.usercontent.google.com/download?id=globalsetup12345&export=download", bu="https://drive.usercontent.google.com/download?id=cbttestsetup123456&export=download";
static std::string update(){return "{\"required\":false,\"minimum_version\":\"4.10.1001.1\",\"download_url\":\""+url+"\",\"sha256\":\""+hash+"\"}";}
static std::string install(const std::string& ch,const std::string& b="4.10.1002.1",const std::string& v="4.10.1001.1",const std::string& u=bu,const std::string& h=bh,const std::string& size="12345"){
 return "{\"channel\":\""+ch+"\",\"build_version\":\""+b+"\",\"version\":\""+v+"\",\"download_url\":\""+u+"\",\"sha256\":\""+h+"\",\"size_bytes\":"+size+"}";
}
static std::string release(const std::string& ch,const std::string& pin=""){return "{\"version\":\"4.10.1002.1\",\"version_stats\":\""+ch+"\",\"server_status\":\"online\",\"maintenance\":false,\"update\":"+update()+(pin.empty()?"":",\"installer\":"+pin)+"}";}
static std::string feed(const std::string& cbt,const std::string& global="",const std::string& generic=""){
 return "{\"schema_version\":2,\"launcher\":"+release("Global",global)+",\"channels\":{\"cbt_test\":"+release("CBTTEST",cbt)+",\"cbt1\":"+release("CBT1",install("CBT1"))+"}"+(generic.empty()?"":",\"setup\":{\"version\":\"4.10.1001.1\",\"update\":"+generic+"}")+"}";
}
static bool ready(const std::string& f,const char* ch){return launchversion::Normalize(f,ch,true).find("\"setupReady\":true")!=std::string::npos;}
int main(){
 launchupdate::Plan p;
 auto f=feed(install("CBTTEST"),install("Global","4.10.1002.1","4.10.1001.1",gu,gh),update());
 assert(ready(f,"CBTTEST")&&ready(f,"Global")&&ready(f,"CBT1"));
 assert(launchupdate::Reason(f,"CBTTEST","4.10.1002.1",&p).empty()&&p.setupUrl==bu&&p.setupHash==bh&&p.setupSize==12345);
 assert(launchupdate::Reason(f,"Global","4.10.1002.1",&p).empty()&&p.setupUrl==gu&&p.setupHash==gh&&p.setupSize==12345);
 assert(launchupdate::Reason(f,"CBTTEST","4.10.1001.1",&p)=="version_changed");
 for(auto bad:{std::string(""),std::string("null"),install("Global"),install("CBT1"),install("CBTTEST","4.10.1001.1"),install("CBTTEST","4.10.1002.1","bad"),install("CBTTEST","4.10.1002.1","4.10.1001.1","https://evil.test/x"),install("CBTTEST","4.10.1002.1","4.10.1001.1",bu,"abc"),install("CBTTEST","4.10.1002.1","4.10.1001.1",bu,bh,"0"),install("CBTTEST","4.10.1002.1","4.10.1001.1",bu,bh,"12.5"),install("CBTTEST","4.10.1002.1","4.10.1001.1",bu,bh,"999999999"),install("CBTTEST","4.10.1002.1","4.10.1001.1",bu,bh,"\"123\"")}){
  auto x=feed(bad,"",update());assert(!ready(x,"CBTTEST"));assert(launchupdate::Reason(x,"CBTTEST","4.10.1002.1",&p)=="setup_not_published");
 }
 // Global compatibility accepts the old generic only if it does not alias a channel pin.
 assert(ready(feed("","",update()),"Global"));
 auto generic="{\"download_url\":\""+bu+"\",\"sha256\":\""+bh+"\"}";
 assert(!ready(feed(install("CBTTEST"),"",generic),"Global"));
 assert(!ready(feed(install("CBTTEST"),install("CBTTEST"),update()),"Global"));
 std::cout<<"PASS channel-pinned Setup selection, old generic CBT denied, Global fallback collision refused, malformed size/url/hash rejected, version binding\n";
}
