// launcher_supervisor.h - the C++ port of the Launcher's Main.vb
// supervision contract:
//   - base chain ALWAYS: NEXT Container User (per-user owner in the desktop
//     session) started if missing; the NEXT Container service is installed
//     separately and never started from here;
//   - ENGINE OVERLAY chain (config Overlay.EngineOverlayMode=true):
//     NEXT Container User owns NEXT Overlay Backend on :59015 and NEXT OSC on :59013;
//   - 1s status poll (Overlay API / Notifier API / NVIDIA API dots +
//     Flags\Ready) pushed to the page;
//   - config toggles Overlay.UseOverlayEnabled / Overlay.EngineOverlayMode
//     (single source of truth: config.json — user actions only);
//   - open_overlay via the hub wire frame;
//   - installer exit: UseOverlayEnabled=false + kill the family.
#ifndef LAUNCHER_SUPERVISOR_H_
#define LAUNCHER_SUPERVISOR_H_

#include <windows.h>

#include <string>

#include "launcher_json.h"

// Read-only package/process inventory. Process presence does not establish
// recording readiness, game attachment, or rendered Hook output.
struct LauncherModuleState {
  explicit LauncherModuleState(bool track_process = false)
      : process_tracking(track_process) {}

  bool installed = false;
  bool process_tracking = false;
  bool running = false;
};

struct LauncherModuleStates {
  LauncherModuleState capture{true};
  LauncherModuleState graphics{true};
  LauncherModuleState overlay{true};
  LauncherModuleState node_api{true}; // actual NEXT Backend
  LauncherModuleState overlay_helper{true};
  LauncherModuleState container{true};
  LauncherModuleState adapter{true};
  LauncherModuleState hook;
  LauncherModuleState ansel;
  LauncherModuleState helper{true};
  LauncherModuleState ffmpeg;
  LauncherModuleState config;
};

struct LauncherState {
  bool nv_api = false;        // "NVIDIA Backend" (TCP hub) running
  bool shadowplay = false;    // "NVIDIA ShadowPlay" running
  bool overlay_ready = false; // Flags\Ready marker exists
  bool notifier = false;      // "NVIDIA Notifier" running
  bool container = false;     // "NEXT Container User" (per-user owner) running
  bool web_helper = false;    // NEXT Overlay Backend and Helper are healthy
  bool cef_overlay = false;   // "NVIDIA Share" running (any lane)
  bool overlay_enabled = false;  // config Overlay.UseOverlayEnabled
  bool engine_overlay = true;    // sole CEF128 lane
  LauncherModuleStates modules;

  std::string ToJson() const;
};

class LauncherSupervisor {
 public:
  // Push callback invoked on the poll thread with the serialized state.
  typedef void (*PushFn)(const std::string& json);

  static LauncherSupervisor* Get();

  // Start the always-on base chain (NEXT Container User) and the poll
  // thread. With supervise=false (smoke/proof runs) nothing is started and
  // the poll still reports real process states.
  void Start(bool supervise, PushFn push);
  void Stop();

  // Actions (page commands). All idempotent.
  void StartBaseChain();
  void StartEngineOverlayChainAsync();  // prepare services; never shows overlay
  void StopCefOverlay();  // request input close through the control pipe; keep the presenter alive
  bool SendOpenOverlay();
  void InstallerExit();  // config reset + kill family (Main.vb RadioButton2)

  LauncherState Snapshot();

 private:
  LauncherSupervisor() = default;

  static unsigned long __stdcall PollTramp(void* self);
  static unsigned long __stdcall ChainTramp(void* self);
  void PollLoop();
  void StartEngineOverlayChain();

  volatile long stop_ = 0;
  HANDLE poll_thread_ = NULL;
  HANDLE chain_thread_ = NULL;
  PushFn push_ = NULL;
  bool supervise_ = false;
  std::string last_pushed_;
};

#endif  // LAUNCHER_SUPERVISOR_H_
