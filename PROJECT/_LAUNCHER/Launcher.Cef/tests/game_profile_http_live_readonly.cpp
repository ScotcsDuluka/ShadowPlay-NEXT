// Read-only integration probe. No real profile writes or executable picker.
#include "../src/launcher_http_server.h"
#include "../src/launcher_http_policy.h"
#include "../src/launcher_json.h"
#include <windows.h>
#include <winhttp.h>
#include <iostream>
#include <stdexcept>
namespace launcherutil {
std::wstring Utf8ToWide(const std::string& s){return std::wstring(s.begin(),s.end());}
std::string LowerAscii(std::string s){return launcher_http_policy::LowerAscii(s);}
void LogLine(const std::string&){}
}
static std::pair<DWORD,std::string> call(int port,const wchar_t* method,const wchar_t* path,
        const wchar_t* headers,const std::string& payload) {
  auto session=WinHttpOpen(L"NEXT Profile read-only test",WINHTTP_ACCESS_TYPE_NO_PROXY,nullptr,nullptr,0);
  if(!session)throw std::runtime_error("WinHttpOpen");
  WinHttpSetTimeouts(session,1000,1000,1000,10000);
  auto connection=WinHttpConnect(session,L"127.0.0.1",static_cast<INTERNET_PORT>(port),0);
  auto request=WinHttpOpenRequest(connection,method,path,nullptr,nullptr,nullptr,0);
  DWORD status=0,n=sizeof(status);std::string response;
  if(WinHttpSendRequest(request,headers,headers?DWORD(-1):0,payload.empty()?nullptr:const_cast<char*>(payload.data()),
        static_cast<DWORD>(payload.size()),static_cast<DWORD>(payload.size()),0)&&WinHttpReceiveResponse(request,nullptr)){
    WinHttpQueryHeaders(request,WINHTTP_QUERY_STATUS_CODE|WINHTTP_QUERY_FLAG_NUMBER,nullptr,&status,&n,nullptr);
    char buffer[8192];DWORD got=0;
    while(WinHttpReadData(request,buffer,sizeof(buffer),&got)&&got)response.append(buffer,got);
  }
  WinHttpCloseHandle(request);WinHttpCloseHandle(connection);WinHttpCloseHandle(session);
  return {status,response};
}
int main(){
  LauncherHttpServer server;std::string error;
  if(!server.Start(".", &error)){std::cerr<<error;return 1;}
  auto manager=call(server.port(),L"GET",L"/Duluka/v1/gpu/manager",L"X-NEXT-Game-Profile: 1\r\n","");
  launcherjson::JVal json;
  if(manager.first!=200||!launcherjson::Parse(manager.second,&json)||
      !json.Find("profiles")||!json.Find("adapters")||!json.Find("windowsApps")){std::cerr<<"manager failed HTTP "<<manager.first;return 2;}
  std::cout<<"manager HTTP 200, profiles="<<json.Find("profiles")->arr.size()<<", adapters="<<json.Find("adapters")->arr.size()<<"\n";
  if(call(server.port(),L"GET",L"/Duluka/v1/gpu/manager",nullptr,"").first!=403)return 3;
  if(call(server.port(),L"GET",L"/Duluka/v1/gpu/manager",L"X-NEXT-Game-Profile: 1\r\nOrigin: http://attacker.invalid\r\n","").first!=403)return 4;
  if(call(server.port(),L"POST",L"/Duluka/v1/gpu/preference/apply",L"X-NEXT-Game-Profile: 1\r\nContent-Type: application/json\r\n","{}").first!=400)return 5;
  if(call(server.port(),L"POST",L"/Duluka/v1/gpu/backups/restore",L"X-NEXT-Game-Profile: 1\r\nContent-Type: application/json\r\n","{}").first!=404)return 6;
  server.Stop();
  std::cout<<"PASS only read-only Container requests and local security checks\n";
  return 0;
}
