#pragma once
#include "launcher_json.h"
#include <windows.h>
#include <atomic>
#include <filesystem>
#include <limits>
namespace launchfeedback {
inline bool ValidMessage(const std::string& s){
 if(s.empty()||s.size()>8000)return false;size_t n=0;bool meaningful=false;
 for(size_t i=0;i<s.size();){
  unsigned char a=static_cast<unsigned char>(s[i]);uint32_t cp;size_t count;
  if(a<0x80){cp=a;count=1;}else if(a>=0xc2&&a<=0xdf){cp=a&31;count=2;}
  else if(a>=0xe0&&a<=0xef){cp=a&15;count=3;}else if(a>=0xf0&&a<=0xf4){cp=a&7;count=4;}else{return false;}
  if(i+count>s.size())return false;for(size_t j=1;j<count;j++){unsigned char b=static_cast<unsigned char>(s[i+j]);if((b&0xc0)!=0x80)return false;cp=(cp<<6)|(b&63);}
  if((count==2&&cp<0x80)||(count==3&&cp<0x800)||(count==4&&cp<0x10000)||cp>0x10ffff||(cp>=0xd800&&cp<=0xdfff)||(cp<32&&cp!=9&&cp!=10&&cp!=13)||cp==127)return false;
  if(cp>32)meaningful=true;i+=count;n++;if(n>2000)return false;
 }return n>=3&&meaningful;
}
inline bool ValidId(const std::string& s){if(s.size()!=32)return false;for(char c:s)if(!((c>='a'&&c<='f')||(c>='0'&&c<='9')))return false;return true;}
inline bool PlainDirectory(const std::wstring& p){DWORD a=GetFileAttributesW(p.c_str());return a!=INVALID_FILE_ATTRIBUTES&&(a&FILE_ATTRIBUTE_DIRECTORY)&&!(a&FILE_ATTRIBUTE_REPARSE_POINT);}
inline bool ReadExact(const std::wstring& p,std::string* out){
 HANDLE h=CreateFileW(p.c_str(),GENERIC_READ,FILE_SHARE_READ,nullptr,OPEN_EXISTING,FILE_FLAG_OPEN_REPARSE_POINT,nullptr);if(h==INVALID_HANDLE_VALUE)return false;
 BY_HANDLE_FILE_INFORMATION info{};LARGE_INTEGER size{};bool ok=GetFileInformationByHandle(h,&info)&&!(info.dwFileAttributes&(FILE_ATTRIBUTE_DIRECTORY|FILE_ATTRIBUTE_REPARSE_POINT))&&GetFileSizeEx(h,&size)&&size.QuadPart>=0&&size.QuadPart<=65536;
 if(ok){out->resize(static_cast<size_t>(size.QuadPart));DWORD got=0;ok=ReadFile(h,out->data(),static_cast<DWORD>(out->size()),&got,nullptr)&&got==out->size();}CloseHandle(h);return ok;
}
enum class SaveResult{Saved,Conflict,Unavailable};
inline SaveResult Persist(const std::wstring& root,const std::string& id,const std::string& category,const std::string& message){
 if(root.empty()||!ValidId(id))return SaveResult::Unavailable;
 std::error_code ec;std::filesystem::create_directories(root,ec);if(ec||!PlainDirectory(root))return SaveResult::Unavailable;
 const auto dir=(std::filesystem::path(root)/L"Feedback"/L"Pending").wstring();
 const auto feedback=(std::filesystem::path(root)/L"Feedback").wstring();
 std::filesystem::create_directories(feedback,ec);if(ec||!PlainDirectory(feedback))return SaveResult::Unavailable;
 std::filesystem::create_directories(dir,ec);if(ec||!PlainDirectory(dir))return SaveResult::Unavailable;
 const std::wstring sid(id.begin(),id.end());const auto final=(std::filesystem::path(dir)/(sid+L".json")).wstring();
 // Canonical deterministic bytes make the request ID idempotent. The filesystem
 // creation time supplies receipt time. No implicit user/device metadata.
 launcherjson::JVal doc;doc.type=launcherjson::JVal::kObj;
 auto str=[](const std::string& s){launcherjson::JVal v;v.type=launcherjson::JVal::kStr;v.str=s;return v;};
 doc.obj={{"schema",str("duluka.feedback.v1")},{"submissionId",str(id)},{"category",str(category)},{"message",str(message)},{"delivery",str("local_pending")}};
 const std::string bytes=launcherjson::Serialize(doc);
 std::string previous;
 if(ReadExact(final,&previous))return previous==bytes?SaveResult::Saved:SaveResult::Conflict;
 if(GetFileAttributesW(final.c_str())!=INVALID_FILE_ATTRIBUTES)return SaveResult::Conflict;
 static std::atomic<unsigned long> seq{0};
 const auto tmp=(std::filesystem::path(dir)/(sid+L"."+std::to_wstring(GetCurrentProcessId())+L"."+std::to_wstring(GetCurrentThreadId())+L"."+std::to_wstring(GetTickCount64())+L"."+std::to_wstring(++seq)+L".tmp")).wstring();
 HANDLE h=CreateFileW(tmp.c_str(),GENERIC_WRITE,0,nullptr,CREATE_NEW,FILE_ATTRIBUTE_TEMPORARY,nullptr);if(h==INVALID_HANDLE_VALUE)return SaveResult::Unavailable;
 DWORD wrote=0;bool ok=WriteFile(h,bytes.data(),static_cast<DWORD>(bytes.size()),&wrote,nullptr)&&wrote==bytes.size()&&FlushFileBuffers(h);CloseHandle(h);
 if(!ok){DeleteFileW(tmp.c_str());return SaveResult::Unavailable;}
 // No REPLACE_EXISTING: a concurrent retry cannot overwrite the receipt.
 if(!MoveFileExW(tmp.c_str(),final.c_str(),MOVEFILE_WRITE_THROUGH)){DeleteFileW(tmp.c_str());if(ReadExact(final,&previous))return previous==bytes?SaveResult::Saved:SaveResult::Conflict;return SaveResult::Unavailable;}
 if(!ReadExact(final,&previous)||previous!=bytes)return SaveResult::Unavailable;return SaveResult::Saved;
}
inline std::string Status(const std::wstring& root){
 return root.empty()?R"({"ok":true,"configured":false,"code":"feedback_not_configured"})":R"({"ok":true,"configured":true,"delivery":"local_pending"})";
}
inline std::string Submit(const launcherjson::JVal& req,const std::wstring& root){
 auto invalid=R"({"ok":false,"accepted":false,"code":"invalid_feedback"})";
 if(req.type!=launcherjson::JVal::kObj||req.obj.size()!=5)return invalid;
 size_t cmdCount=0,catCount=0,msgCount=0,consentCount=0,idCount=0;
 for(const auto& field:req.obj){
  if(field.first=="command")cmdCount++;else if(field.first=="category")catCount++;else if(field.first=="message")msgCount++;else if(field.first=="consent")consentCount++;else if(field.first=="submissionId")idCount++;else return invalid;
 }
 if(cmdCount!=1||catCount!=1||msgCount!=1||consentCount!=1||idCount!=1)return invalid;
 const auto* command=req.Find("command");const auto* category=req.Find("category");const auto* message=req.Find("message");const auto* consent=req.Find("consent");const auto* id=req.Find("submissionId");
 if(!command||command->type!=launcherjson::JVal::kStr||command->str!="LAUNCHER_SUBMIT_FEEDBACK"||!category||category->type!=launcherjson::JVal::kStr||!message||message->type!=launcherjson::JVal::kStr||!consent||consent->type!=launcherjson::JVal::kBool||!consent->b||!id||id->type!=launcherjson::JVal::kStr||!ValidId(id->str))return invalid;
 if(category->str!="general"&&category->str!="bug"&&category->str!="feature")return invalid;
 if(!ValidMessage(message->str))return invalid;
 if(root.empty())return R"({"ok":false,"accepted":false,"code":"feedback_not_configured"})";
 try{switch(Persist(root,id->str,category->str,message->str)){
  case SaveResult::Saved:return R"({"ok":true,"accepted":true,"delivery":"local_pending"})";
  case SaveResult::Conflict:return R"({"ok":false,"accepted":false,"code":"feedback_conflict"})";
  default:break;
 }}catch(...){}
 return R"({"ok":false,"accepted":false,"code":"feedback_unavailable"})";
}
}
