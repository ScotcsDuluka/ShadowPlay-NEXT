#pragma once
// Ordered fragments intentionally remain in one translation unit during the safe extraction phase.
// This preserves the existing private globals, static linkage, callback order and thread ownership.
#include "OscHostCore.inc"
#include "../Rendering/LegacyGpuPipeline.inc"
#include "../Rendering/OscNativeGalleryPlayer.inc"
#include "../Communication/OscNodeOpenShareWatcher.inc"
#include "../Window/OscWindowServices.inc"
#include "../Rendering/LegacyCpuPresentation.inc"
#include "../Communication/OscHostApi.inc"
#include "../CEF/CefClientSupport.inc"
#if defined(OSC_NEXT_HOST_PROOF)
#include "../OscFramePublisher/NextD3D11FramePublisher/NextOwnedHostProof.h"
#endif
#if defined(OSC_NEXT_VISUAL_HOST_PROOF)
#include "../OscFramePublisher/NextD3D11FramePublisher/NextVisualHostProof.h"
#endif
#if defined(OSC_NEXT_VISUAL_SL_TEST)
#include "../OscFramePublisher/NextD3D11FramePublisher/NextVisualSlTest.h"
#endif
#include "../CEF/OscCefBrowser.inc"
#include "../Input/OscInputRouting.inc"
#include "../Window/OscWindowProcedure.inc"
#include "../Communication/OscLocalServices.inc"
#include "OscCefAppAndEntry.inc"
