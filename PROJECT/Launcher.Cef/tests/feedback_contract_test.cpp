#include "../src/launcher_feedback.h"
#include <cassert>
int main(){
 using namespace launchfeedback;using namespace launcherjson;
 const std::string id="0123456789abcdef0123456789abcdef";
 const std::string fixture=R"({"command":"LAUNCHER_SUBMIT_FEEDBACK","category":"bug","message":"Example only","consent":true,"submissionId":"0123456789abcdef0123456789abcdef"})";
 const auto root=(std::filesystem::current_path()/(L"feedback-fixture-"+std::to_wstring(GetCurrentProcessId())+L"-"+std::to_wstring(GetTickCount64()))).wstring();
 JVal r;assert(Parse(fixture,&r));assert(Status(L"").find("false")!=std::string::npos);assert(Submit(r,L"").find("feedback_not_configured")!=std::string::npos);
 assert(Status(root).find("local_pending")!=std::string::npos);assert(!std::filesystem::exists(root)); // no file written at status/read time
 assert(Submit(r,root).find("\"accepted\":true")!=std::string::npos);assert(Submit(r,root).find("local_pending")!=std::string::npos); // idempotent retry
 const auto inbox=std::filesystem::path(root)/L"Feedback"/L"Pending";unsigned files=0;for(auto& e:std::filesystem::directory_iterator(inbox)){files++;assert(e.path().extension()==L".json");}assert(files==1);
 std::string raw;assert(ReadExact((inbox/(std::wstring(id.begin(),id.end())+L".json")).wstring(),&raw));JVal saved;assert(Parse(raw,&saved));assert(saved.obj.size()==5&&saved.Find("message")->str=="Example only"&&saved.Find("delivery")->str=="local_pending");assert(!saved.Find("consent")&&!saved.Find("account")&&!saved.Find("diagnostics"));
 JVal conflict;assert(Parse(R"({"command":"LAUNCHER_SUBMIT_FEEDBACK","category":"bug","message":"Different body","consent":true,"submissionId":"0123456789abcdef0123456789abcdef"})",&conflict));assert(Submit(conflict,root).find("feedback_conflict")!=std::string::npos);
 std::string still;assert(ReadExact((inbox/(std::wstring(id.begin(),id.end())+L".json")).wstring(),&still)&&still==raw);
 for(auto s:{R"({"command":"LAUNCHER_SUBMIT_FEEDBACK","category":"bug","message":"Example","consent":false,"submissionId":"0123456789abcdef0123456789abcdef"})",R"({"command":"LAUNCHER_SUBMIT_FEEDBACK","category":"bug","message":"Example","consent":true,"submissionId":"0123456789abcdef0123456789abcdef","log":"hidden"})",R"({"command":"LAUNCHER_SUBMIT_FEEDBACK","category":"bad","message":"Example","consent":true,"submissionId":"0123456789abcdef0123456789abcdef"})",R"({"command":"LAUNCHER_SUBMIT_FEEDBACK","category":"bug","message":"abc","message":"abc","submissionId":"0123456789abcdef0123456789abcdef"})",R"({"command":"LAUNCHER_SUBMIT_FEEDBACK","category":"bug","message":"   ","consent":true,"submissionId":"0123456789abcdef0123456789abcdef"})",R"({"command":"LAUNCHER_SUBMIT_FEEDBACK","category":"bug","message":"test","consent":true,"submissionId":"../sneak"})"}){JVal v;assert(Parse(s,&v));assert(Submit(v,root).find("invalid_feedback")!=std::string::npos);}
 assert(!ValidMessage(std::string(2001,'a')));assert(!ValidMessage("\xc0\x80"));assert(ValidMessage("\xe0\xb8\x81\xe0\xb8\x82\xe0\xb8\x84"));
 assert(Submit(r,(inbox/(std::wstring(id.begin(),id.end())+L".json")).wstring()).find("feedback_unavailable")!=std::string::npos);
 files=0;for(auto& e:std::filesystem::directory_iterator(inbox))files++;assert(files==1);
}
