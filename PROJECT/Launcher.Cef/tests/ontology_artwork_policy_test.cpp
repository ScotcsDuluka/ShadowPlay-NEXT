#include "../src/launcher_ontology_artwork.h"
#include <cassert>
#include <iostream>
int main(){
 using namespace launcher_ontology_artwork;
 assert(SafeId("5minlab.smash-legends")&&!SafeId("../untrusted")&&!SafeId("https://other")&&!SafeId("")); 
 std::string webp("RIFF\x0c\0\0\0WEBPVP8 \0\0\0\0",20);
 assert(ValidWebp(webp));assert(!ValidWebp("not an image"));
 int calls=0;auto fetch=[&](const std::string& id){++calls;assert(id=="fixture.game");return webp;};
 auto miss=Enrich(R"({"games":[{"gameId":"fixture.game","artworkVerified":false}]})",fetch);
 assert(calls==0&&miss.find("artworkDataUri")==std::string::npos);
 auto stale=Enrich(R"({"games":[{"gameId":"fixture.game","artworkDataUri":"stale"}]})",fetch);
 assert(calls==0&&stale.find("stale")==std::string::npos);
 auto ok=Enrich(R"({"games":[{"gameId":"fixture.game","artworkVerified":true},{"gameId":"../bad","artworkVerified":true}]})",fetch);
 assert(calls==1&&ok.find("data:image/webp;base64,")!=std::string::npos);
 wchar_t temp[MAX_PATH]{};assert(GetTempPathW(MAX_PATH,temp)>0);
 std::wstring dir=std::wstring(temp)+L"next-artwork-test-"+std::to_wstring(GetCurrentProcessId())+L"-"+std::to_wstring(GetTickCount64());
 assert(CreateDirectoryW(dir.c_str(),nullptr));auto file=dir+L"\\fixture.webp";
 WriteCache(file,webp);auto cached=ReadCache(file);assert(cached.fresh&&cached.bytes==webp);
 WriteCache(file,"invalid");assert(ReadCache(file).bytes==webp);
 assert(DeleteFileW(file.c_str()));assert(RemoveDirectoryW(dir.c_str()));
 std::cout<<"ARTWORK_POLICY_AND_CACHE_PASS\n";
}