#include "../include/next_stats.hpp"
#include <charconv>
#include <iostream>
#include <string>
#include <vector>

// Accept a single live PresentMon CSV stream. Never merge different swap chains.
using namespace std;
static vector<string> split(const string& line){
    vector<string> fields(1);
    bool quoted=false;
    for(char c:line){
        if(c=='"')quoted=!quoted;
        else if(!quoted && c==',')fields.emplace_back();
        else if(c!='\r')fields.back()+=c;
    }
    if(quoted)return {};
    for(auto& f:fields){
        f.erase(0,f.find_first_not_of(" \t"));
        f.erase(f.find_last_not_of(" \t")+1);
    }
    return fields;
}
template<class T> bool parse(const string& s,T& v){
    auto end=s.data()+s.size();
    auto r=from_chars(s.data(),end,v);
    return r.ec==errc{} && r.ptr==end;
}
struct Stream {
    uint32_t target;
    string chain;
    size_t pid=0,swap=0,ms=0,columns=0;
    float consume(const string& line){
        auto f=split(line);
        if(!columns){
            auto findField=[&](const char* name){
                for(size_t i=0;i<f.size();i++)if(!_stricmp(f[i].c_str(),name))return i;
                return f.size();
            };
            pid=findField("ProcessID");swap=findField("SwapChainAddress");ms=findField("MsBetweenPresents");
            if(max({pid,swap,ms})<f.size())columns=f.size();
            return -1;
        }
        uint32_t id=0;
        float dt=0;
        if(f.size()!=columns || !parse(f[pid],id) || id!=target ||
           !parse(f[ms],dt) || !isfinite(dt) || dt<=0 || f[swap].empty())return -1;
        if(chain.empty())chain=f[swap];
        return !_stricmp(chain.c_str(),f[swap].c_str())?dt:-1;
    }
};
int main(int argc,char** argv){
    if(argc==2 && !strcmp(argv[1],"--self-test")){
        Stream s{42,{}};
        s.consume("Application,ProcessID,SwapChainAddress,MsBetweenPresents");
        return s.consume("app,7,0x1,9")<0 && s.consume("app,42,0x1,nan")<0 &&
            s.consume("\"game,a\",42,0x2,8.25")==8.25f && s.consume("app,42,0x1,9")<0 &&
            s.consume("app,42,0x2,0")<0 && s.consume("app,42,0x2,3ms")<0 ? 0:1;
    }
    Stream s{0,argc==3?argv[2]:""};
    if(argc<2 || argc>3 || !parse(argv[1],s.target) || !s.target){
        cerr<<"Usage: sdk-presentmon.exe PID [SwapChainAddress] < live-CSV\n";return 2;
    }
    ios::sync_with_stdio(false);
    cin.tie(nullptr);
    next_stats::Publisher sdk(s.target);
    bool seen=false;
    string line;
    while(getline(cin,line)){
        float dt=s.consume(line);
        if(dt>0){
            if(!seen)cerr<<"Reading PID "<<s.target<<" chain "<<s.chain<<"\n";
            seen=true;
            sdk.frame(dt);
        }
    }
    if(!seen)cerr<<"No matching PresentMon intervals\n";
    return seen?0:3;
}