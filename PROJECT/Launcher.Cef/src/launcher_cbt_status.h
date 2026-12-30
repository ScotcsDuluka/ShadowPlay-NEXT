#pragma once
#include <windows.h>
#include <winhttp.h>
#include <string>
#include "launcher_json.h"
#pragma comment(lib,"winhttp.lib")
namespace launchercbt {
inline std::string Normalize(const std::string& body){
 launcherjson::JVal v;if(!launcherjson::Parse(body,&v)||v.type!=launcherjson::JVal::kObj)return "{\"ok\":false}";
 const auto* ok=v.Find("ok");const auto* cycle=v.Find("cycle");const auto* phase=v.Find("phase");const auto* accepting=v.Find("accepting");
 if(!ok||ok->type!=launcherjson::JVal::kBool||!ok->b||!cycle||cycle->AsString()!="CBT1"||!phase||phase->type!=launcherjson::JVal::kStr||!accepting||accepting->type!=launcherjson::JVal::kBool)return "{\"ok\":false}";
 const bool open=phase->str=="open"&&accepting->b;
 return open?"{\"ok\":true,\"accepting\":true,\"phase\":\"open\"}":"{\"ok\":true,\"accepting\":false,\"phase\":\"not_open\"}";
}
inline std::string ReadPublic(){
 // Anonymous fixed-host TLS GET. No bearer, cookie, redirects, arbitrary URL, or applicant data.
 const std::string fail="{\"ok\":false}";
 HINTERNET session=WinHttpOpen(L"ShadowPlay NEXT CBT1 status",WINHTTP_ACCESS_TYPE_NO_PROXY,WINHTTP_NO_PROXY_NAME,WINHTTP_NO_PROXY_BYPASS,0);if(!session)return fail;
 struct Close{HINTERNET h;~Close(){if(h)WinHttpCloseHandle(h);}} a{session};WinHttpSetTimeouts(session,1500,1500,2000,2000);
 HINTERNET conn=WinHttpConnect(session,L"shadowplay-next.pages.dev",443,0);if(!conn)return fail;Close b{conn};
 HINTERNET req=WinHttpOpenRequest(conn,L"GET",L"/v1/cbt1/status",nullptr,WINHTTP_NO_REFERER,WINHTTP_DEFAULT_ACCEPT_TYPES,WINHTTP_FLAG_SECURE);if(!req)return fail;Close c{req};
 DWORD disable=WINHTTP_DISABLE_COOKIES|WINHTTP_DISABLE_AUTHENTICATION|WINHTTP_DISABLE_REDIRECTS,never=WINHTTP_OPTION_REDIRECT_POLICY_NEVER;
 if(!WinHttpSetOption(req,WINHTTP_OPTION_DISABLE_FEATURE,&disable,sizeof(disable))||!WinHttpSetOption(req,WINHTTP_OPTION_REDIRECT_POLICY,&never,sizeof(never)))return fail;
 if(!WinHttpSendRequest(req,L"Accept: application/json\r\nCache-Control: no-cache\r\n",DWORD(-1),WINHTTP_NO_REQUEST_DATA,0,0,0)||!WinHttpReceiveResponse(req,nullptr))return fail;
 DWORD code=0,n=sizeof(code);if(!WinHttpQueryHeaders(req,WINHTTP_QUERY_STATUS_CODE|WINHTTP_QUERY_FLAG_NUMBER,WINHTTP_HEADER_NAME_BY_INDEX,&code,&n,WINHTTP_NO_HEADER_INDEX)||code!=200)return fail;
 std::string body;char bytes[1024];auto stop=GetTickCount64()+5000;while(GetTickCount64()<stop){DWORD got=0;if(!WinHttpReadData(req,bytes,sizeof(bytes),&got))return fail;if(!got)return Normalize(body);if(body.size()+got>16384)return fail;body.append(bytes,got);}return fail;
}
}
