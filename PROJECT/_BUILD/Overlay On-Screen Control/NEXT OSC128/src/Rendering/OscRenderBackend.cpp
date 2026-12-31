#include "OscRenderBackend.h"
namespace osc::rendering {
const char* CefBackendName(CefBackend backend) noexcept {
    switch (backend) {
    case CefBackend::DesktopNative: return "desktop-native";
    case CefBackend::HookOSR: return "hook-osr";
    default: return "unknown";
    }
}
bool RequiresBrowserRecreation(CefBackend active, CefBackend requested) noexcept {
    return active != requested;
}
} // namespace osc::rendering