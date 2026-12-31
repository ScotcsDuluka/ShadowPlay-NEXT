#pragma once
#include "launcher_version_status.h"
#include <algorithm>
#include <set>
namespace launchannounce {
using launcherjson::JVal;
inline constexpr size_t kMaxBytes=32768;
inline bool Scope(const std::string& s){return s=="no_channel"||s=="cbt_test"||s=="cbt_1";}
inline std::string Channel(const std::string& s){return s=="cbt_test"?"CBTTEST":s=="cbt_1"?"CBT1":"";}
inline std::string ButtonKey(const JVal* v){
 if(!v)return {};if(v->type==JVal::kBool)return v->b?"BT.LearnMore":"";
 if(v->type!=JVal::kStr||v->str.size()>32)return {};
 auto s=v->str;for(auto& c:s)if(c>='A'&&c<='Z')c+=32;
 if(s=="bt.learnmore"||s=="bt.learn_more")return "BT.LearnMore";if(s=="bt.open")return "BT.Open";if(s=="bt.register")return "BT.Register";if(s=="bt.apply")return "BT.Apply";if(s=="bt.open_overlay"||s=="bt.openoverlay")return "BT.Open_Overlay";return {};
}
inline std::string FunctionKey(std::string s){for(auto& c:s)if(c>='A'&&c<='Z')c+=32;return s=="fn.open_overlay"?"FN.Open_Overlay":"";}
inline bool SafeLink(const std::string& u){
 if(u.empty()||u.size()>500)return false;
 for(unsigned char c:u)if(c<=0x20||c>=0x7f||c=='"'||c=='\\'||c=='<'||c=='>')return false;
 auto lower=u;for(auto& c:lower)if(c>='A'&&c<='Z')c+=32;
 for(size_t i=0;i+2<lower.size();++i)if(lower[i]=='%'&&((lower[i+1]=='0'||lower[i+1]=='1')||lower.substr(i,3)=="%7f"))return false;
 if(lower.rfind("http://",0)!=0&&lower.rfind("https://",0)!=0)return false;
 const std::wstring wide(u.begin(),u.end());URL_COMPONENTS c{};c.dwStructSize=sizeof(c);c.dwSchemeLength=DWORD(-1);c.dwHostNameLength=DWORD(-1);c.dwUserNameLength=DWORD(-1);c.dwPasswordLength=DWORD(-1);
 if(!WinHttpCrackUrl(wide.c_str(),static_cast<DWORD>(wide.size()),ICU_REJECT_USERPWD,&c)||c.dwUserNameLength||c.dwPasswordLength||!c.lpszHostName||c.dwHostNameLength==0)return false;
 if((c.nScheme!=INTERNET_SCHEME_HTTP&&c.nScheme!=INTERNET_SCHEME_HTTPS)||(c.nScheme==INTERNET_SCHEME_HTTP&&c.nPort!=80)||(c.nScheme==INTERNET_SCHEME_HTTPS&&c.nPort!=443))return false;
 std::wstring wh(c.lpszHostName,c.dwHostNameLength);std::string host;for(wchar_t x:wh){if(x>127)return false;host.push_back(static_cast<char>(x));}for(auto& x:host)if(x>='A'&&x<='Z')x+=32;
 auto dot=host.find_last_of('.');if(dot==std::string::npos||host.size()>253||dot==0||dot+1==host.size())return false;
 auto tld=host.substr(dot+1);if(tld.size()<2||!std::all_of(tld.begin(),tld.end(),[](char x){return x>='a'&&x<='z';}))return false;
 for(const auto* denied:{"localhost","local","internal","lan","test","invalid","example","onion","home","corp"})if(tld==denied)return false;
 size_t start=0;while(start<host.size()){auto end=host.find('.',start);if(end==std::string::npos)end=host.size();auto label=host.substr(start,end-start);if(label.empty()||label.size()>63||label.front()=='-'||label.back()=='-'||!std::all_of(label.begin(),label.end(),[](char x){return (x>='a'&&x<='z')||(x>='0'&&x<='9')||x=='-';}))return false;start=end+1;}
 return true;
}
inline bool Id(const std::string& s){return s.size()>=10&&s.size()<=150&&std::all_of(s.begin(),s.end(),[](char c){return (c>='a'&&c<='z')||(c>='A'&&c<='Z')||(c>='0'&&c<='9')||c=='_'||c=='-';});}
inline std::string SafeImage(const std::string& u){
 if(u.size()>500)return {};auto alias=u;for(auto& c:alias)if(c>='A'&&c<='Z')c+=32;if(alias=="fn.bg_registercbt1")return "assets/img/next-cbt1.png";
 const std::string view="https://drive.google.com/file/d/",thumb="https://drive.google.com/thumbnail?id=",uc="https://drive.google.com/uc?id=",google="https://lh3.googleusercontent.com/d/",gateway="https://shadowplay-next.pages.dev/assets/";
 std::string id;
 if(u.rfind(view,0)==0){const auto tail=u.substr(view.size());const auto slash=tail.find('/');if(slash==std::string::npos)return {};id=tail.substr(0,slash);const auto rest=tail.substr(slash);if(rest!="/view"&&rest!="/view?usp=sharing")return {};}
 else if(u.rfind(thumb,0)==0||u.rfind(uc,0)==0){const bool t=u.rfind(thumb,0)==0;const auto tail=u.substr(t?thumb.size():uc.size());const auto amp=tail.find('&');id=tail.substr(0,amp);if(amp!=std::string::npos){const auto rest=tail.substr(amp);if((t&&rest!="&sz=w1600")||(!t&&rest!="&export=download"))return {};}}
 else if(u.rfind(google,0)==0){return Id(u.substr(google.size()))?u:std::string();}
 else if(u.rfind(gateway,0)==0){auto leaf=u.substr(gateway.size());if(leaf.empty()||leaf.find("..")!=std::string::npos||leaf.find("//")!=std::string::npos||!std::all_of(leaf.begin(),leaf.end(),[](char c){return (c>='a'&&c<='z')||(c>='A'&&c<='Z')||(c>='0'&&c<='9')||c=='_'||c=='-'||c=='/'||c=='.';}))return {};auto dot=leaf.find_last_of('.');if(dot==std::string::npos)return {};auto ext=leaf.substr(dot);for(auto& c:ext)if(c>='A'&&c<='Z')c+=32;return ext==".png"||ext==".jpg"||ext==".jpeg"||ext==".webp"?u:std::string();}
 return Id(id)?thumb+id+"&sz=w1600":std::string();
}
inline bool Depth(const std::string& raw){
 if(raw.empty()||raw.size()>kMaxBytes)return false;int d=0;bool quote=false,escape=false;
 for(char c:raw){if(quote){if(escape)escape=false;else if(c=='\\')escape=true;else if(c=='"')quote=false;}else if(c=='"')quote=true;else if(c=='['||c=='{'){if(++d>12)return false;}else if(c==']'||c=='}'){if(--d<0)return false;}}
 return d==0&&!quote;
}
inline bool Unique(const JVal& v){if(v.type==JVal::kObj){std::set<std::string> keys;for(const auto& x:v.obj)if(!keys.insert(x.first).second||!Unique(x.second))return false;}else if(v.type==JVal::kArr)for(const auto& x:v.arr)if(!Unique(x))return false;return true;}
inline JVal Obj(){JVal v;v.type=JVal::kObj;return v;}
inline JVal Arr(){JVal v;v.type=JVal::kArr;return v;}
inline JVal String(std::string s){JVal v;v.type=JVal::kStr;v.str=std::move(s);return v;}
inline JVal Number(double n){JVal v;v.type=JVal::kNum;v.num=n;return v;}
inline JVal Bool(bool b){JVal v;v.type=JVal::kBool;v.b=b;return v;}
inline std::string Plain(const JVal* v,size_t max){
 if(!v||v->type!=JVal::kStr||v->str.size()>max)return {};
 for(unsigned char c:v->str)if(c<0x20&&c!='\n'&&c!='\r'&&c!='\t')return {};
 if(!v->str.empty()&&!MultiByteToWideChar(CP_UTF8,MB_ERR_INVALID_CHARS,v->str.data(),static_cast<int>(v->str.size()),nullptr,0))return {};
 return v->str;
}
inline JVal Notes(const JVal* a){auto out=Arr();if(!a||a->type!=JVal::kArr||a->arr.size()>30)return out;for(const auto& x:a->arr){auto s=Plain(&x,500);if(s.empty())return Arr();out.arr.push_back(String(std::move(s)));}return out;}
inline std::string Scoped(const std::string& body,const std::string& key,const std::string& version,bool allowActions=true){
 const std::string fail="{\"ok\":false}";
 JVal r;std::array<unsigned,4> parsed{};
 if(!Scope(key)||(key=="no_channel"?!version.empty():!launchversion::Version(version,&parsed))||!Depth(body)||!launcherjson::Parse(body,&r)||!Unique(r))return fail;
 const auto* schema=r.Find("schema_version");const auto* builds=r.Find("builds");
 if(!schema||schema->type!=JVal::kNum||schema->num!=1||!builds||builds->type!=JVal::kArr||builds->arr.size()>3)return fail;
 const JVal* entry=nullptr;std::set<std::string> seen;
 for(const auto& e:builds->arr){const auto id=launcherjson::GetStr(e,"build");if(!Scope(id)||!seen.insert(id).second)return fail;if(id==key)entry=&e;}
 if(!entry)return fail;
 auto e=Obj();e.obj.emplace_back("build",String(key));e.obj.emplace_back("description",String(Plain(entry->Find("description"),500)));
  // Banners remain channel-scoped. Build-specific release notes are selected
 // by the authoritative requested version. Preserve legacy channel notes
 // when no versioned map has been defined by the owner.
 const JVal* notesEntry=entry;
 if(const auto* versions=entry->Find("release_notes")){
   notesEntry=nullptr;
   if(versions->type==JVal::kObj&&versions->obj.size()<=64&&!version.empty()){
     const auto* chosen=versions->Find(version.c_str());
     if(chosen&&chosen->type==JVal::kObj)notesEntry=chosen;
   }
 }else if(const auto* declared=entry->Find("notes_version")){
   if(declared->type!=JVal::kStr||declared->str!=version)notesEntry=nullptr;
 }
 e.obj.emplace_back("whats_new",Notes(notesEntry?notesEntry->Find("whats_new"):nullptr));e.obj.emplace_back("whats_fixed",Notes(notesEntry?notesEntry->Find("whats_fixed"):nullptr));
 auto slots=Arr();std::set<int> used;const auto* list=entry->Find("banners");
 if(list&&list->type==JVal::kArr&&list->arr.size()<=8)for(const auto& banner:list->arr){
  const auto* s=banner.Find("slot");if(!s||s->type!=JVal::kNum||s->num<1||s->num>8||s->num!=static_cast<int>(s->num)||!used.insert(static_cast<int>(s->num)).second)continue;
  auto b=Obj();b.obj.emplace_back("slot",Number(s->num));b.obj.emplace_back("url_banner",String(SafeImage(Plain(banner.Find("url_banner"),500))));
  b.obj.emplace_back("title",String(Plain(banner.Find("title"),160)));b.obj.emplace_back("subtext",String(Plain(banner.Find("subtext"),500)));
  const auto link=Plain(banner.Find("url"),500);const auto btn=ButtonKey(banner.Find("bt"));const auto fn=FunctionKey(link);const bool function=!fn.empty()&&key!="no_channel"&&btn=="BT.Open_Overlay";const bool web=fn.empty()&&btn!="BT.Open_Overlay"&&SafeLink(link);const auto button=allowActions&&(function||web)?btn:std::string();
  b.obj.emplace_back("bt",String(button));b.obj.emplace_back("url",String(button.empty()?"":function?fn:link));slots.arr.push_back(std::move(b));
 }
 e.obj.emplace_back("banners",std::move(slots));auto a=Arr();a.arr.push_back(std::move(e));auto doc=Obj();doc.obj.emplace_back("schema_version",Number(1));doc.obj.emplace_back("builds",std::move(a));
 auto out=Obj();out.obj.emplace_back("ok",Bool(true));out.obj.emplace_back("build",String(key));if(!allowActions)out.obj.emplace_back("readOnly",Bool(true));if(!version.empty())out.obj.emplace_back("version",String(version));out.obj.emplace_back("document",std::move(doc));
 return launcherjson::Serialize(out);
}
inline std::string ReadPinned(){
 // Exact owner-provided ID with fixed Drive confirmation parameter. No caller
 // URL, redirects, cookies, auth, page/HTML parsing or arbitrary token replay.
 const auto stop=GetTickCount64()+8000;
 HINTERNET session=WinHttpOpen(L"ShadowPlay NEXT Announcements",WINHTTP_ACCESS_TYPE_NO_PROXY,WINHTTP_NO_PROXY_NAME,WINHTTP_NO_PROXY_BYPASS,0);if(!session)return {};
 struct Close{HINTERNET h;~Close(){if(h)WinHttpCloseHandle(h);}} a{session};
 if(!WinHttpSetTimeouts(session,2000,2000,2500,2500))return {};
 HINTERNET conn=WinHttpConnect(session,L"drive.usercontent.google.com",443,0);if(!conn)return {};Close b{conn};
 HINTERNET req=WinHttpOpenRequest(conn,L"GET",L"/download?id=1dFFpoE9r1S2Jqr_2vK7U-WdXnoA1M6Se&export=download&confirm=t",nullptr,WINHTTP_NO_REFERER,WINHTTP_DEFAULT_ACCEPT_TYPES,WINHTTP_FLAG_SECURE);if(!req)return {};Close c{req};
 DWORD disable=WINHTTP_DISABLE_COOKIES|WINHTTP_DISABLE_AUTHENTICATION|WINHTTP_DISABLE_REDIRECTS,never=WINHTTP_OPTION_REDIRECT_POLICY_NEVER;
 if(!WinHttpSetOption(req,WINHTTP_OPTION_DISABLE_FEATURE,&disable,sizeof(disable))||!WinHttpSetOption(req,WINHTTP_OPTION_REDIRECT_POLICY,&never,sizeof(never)))return {};
 if(GetTickCount64()>=stop||!WinHttpSendRequest(req,L"Accept: application/json, application/octet-stream\r\nCache-Control: no-cache\r\n",DWORD(-1),WINHTTP_NO_REQUEST_DATA,0,0,0)||!WinHttpReceiveResponse(req,nullptr))return {};
 DWORD code=0,n=sizeof(code);if(!WinHttpQueryHeaders(req,WINHTTP_QUERY_STATUS_CODE|WINHTTP_QUERY_FLAG_NUMBER,WINHTTP_HEADER_NAME_BY_INDEX,&code,&n,WINHTTP_NO_HEADER_INDEX)||code!=200)return {};
 std::string body;char bytes[1024];while(GetTickCount64()<stop){DWORD got=0;if(!WinHttpReadData(req,bytes,sizeof(bytes),&got))return {};if(!got)return GetTickCount64()<stop?body:std::string();if(body.size()+got>kMaxBytes)return {};body.append(bytes,got);}return {};
}
}
