#pragma once
#include <cctype>
#include <string_view>
namespace osc {
// Crimson's OpenWindow sends a JSON boolean under payload (or at top level
// with older bridge versions). Missing flags must not be interpreted as
// an interactive request.
inline int PanelInputFlag(std::string_view request) {
    constexpr std::string_view name = "\"enableInput\"";
    auto p = request.find(name);
    if (p == std::string_view::npos) return -1;
    p += name.size();
    const auto ws = [&] { while (p < request.size() && std::isspace(static_cast<unsigned char>(request[p]))) ++p; };
    ws();
    if (p == request.size() || request[p++] != ':') return -1;
    ws();
    const auto tail = request.substr(p);
    const bool yes = tail.substr(0, 4) == "true";
    const bool no = tail.substr(0, 5) == "false";
    if (!yes && !no) return -1;
    p += yes ? 4 : 5;
    ws();
    if (p == request.size() || (request[p] != '}' && request[p] != ',')) return -1;
    return yes ? 1 : 0;
}
inline bool DesktopOwnsInput(bool openShare, bool panelAcknowledged) {
    return openShare && panelAcknowledged;
}
}