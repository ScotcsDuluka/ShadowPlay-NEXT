#include <iostream>
#include <fstream>
#include <sstream>
#include <cassert>
#include "../src/launcher_version_status.h"
int main(){std::ifstream f("v2-live.json",std::ios::binary);std::ostringstream ss;ss<<f.rdbuf();const auto live=ss.str();const std::string fail="{\"ok\":false}";
 const auto g=launchversion::Normalize(live,"Global",true),c=launchversion::Normalize(live,"CBTTEST",true);if(g.find("\"channel\":\"Global\"")==std::string::npos||c.find("\"channel\":\"CBTTEST\"")==std::string::npos)return 1;
 const auto v=launchversion::WithLocalLauncherVersion(g,"4.10.1001.1");if(v.find("\"localVersion\":\"4.10.1001.1\"")==std::string::npos||launchversion::WithLocalLauncherVersion(g,"invalid")!=fail||launchversion::WithLocalLauncherVersion(fail,"4.10.1001.1")!=fail)return 2;
 const std::string fixture=R"({"schema_version":2,"launcher":{"version":"4.10.1002.1","version_stats":"Global","server_status":"online","maintenance":false,"update":{"required":false,"minimum_version":"4.10.1001.1"}},"channels":{"cbt_test":{"version":"4.10.1009.1","version_stats":"CBTTEST","server_status":"online","maintenance":false,"update":{"required":false,"minimum_version":"4.10.1001.1"}}}})";
 if(launchversion::Normalize(fixture,"Global",true).find("4.10.1002.1")==std::string::npos||launchversion::Normalize(fixture,"CBTTEST",true).find("4.10.1009.1")==std::string::npos||launchversion::Normalize(fixture,"CBT1",true)!=fail||launchversion::Normalize(R"({"schema_version":1,"version":"4.10.1002.1","version_stats":"Global"})","Global")!=fail)return 3;
 std::cout<<"Global/CBT independent parser + local version 9 PASS\n"<<g<<"\n"<<c<<"\n";return 0;}