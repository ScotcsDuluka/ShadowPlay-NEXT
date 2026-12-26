# Native OSC UI route inventory (2026-12-25)
Scope: the supplied local NVIDIA Angular bundle and its three lazy frontend bundles. This inventory does not equal implemented hardware or cloud-service capability.

| Native route / surface | Local DEV behavior |
|---|---|
| sidebar/main-menu | All discovered local items shown, internal scroll when necessary. |
| sidebar/gallery, center-view/preview | Native empty gallery, no fake capture files. Preview requires a real file. |
| sidebar/browser | Native folder browser, playground paths only. |
| sidebar/settings/settings | Native menu with all local sections. |
| sidebar/settings/shortcuts | Native hotkey editor, real supported backend; hidden unsupported actions do not reserve keys. |
| sidebar/settings/hud | Native HUD settings. |
| sidebar/settings/notifications | Native notification UI plus existing OBS and Customize Notifier pages. |
| sidebar/settings/highlights | Native read-only capture switch and video settings link. |
| sidebar/settings/audio, video, storage | Native controls; playground device and capture data are not hardware facts. |
| sidebar/settings/debug | Native display-language selector. |
| sidebar/settings/overlay-settings | Owned native FPS settings page. |
| sidebar/game-profiles (owned) | Native main-menu list, running applications, shared details; real program and GPU preferences. |
| sidebar/instantReplay | Native replay page; no real media-provider claim. |
| sidebar/nvcamera/photo-mode, game-filters | Native no-game paths; no actual Ansel/PPE session. |
| sidebar/performance/performance-menu | Native stats and logging UI. |
| sidebar/performance/performance-metrics | View all remains accessible even when only a few metrics are present. |
| sidebar/performance/reflex-analyzer-menu | Native disabled controls for unavailable hardware. |
| sidebar/ngx/ngx-menu | Native three-state DLSS panel reads unavailable, no driver writes. |
| sidebar/gassist/gassist-settings | Native toggle and mode selector disabled; no AI provider, voice, install or telemetry call. |
| GFN-only general, system, gameplay | Cloud-client-specific account, streaming, clipboard and keyboard controls; not represented as local functionality. |
| nvcamera/client-area, gallery center-view auxiliary routes | Game input / preview infrastructure, not standalone local menu entries. |
| nv-ai-chatbox / nv-g-assist | Provider-owned interactive AI chat/voice surface, no local provider; not activated or simulated as real. |

Original vendor bytes remain unchanged. All transformed main and lazy bundles are exact-anchor and SHA-256 pinned in NEXT Helper. Test both presentation and actual runtime before claiming feature support.
