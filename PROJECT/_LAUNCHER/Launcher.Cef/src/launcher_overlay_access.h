#pragma once
#include "launcher_version_status.h"
namespace launchoverlay {
using launcherjson::JVal;
inline const JVal* Field(const JVal* obj,const char* key){return obj?obj->Find(key):nullptr;}
inline bool True(const JVal* v){return v&&v->type==JVal::kBool&&v->b;}
inline bool False(const JVal* v){return v&&v->type==JVal::kBool&&!v->b;}
inline bool Text(const JVal* v,const std::string& s){return v&&v->type==JVal::kStr&&v->str==s;}
inline bool Num(const JVal* v,double n){return v&&v->type==JVal::kNum&&v->num==n;}
// Identity is supplied only by the authenticated same-root Container User.
enum class InstalledPresence { Absent, Present, Invalid, Error, Unknown };
struct InstalledIdentity { InstalledPresence presence=InstalledPresence::Unknown; std::string channel,release; };
inline std::string LowerHash(std::string s){for(char& c:s)if(c>='A'&&c<='F')c+=32;return s;}
inline bool KnownBuildChannel(const std::string& s){return s=="CBTTEST"||s=="CBT1"||s=="STABLE"||s=="BETA"||s=="OBT";}
inline bool Null(const JVal* v){return v&&v->type==JVal::kNull;}
inline InstalledIdentity ParseInstalledIdentity(const std::string& response){
 InstalledIdentity out;JVal r;if(!launcherjson::Parse(response,&r)||r.type!=JVal::kObj||!True(r.Find("ok")))return out;
 const auto* b=r.Find("body");if(!b||b->type!=JVal::kObj||b->obj.size()!=3)return out;
 const auto* state=b->Find("state");const auto* channel=b->Find("channel");const auto* release=b->Find("release");
 if(Text(state,"absent")&&Null(channel)&&Null(release)){out.presence=InstalledPresence::Absent;return out;}
 if(Text(state,"error")&&Null(channel)&&Null(release)){out.presence=InstalledPresence::Error;return out;}
 if(Text(state,"unknown")&&Null(channel)&&Null(release)){out.presence=InstalledPresence::Invalid;return out;}
 std::array<unsigned,4> parsed{};if(!channel||channel->type!=JVal::kStr||!release||release->type!=JVal::kStr||!launchversion::Version(release->str,&parsed))return out;
 if(Text(state,"global")&&Text(channel,"GLOBAL")){out.presence=InstalledPresence::Absent;return out;}
 if(Text(state,"valid")&&KnownBuildChannel(channel->str)){out.presence=InstalledPresence::Present;out.channel=channel->str;out.release=release->str;}
 return out;
}
// No raw package hash leaves the owner service; the expected published hash is
// the query input. Distinguish a malformed/unavailable response from mismatch.
struct IdentityMatch {bool known=false,matches=false;};
inline IdentityMatch ParseIdentityMatch(const std::string& response){JVal r;if(!launcherjson::Parse(response,&r)||r.type!=JVal::kObj||!True(r.Find("ok")))return {};const auto* b=r.Find("body");if(!b||b->type!=JVal::kObj||b->obj.size()!=1)return {};const auto* match=b->Find("matchesCurrent");return match&&match->type==JVal::kBool?IdentityMatch{true,match->b}:IdentityMatch{};}
inline bool SameIdentity(const InstalledIdentity& a,const InstalledIdentity& b){return a.presence==InstalledPresence::Present&&b.presence==InstalledPresence::Present&&a.channel==b.channel&&a.release==b.release;}
inline bool Owner(const std::string& response,const std::string& channel,const std::string& release){
 JVal r;if(!launcherjson::Parse(response,&r)||!True(r.Find("ok")))return false;
 const auto* b=r.Find("body");
 return True(Field(b,"buildAuthorized"))&&Text(Field(b,"channel"),channel)&&Text(Field(b,"release"),release);
}
inline bool Feed(const std::string& response,const std::string& channel){
 JVal normalized,r;
 if(!launcherjson::Parse(launchversion::Normalize(response,channel,true),&normalized)||!True(normalized.Find("ok"))||!launcherjson::Parse(response,&r))return false;
 const auto* c=launchversion::ReleaseObject(r,channel);
 const auto* overlay=Field(Field(c,"services"),"overlay");
 return Text(Field(c,"version_stats"),channel)&&True(Field(overlay,"enabled"))&&Text(Field(overlay,"status"),"online");
}
}
