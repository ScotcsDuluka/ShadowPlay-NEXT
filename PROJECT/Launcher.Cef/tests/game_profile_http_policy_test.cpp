#include "../src/launcher_game_profile_policy.h"
#include <cassert>
#include <iostream>
using namespace launcher_game_profile;
int main(){
  const unsigned port=49001;
  const std::string local="Host: 127.0.0.1:49001\r\nX-NEXT-Game-Profile: 1\r\n";
  Request req;
  auto parse=[&](const std::string& method,const std::string& path,const std::string& headers){
    return ValidateHeaders(method+" "+path+" HTTP/1.1\r\n"+headers+"\r\n",port,&req);
  };
  assert(parse("GET","/Duluka/v1/gpu/manager",local)==200);
  assert(req.route=="/v1/gpu/manager" && ValidateBody(req,""));
  assert(parse("GET","/Duluka/v1/gpu/manager","Host: 127.0.0.1:49001\r\n")==403);
  assert(parse("GET","/Duluka/v1/gpu/manager",local+"Sec-Fetch-Site: cross-site\r\n")==403);
  assert(parse("GET","/Duluka/v1/gpu/manager",local+"Origin: http://localhost:49002\r\n")==403);
  assert(parse("GET","/Duluka/v1/gpu/manager?x=1",local)==404);
  assert(parse("GET","/Duluka/v1/gpu/file-picker/executable",local)==200);
  assert(parse("POST","/Duluka/v1/gpu/backups/restore",local)==404);
  assert(parse("POST","/x",local)==0);
  assert(parse("GET","/index.html",local)==0);
  const std::string body=R"({"exePath":"C:\\Games\\X.exe","selectedAdapterId":"gpu0"})";
  auto headers=local+"Content-Type: application/json\r\nContent-Length: "+std::to_string(body.size())+"\r\nOrigin: http://127.0.0.1:49001\r\nSec-Fetch-Site: same-origin\r\n";
  assert(parse("POST","/Duluka/v1/gpu/preference/apply",headers)==200);
  assert(ValidateBody(req,body));
  assert(!ValidateBody(req,body+"x"));
  assert(parse("POST","/Duluka/v1/gpu/preference/apply",headers+"Content-Length: 8\r\n")==400);
  assert(parse("POST","/Duluka/v1/gpu/preference/apply",headers+"Transfer-Encoding: chunked\r\n")==400);
  assert(parse("POST","/Duluka/v1/gpu/preference/apply",local+"Content-Type: text/plain\r\nContent-Length: 4\r\n")==415);
  req.content_length=body.size();
  auto bad=body;bad.replace(bad.find("C:"),2,"..");
  assert(!ValidateBody(req,bad));
  std::cout<<"PASS: Game Profile HTTP allowlist/origin/body policy\n";
}
