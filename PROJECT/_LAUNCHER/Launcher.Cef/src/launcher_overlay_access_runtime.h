#pragma once
#include "launcher_overlay_access.h"
#include "launcher_setup_update.h"
#include "launcher_account_pipe_client.h"
#include "launcher_util.h"
namespace launchoverlay {
enum class OverlayAccess { Locked, Product };
inline InstalledIdentity ReadInstalledIdentity(){return ParseInstalledIdentity(launcheraccount::Send("build_identity_status","{}"));}
// Display-only, never an authority. The Global package lacks Build-only
// sentinels; the encrypted _Build itself is shared with the Global lane.
inline std::string LocalBuildEvidence(){
 const auto root=launcherutil::GetRootDir();bool uncertain=false;
 auto probe=[&](const std::wstring& relative){const auto a=GetFileAttributesW(launcherutil::JoinPath(root,relative).c_str());if(a!=INVALID_FILE_ATTRIBUTES)return 1;const auto e=GetLastError();return (e==ERROR_FILE_NOT_FOUND||e==ERROR_PATH_NOT_FOUND)?0:-1;};
 for(const auto* name:{L"Load Broker",L"NEXT Adapter",L"NEXT Capture",L"NEXT Graphics",L"Overlay On-Screen Control",L".next-build-install.json"}){const int p=probe(name);if(p==1)return "present";if(p<0)uncertain=true;}
 const auto container=GetFileAttributesW(launcherutil::JoinPath(root,L"NEXT Container").c_str());
 if(container!=INVALID_FILE_ATTRIBUTES){if((container&FILE_ATTRIBUTE_DIRECTORY)==0||(container&FILE_ATTRIBUTE_REPARSE_POINT)!=0)return "unknown";const int p=probe(L"NEXT Container\\NEXT SPHelper.exe");if(p==1)return "present";if(p<0)uncertain=true;}
 else {const auto e=GetLastError();if(e!=ERROR_FILE_NOT_FOUND&&e!=ERROR_PATH_NOT_FOUND)uncertain=true;}
 return uncertain?"unknown":"none";
}
inline IdentityMatch MatchCurrent(const InstalledIdentity& identity,const std::string& channel,const std::string& release,const std::string& expectedHash){
 if(identity.presence!=InstalledPresence::Present||identity.channel!=channel||!KnownBuildChannel(channel)||!launchversion::Hash64(expectedHash))return {};
 std::array<unsigned,4> parsed{};if(!launchversion::Version(release,&parsed))return {};
 if(identity.release!=release)return {true,false};
 const auto result=ParseIdentityMatch(launcheraccount::Send("build_identity_match","{\"channel\":\""+channel+"\",\"release\":\""+release+"\",\"packageSha256\":\""+LowerHash(expectedHash)+"\"}"));
 // An identity transition during the match must not become a false current result.
 if(!SameIdentity(identity,ReadInstalledIdentity()))return {};return result;
}
inline OverlayAccess ReadOverlayAccess(){
 const auto installed=ReadInstalledIdentity();if(installed.presence!=InstalledPresence::Present)return OverlayAccess::Locked;
 const auto& channel=installed.channel;const auto& release=installed.release;
 const auto runtime=launcheraccount::Send("build_runtime_status","{}");
 JVal offline;
 if(launcherjson::Parse(runtime,&offline)&&True(Field(Field(&offline,"body"),"offline"))&&Owner(runtime,channel,release)){
   return SameIdentity(installed,ReadInstalledIdentity())?OverlayAccess::Product:OverlayAccess::Locked;
 }

 // The signed, account-scoped Container lease already enforces overlayEnabled,
 // channel, release, package identity and expiry. The retired public feed is
 // discovery metadata, not a second entitlement authority.
 // Existing account entitlement, owner proof and same-identity checks remain below.
 if(!launchupdate::Entitled({channel,{},{},{},{}}))return OverlayAccess::Locked;
 if(!Owner(runtime,channel,release))return OverlayAccess::Locked;
 return SameIdentity(installed,ReadInstalledIdentity())?OverlayAccess::Product:OverlayAccess::Locked;
}
}