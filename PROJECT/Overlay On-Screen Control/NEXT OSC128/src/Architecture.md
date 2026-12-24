# NEXT OSC128 Host Architecture

## Composition root
src/osc_main.cpp is the CEF/Win32 translation-unit entry. It includes
Base/OscHostAssembly.inc, which orders the extracted implementation fragments.

## Module ownership map
- Base/: configuration/runtime globals and CEF application/entry lifecycle.
- Rendering/: legacy desktop GPU/CPU paths plus the CEF output-target contract.
- Input/: mouse, keyboard, IME, focus and game-input forwarding.
- Communication/: local HTTP/toggle endpoints, CEF query and host API.
- Window/: native HWND, presentation visibility, display/focus/window procedure.
- CEF/: CEF client callbacks, browser lifecycle and DevTools helpers.

## Safe extraction note
The .inc fragments are deliberately included into the original translation unit
for this first pass. This preserves the current private/static symbol graph,
global ownership, callback ordering and thread affinity. They are not separate
compilation units yet. Promote a fragment to .cpp only after its dependencies
are replaced with explicit interfaces.

## Native output targets
- Desktop: CEF remains a Native child-HWND browser (SetAsChild). Native GPU frame
  capture is disabled; Chromium paints to the normal native surface.
- Hook Mode: the same Native child-HWND browser remains alive. A custom CEF
  Windows delegate starts a RenderWidgetHostViewBase::CreateVideoCapturer()
  using GPU-memory-buffer preference and forwards the DXGI shared handle through
  CefRenderHandler::OnAcceleratedPaint. The Host opens/copies that handle during
  the callback, then publishes its owned texture through the existing game frame
  bridge. Returning to Desktop sends a zero capture rate and stops the capturer.
- This does not create an OSR browser or require a browser recreation when only
  the output target changes.
- The Native FrameSink capture is an additional GPU capture/copy stage. It is not
  a direct or guaranteed zero-copy replacement of Chromium's native HWND/DWM
  presentation path. Runtime testing must verify hidden-window frame delivery,
  frame dimensions, adapter compatibility, latency and GPU cost.

## Build and validation boundary
- The Host's Native output-target switch compiles with the current CEF SDK.
- The custom Native FrameSink callback requires a rebuilt CEF 128 runtime.
- A Host-only build or the stock CEF runtime check does not validate the custom
  CEF callback. Do not deploy until the matching CEF build and runtime tests pass.
