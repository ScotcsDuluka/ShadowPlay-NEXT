# ShadowPlay NEXT — application structure / แผนผังโครงสร้างแอป

อัปเดต 13 พฤศจิกายน 2569 เอกสารนี้เป็นแผนที่จุดเริ่มต้นของแอป รวมขอบเขตเจ้าของระบบ หน้าที่ของแต่ละชั้น และทางไปยังคู่มือของเจ้าของแต่ละส่วน

Updated 13 November 2026. This is the single-entry map for the project, not a release certification. A visible UI, source file, or feature flag does not prove the feature is live or fully compatible.

โครงสร้างนี้เป็นแผนที่ Source เพื่อช่วยนำทาง ไม่ใช่ใบรับรองความพร้อมใช้งานจริง

## 1. Product overview / ภาพรวม

ShadowPlay NEXT กำลังสร้างระบบใหม่โดยแบ่งเป็นหลายชั้น:

- Launcher and user entry points
- Overlay UI and native host surfaces
- Node/API backend and local service integration
- Container orchestration and runtime relay
- Capture engine and Duluka session ownership
- GPU, adapter, and hook integration
- Config, build, and documentation ownership

Repository แบ่งตามความรับผิดชอบ เพื่อให้ตรวจและพัฒนาแต่ละระบบแยกจากกันได้

The Duluka Account Portal is maintained in a separate repository; it is not part of this desktop runtime tree. See the account links in the [documentation index](README.md).

## 2. Primary app layers / ชั้นหลักของแอป

### A. Launcher and product shell

Owner: `Project/Launcher.Cef/`

Responsibilities:
- bootstrap the application shell
- expose the main UI and module catalog
- trigger runtime actions and status requests
- present read-only module state and app health indicators

Key docs:
- [Project README](../README.md)
- [Launcher README](../Project/Launcher.Cef/README.md)
- [Launcher Modules README](../Project/Launcher.Cef/Modules/README.md)

### B. Overlay UI and native host

Owner: `Project/Overlay On-Screen Control/`

Responsibilities:
- present the in-game overlay UI
- maintain host window lifecycle and rendering
- route UI interaction into native/runtime logic
- separate CEF/HTML presentation from native host execution

Key paths:
- `Project/Overlay On-Screen Control/NVIDIA OSC/`
- `Project/Overlay On-Screen Control/NVIDIA NodeAPI/`
- `Project/Overlay On-Screen Control/NVIDIA NodeAPI/osc/`

Key docs:
- [Overlay overview](../Project/Overlay%20On-Screen%20Control/README.md)
- [Native OSC Host](../Project/Overlay%20On-Screen%20Control/NVIDIA%20OSC/README.md)
- [NodeAPI](../Project/Overlay%20On-Screen%20Control/NVIDIA%20NodeAPI/README.md)
- [OSC UI](../Project/Overlay%20On-Screen%20Control/NVIDIA%20NodeAPI/osc/README.md)

### C. Runtime orchestration and command bridge

Owner: `Project/NVIDIA Container/` + `Project/Overlay On-Screen Control/NVIDIA NodeAPI/`

Responsibilities:
- receive UI commands and state requests
- coordinate hotkeys, process handling, and game runtime awareness
- relay capture requests to the capture worker
- enforce request validation and security boundaries

Key paths:
- `Project/NVIDIA Container/`
- `Project/NVIDIA Container/NVIDIA ShadowPlay Helper/`
- `Project/Overlay On-Screen Control/NVIDIA NodeAPI/index.js`
- `Project/Overlay On-Screen Control/NVIDIA NodeAPI/shims/`

Key docs:
- [Container README](../Project/NVIDIA%20Container/README.md)
- [Config ownership matrix](CONFIG_OWNERSHIP_MATRIX.md)
- [Config runtime contract](CONFIG_RUNTIME_CONTRACT.md)

### D. Capture engine and Duluka session ownership

Owner: `Project/NVIDIA Capture/` + `Project/NVIDIA Capture/EngineCapture/Duluka Capture/`

Responsibilities:
- manage recording worker lifecycle
- own the actual capture session state, timing, and output surface
- separate capture-source choice from encoder choice
- maintain output mux and recording integrity boundaries

Core rule:
- One Duluka RecordingSession owns the session clock, output surface, selected encoder, and output mux.
- Desktop and Fullscreen Exclusive capture APIs are independent source choices feeding the same session.

Key docs:
- [Canonical contract](architecture/SESSION-CENTRIC-RECORDING-CONTRACT.md)
- [Thai contract](architecture/SESSION-CENTRIC-RECORDING-TH.md)
- [NVIDIA Capture](../Project/NVIDIA%20Capture/README.md)
- [Duluka Capture](../Project/NVIDIA%20Capture/EngineCapture/Duluka%20Capture/README.md)

### E. GPU adapter / hook / rendering bridge

Owner: `Project/NVIDIA Adapter/`

Responsibilities:
- manage native render and game-bridge integration
- provide Hook/Adapter boundaries for D3D/DXGI and related capture paths
- maintain the pipe between overlay host and game-side render flow
- separate GPU preference / adapter state from engine capture ownership

Key paths:
- `Project/NVIDIA Adapter/OSC Adapter/`
- `Project/NVIDIA Adapter/OSC Adapter/Duluka Hook/`
- `Project/NVIDIA Adapter/Ansel Adapter/`
- `Project/NVIDIA Graphics/`

Key docs:
- [NVIDIA Adapter](../Project/NVIDIA%20Adapter/README.md)
- [OSC Adapter](../Project/NVIDIA%20Adapter/OSC%20Adapter/README.md)
- [Duluka Hook](../Project/NVIDIA%20Adapter/OSC%20Adapter/Duluka%20Hook/README.md)
- [NVIDIA Graphics](../Project/NVIDIA%20Graphics/README.md)

### F. Config, build, and media tooling

Owner paths: `Project/NVIDIA Config/`, `Project/FFmpeg/`, `Project/build.bat`, and `Scripts/`.

Responsibilities:
- provide runtime policy/config inputs with explicit owners
- build and stage selected modules through repository build scripts
- supply media tools used by capture engines

Key docs:
- [NVIDIA Config](../Project/NVIDIA%20Config/README.md)
- [Config ownership matrix](CONFIG_OWNERSHIP_MATRIX.md)
- [Build/deploy policy](BUILD-DEPLOY-POLICY.md)
- [FFmpeg integration](../Project/FFmpeg/README.md)

## 3. End-to-end flow

```mermaid
flowchart LR
    UI[OSC UI / Launcher] --> API[NodeAPI backend]
    API --> CT[Container runtime]
    CT --> CAP[NVIDIA Capture / Worker]
    CAP --> SES[Duluka RecordingSession]
    SES --> OUT[MP4 / mux output]

    HOST[Native OSC Host] --> HOOK[Adapter / Hook / GPU bridge]
    HOOK --> GAME[Game or desktop surface]
    UI -->|status / request| HOST
```

Important boundary:
- The overlay rendering path and the recording pipeline are not the same flow.
- The presence of a hook, UI control, or feature flag is not proof that capture or recording is working in production.

## 4. Documentation map

| Area | Primary docs |
|---|---|
| Project overview | `README.md`, `README.th.md` |
| Documentation hub | `docs/README.md` |
| App structure map | `docs/APP-STRUCTURE.md` |
| Architecture contracts | `docs/architecture/SESSION-CENTRIC-RECORDING-CONTRACT.md` |
| Config ownership | `docs/CONFIG_OWNERSHIP_MATRIX.md`, `docs/CONFIG_RUNTIME_CONTRACT.md` |
| Build policy | `docs/BUILD_PROTOCOL.md`, `docs/BUILD-DEPLOY-POLICY.md` |
| Project directory map | `Project/PROJECT-MAP.md` |
| Source ownership | `docs/REPO-ORGANIZATION.md` |
| Capture engine | `Project/NVIDIA Capture/README.md` |
| Container runtime | `Project/NVIDIA Container/README.md` |
| Overlay system | `Project/Overlay On-Screen Control/README.md` |
| Launcher | `Project/Launcher.Cef/README.md` |
| Graphics and adapter | `Project/NVIDIA Graphics/README.md`, `Project/NVIDIA Adapter/README.md` |

## 5. Working rule for this repo

- Keep source ownership separate from runtime proof.
- Read the exact subsystem README before modifying it.
- Treat dated test results as evidence for that revision only.
- Treat the canonical session contract as the source-of-truth for capture/session architecture.
- Separate code changes, build verification, deploy state, and live runtime validation.

## 6. Recommended reading order

If you are new to the repo, start in this order:

1. `README.md`
2. `docs/APP-STRUCTURE.md`
3. `Project/PROJECT-MAP.md`
4. `docs/architecture/SESSION-CENTRIC-RECORDING-CONTRACT.md`
5. subsystem README for the area you are working on

This keeps the map stable even while the repo continues to evolve.
