#pragma once
#include <string>
#include "launcher_http_policy.h"
#include "launcher_json.h"

namespace launcher_game_profile {
constexpr size_t kMaxBody = 8192;
constexpr size_t kMaxResponse = 8 * 1024 * 1024;
struct Request {
  std::string method;
  std::string route;
  size_t content_length = 0;
};
// Exact allowlist: no arbitrary proxying, registry backups or Graphics launch.
inline const char* Route(const std::string& method, const std::string& uri) {
  if (method == "GET") {
    if (uri == "/Duluka/v1/ontology/history") return "/v1/ontology/history";
    if (uri == "/Duluka/v1/gpu/manager") return "/v1/gpu/manager";
    if (uri == "/Duluka/v1/gpu/profiles") return "/v1/gpu/profiles";
    if (uri == "/Duluka/v1/gpu/running-games") return "/v1/gpu/running-games";
    if (uri == "/Duluka/v1/gpu/file-picker/executable") return "/v1/gpu/file-picker/executable";
  } else if (method == "POST") {
    if (uri == "/Duluka/v1/ontology/history/play") return "/v1/ontology/history/play";
    if (uri == "/Duluka/v1/gpu/profiles/add") return "/v1/gpu/profiles/add";
    if (uri == "/Duluka/v1/gpu/profiles/save") return "/v1/gpu/profiles/save";
    if (uri == "/Duluka/v1/gpu/profiles/remove") return "/v1/gpu/profiles/remove";
    if (uri == "/Duluka/v1/gpu/preference/apply") return "/v1/gpu/preference/apply";
    if (uri == "/Duluka/v1/gpu/preference/remove") return "/v1/gpu/preference/remove";
  }
  return nullptr;
}
// Return 0 for other UI/static paths; 200 for a valid game-profile request.
// A non-simple custom header stops CSRF via images, forms and navigations.
inline int ValidateHeaders(const std::string& raw, unsigned port, Request* result) {
  using launcher_http_policy::LowerAscii;
  using launcher_http_policy::Trim;
  const auto first_end = raw.find("\r\n");
  const auto line = raw.substr(0, first_end);
  const auto a = line.find(' ');
  const auto b = a == std::string::npos ? a : line.find(' ', a + 1);
  if (a == std::string::npos || b == std::string::npos) return 0;
  const auto method = line.substr(0,a);
  const auto uri = line.substr(a+1,b-a-1);
  if (uri.compare(0,15,"/Duluka/v1/gpu/") != 0 && uri.compare(0,20,"/Duluka/v1/ontology/") != 0) return 0;
  const auto end = raw.find("\r\n\r\n");
  if (end == std::string::npos || end > 16*1024 ||
      raw.substr(0,end).find('\0') != std::string::npos ||
      line.substr(b+1) != "HTTP/1.1") return 400;
  const char* route = Route(method,uri);
  if (!route) return 404;
  std::string host, origin, referer, fetch_site, marker, type, len;
  bool host_seen=false, origin_seen=false, referer_seen=false,
       fetch_seen=false, marker_seen=false, type_seen=false, len_seen=false;
  size_t cursor=first_end+2;
  while (cursor<end) {
    auto e=raw.find("\r\n",cursor);
    if (e==std::string::npos || e>end) return 400;
    auto header=raw.substr(cursor,e-cursor);
    auto colon=header.find(':');
    if (colon==std::string::npos || colon==0) return 400;
    auto name=LowerAscii(header.substr(0,colon));
    auto value=Trim(header.substr(colon+1));
    if (name=="transfer-encoding") return 400;
    auto assign=[&](std::string& slot,bool& seen) {
      if(seen)return false;
      seen=true;slot=value;return true;
    };
    if ((name=="host" && !assign(host,host_seen)) ||
        (name=="origin" && !assign(origin,origin_seen)) ||
        (name=="referer" && !assign(referer,referer_seen)) ||
        (name=="sec-fetch-site" && !assign(fetch_site,fetch_seen)) ||
        (name=="x-next-game-profile" && !assign(marker,marker_seen)) ||
        (name=="content-type" && !assign(type,type_seen)) ||
        (name=="content-length" && !assign(len,len_seen))) return 400;
    cursor=e+2;
  }
  host=LowerAscii(host);
  const auto suffix=":"+std::to_string(port);
  if (!host_seen || (host!="127.0.0.1"+suffix && host!="localhost"+suffix)) return 403;
  const auto local="http://"+host;
  if (!marker_seen || marker!="1" ||
      (origin_seen && LowerAscii(origin)!=local) ||
      (referer_seen && LowerAscii(referer).compare(0,local.size()+1,local+"/")!=0) ||
      (fetch_seen && fetch_site!="same-origin")) return 403;
  size_t n=0;
  if (len_seen) {
    if (len.empty() || len.size()>5) return 400;
    for(char c:len) {if(c<'0'||c>'9')return 400;n=n*10+static_cast<size_t>(c-'0');}
    if(n>kMaxBody)return 413;
  }
  if (method=="GET" && n!=0) return 400;
  if (method=="POST" && (!len_seen || !n || !type_seen)) return 400;
  const auto lower_type=LowerAscii(type);
  if(method=="POST" && lower_type!="application/json" &&
      lower_type.compare(0,17,"application/json;")!=0) return 415;
  result->method=method;result->route=route;result->content_length=n;
  return 200;
}
inline bool ValidateBody(const Request& request, const std::string& body) {
  if (body.size()!=request.content_length || body.size()>kMaxBody) return false;
  if (request.method=="GET") return body.empty();
  // Bound JSON nesting before invoking the portable parser.
  unsigned depth=0; bool quoted=false, escape=false;
  for(char c:body) {
    if(quoted){if(escape)escape=false;else if(c=='\\')escape=true;else if(c=='"')quoted=false;}
    else if(c=='"')quoted=true;
    else if(c=='{'||c=='['){if(++depth>3)return false;}
    else if(c=='}'||c==']'){if(!depth)return false;--depth;}
  }
  if(depth||quoted)return false;
  launcherjson::JVal v;
  if(!launcherjson::Parse(body,&v)||v.type!=launcherjson::JVal::kObj)return false;
  if (request.route=="/v1/ontology/history/play") {
    if(v.obj.size()!=1 || v.obj[0].first!="gameId" || v.obj[0].second.type!=launcherjson::JVal::kStr) return false;
    const auto& id=v.obj[0].second.str;if(id.empty()||id.size()>128)return false;
    for(unsigned char c:id)if(c<33||c>126)return false;return true;
  }
  bool seen_exe=false,seen_name=false,seen_gpu=false;
  const bool save=request.route=="/v1/gpu/profiles/save";
  const bool apply=request.route=="/v1/gpu/preference/apply";
  for(const auto& member:v.obj) {
    if(member.second.type!=launcherjson::JVal::kStr)return false;
    const std::string& s=member.second.str;
    for(unsigned char c:s)if(c<32||c==127)return false;
    if(member.first=="exePath"){
      if(seen_exe||s.size()<7||s.size()>2048||
         !((s[0]>='A'&&s[0]<='Z')||(s[0]>='a'&&s[0]<='z'))||
         s[1]!=':'||(s[2]!='\\'&&s[2]!='/')||
         launcher_http_policy::LowerAscii(s.substr(s.size()-4))!=".exe")return false;
      seen_exe=true;
    }else if(member.first=="name"&&save){
      if(seen_name||s.empty()||s.size()>512)return false;
      seen_name=true;
    }else if(member.first=="selectedAdapterId"&&(save||apply)){
      if(seen_gpu||s.size()>512||(apply&&s.empty()))return false;
      seen_gpu=true;
    }else return false;
  }
  return seen_exe&&(!save||seen_name)&&(!apply||seen_gpu);
}
}  // namespace launcher_game_profile
