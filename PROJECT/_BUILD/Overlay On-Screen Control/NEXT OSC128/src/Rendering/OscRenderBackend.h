#pragma once
#include <cstdint>

namespace osc::rendering {

// The browser's Chromium surface type. Native CEF remains Native in both
// Desktop and Hook output modes. HookOSR is retained as a separate future path,
// but is not selected by the NativeTexture design.
enum class CefBackend : std::uint8_t {
    Unknown = 0,
    DesktopNative = 1,
    HookOSR = 2
};

enum class CefOutputTarget : std::uint8_t {
    DesktopHost = 0,
    GameHook = 1
};

struct CefBackendContract {
    CefBackend backend;
    CefOutputTarget output;
    bool windowless;
    bool sharedTexture;
    bool publishToHook;
    bool desktopHostPresentation;
    bool captureNativeFrameSink;
};

// Both output targets keep the same Native child-HWND browser. Hook mode
// additionally enables a GPU FrameSink capture whose DXGI texture is consumed
// synchronously by OnAcceleratedPaint and forwarded to the game bridge.
// This is a capture/export path, not a zero-copy replacement of Chromium's
// native HWND compositor surface.
constexpr CefBackendContract ResolveCefBackend(bool hookMode) noexcept {
    return hookMode
        ? CefBackendContract{
            CefBackend::DesktopNative, CefOutputTarget::GameHook,
            false, true, true, false, true}
        : CefBackendContract{
            CefBackend::DesktopNative, CefOutputTarget::DesktopHost,
            false, false, false, true, false};
}

const char* CefBackendName(CefBackend backend) noexcept;
bool RequiresBrowserRecreation(CefBackend active, CefBackend requested) noexcept;

} // namespace osc::rendering
