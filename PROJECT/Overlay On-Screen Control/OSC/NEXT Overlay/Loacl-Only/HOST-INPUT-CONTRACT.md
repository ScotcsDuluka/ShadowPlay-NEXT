# NEXT Overlay — Host and Input Contract

> Static inventory of host command identifiers and input/focus markers found in compiled JavaScript bundles, cross-checked against the local Crimson shim. Identifiers indicate integration surfaces; they do not prove every path is active in the current runtime.

- Generated: 2026-12-23T14:42:58.052Z
- Unique QUERY_* identifiers: **146**
- Bundle files scanned: **9**
- Components with explicit focus/spatial markers: **43**

## Host command groups

| Group | Unique command IDs |
|---|---:|
| Config / storage | 11 |
| General host / runtime | 29 |
| GFN streaming / client | 63 |
| HTTP service | 4 |
| Input / HID | 6 |
| IPC / backend | 4 |
| OSC host bridge | 7 |
| OSR / renderer | 5 |
| Window / host | 17 |

### Config / storage

- `QUERY_CACHE_SHARED_STORAGE`
- `QUERY_POST_CACHE_UPDATE_SHARED_STORAGE`
- `QUERY_READ_CONFIG`
- `QUERY_READ_GENERIC_CONFIG`
- `QUERY_READ_SHARED_STORAGE`
- `QUERY_READ_UPDATE_TICKET`
- `QUERY_REMOVE_FROM_GENERIC_CONFIG`
- `QUERY_REMOVE_FROM_SHARED_STORAGE`
- `QUERY_WRITE_CONFIG`
- `QUERY_WRITE_GENERIC_CONFIG`
- `QUERY_WRITE_SHARED_STORAGE`

### General host / runtime

- `QUERY_BROWSER_INFO`
- `QUERY_BROWSE_DIRECTORY`
- `QUERY_DELETE_COOKIES`
- `QUERY_DEVICE_ID`
- `QUERY_DNS`
- `QUERY_FULLSCREEN_STATE`
- `QUERY_IS_4K_RECORDING_FALLBACK_AVAILABLE`
- `QUERY_IS_APPLICATION_INSTALLED`
- `QUERY_IS_APPLICATION_RUNNING`
- `QUERY_IS_CEF_GPU_MODE_SUPPORTED`
- `QUERY_IS_UI_REFRESHED`
- `QUERY_LAST_INSTALLER_STATUS`
- `QUERY_LISTEN_TO_LOAD_EVENTS`
- `QUERY_LOAD_STRING_TABLE`
- `QUERY_RECORDING_TRANSCODE_SUPPORT`
- `QUERY_REGISTER_APPLICATION_LIFETIME_EVENTS_CALLBACK`
- `QUERY_REGISTER_WINDOW_EVENTS_CALLBACK`
- `QUERY_REQUEST_USER_ATTENTION`
- `QUERY_RESTART_APP`
- `QUERY_SET_MIC_RECORDING_ENABLED`
- `QUERY_SET_SYSTEM_THEME_TO_BROWSER_WINDOW`
- `QUERY_SHOULD_DEFAULT_ENABLE_MIC`
- `QUERY_STREAMER_INSTALL`
- `QUERY_STREAMER_LAUNCH`
- `QUERY_STREAMING_CODEC_NOTIFICATION`
- `QUERY_STREAMING_L4S_STATE_NOTIFICATION`
- `QUERY_TIME_INFO`
- `QUERY_TOGGLE_ISSO_STATS`
- `QUERY_TOKEN`

### GFN streaming / client

- `QUERY_GFN_AUTH_AV_DEVICES`
- `QUERY_GFN_CALCULATE_DATA_USAGE`
- `QUERY_GFN_CANCEL`
- `QUERY_GFN_CLEANUP`
- `QUERY_GFN_GET_ACTIVE_SESSIONS`
- `QUERY_GFN_GET_AUTO_RESOLUTION`
- `QUERY_GFN_GET_CONNECTED_GAMEPADS`
- `QUERY_GFN_GET_DISPLAY_MODE`
- `QUERY_GFN_GET_KEYBOARD_LAYOUT`
- `QUERY_GFN_GET_MAG_FILTER_SUPPORT`
- `QUERY_GFN_GET_MAG_FILTER_SUPPORT_LIST`
- `QUERY_GFN_GET_MIC_STATE`
- `QUERY_GFN_GET_PLATFORM_CLOUD_GSYNC_CAPABILITIES`
- `QUERY_GFN_GET_SERIALIZED_DEVICE_CAPABILITIES`
- `QUERY_GFN_GET_SESSION_INFO`
- `QUERY_GFN_GET_STREAM_STATS`
- `QUERY_GFN_GET_STREAM_VOLUME`
- `QUERY_GFN_GET_UNIFIED_API_VERSION`
- `QUERY_GFN_GET_VSYNC_AUTO_DISABLE_THRESHOLD_DISPLAY_HZ`
- `QUERY_GFN_GET_VSYNC_AUTO_DISABLE_THRESHOLD_FPS`
- `QUERY_GFN_IS_PLATFORM_SUPPORTS_HDR_STREAMING`
- `QUERY_GFN_IS_PLATFORM_SUPPORT_FPS`
- `QUERY_GFN_IS_VSYNC_TOGGLE_SUPPORTED`
- `QUERY_GFN_LATENCY_BASED_ROUTING`
- `QUERY_GFN_LOGIN_STATUS`
- `QUERY_GFN_PAUSE_STREAMING`
- `QUERY_GFN_PLATFORM_GET_MAXBITRATE_ARRAY`
- `QUERY_GFN_PREFETCH_DEVICE_CAPABILITIES`
- `QUERY_GFN_PREPARE`
- `QUERY_GFN_REGISTER_CALLBACK`
- `QUERY_GFN_REGISTER_GAMEPAD_CHANGE_CALLBACK`
- `QUERY_GFN_REGISTER_GAMEPAD_EVENT_CALLBACK`
- `QUERY_GFN_REGISTER_HDR_STATUS`
- `QUERY_GFN_REGISTER_MIC_CALLBACK`
- `QUERY_GFN_REGISTER_ON_IME_WINDOW_CLOSED`
- `QUERY_GFN_REGISTER_ON_IME_WINDOW_OPENED`
- `QUERY_GFN_REGISTER_ON_KEYBOARD_LAYOUT_CHANGED`
- `QUERY_GFN_RESUME`
- `QUERY_GFN_SEND_CLIPBOARD_UPDATE`
- `QUERY_GFN_SEND_KEY_EVENT_TO_STREAMER`
- `QUERY_GFN_SEND_UNICODE`
- `QUERY_GFN_SET_ADAPTIVE_FRAME_PACING_ENABLED`
- `QUERY_GFN_SET_AUTH_INFO`
- `QUERY_GFN_SET_AUTH_TOKEN`
- `QUERY_GFN_SET_DRC_DFC_STATE`
- `QUERY_GFN_SET_KEYBOARD_LAYOUT`
- `QUERY_GFN_SET_MAG_FILTER`
- `QUERY_GFN_SET_MAG_FILTER_SHARPNESS`
- `QUERY_GFN_SET_MIC_STATE`
- `QUERY_GFN_SET_PREFETCHED_SETTINGS`
- `QUERY_GFN_SET_STREAMING_L4S_STATE`
- `QUERY_GFN_SET_STREAMING_MAX_BITRATE`
- `QUERY_GFN_SET_STREAM_VOLUME`
- `QUERY_GFN_SET_VSYNC_ENABLED`
- `QUERY_GFN_START`
- `QUERY_GFN_START_STREAMING`
- `QUERY_GFN_STOP`
- `QUERY_GFN_TOGGLE_INTERNAL_STATS`
- `QUERY_GFN_TOGGLE_JOYSTICK_MOUSE`
- `QUERY_GFN_UPDATE_AD_STATE`
- `QUERY_GFN_UPDATE_EVENT_INFO_GUIDS`
- `QUERY_GFN_UPDATE_REMOTE_CONFIG`
- `QUERY_GFN_UPDATE_STREAMING_SETTINGS`

### HTTP service

- `QUERY_HTTPSERVER_REDIRECTRESPONSE`
- `QUERY_HTTPSERVER_START`
- `QUERY_HTTPSERVER_STOP`
- `QUERY_HTTP_REQUEST`

### Input / HID

- `QUERY_GET_GAMEPAD_BITMAP`
- `QUERY_KEYBOARD_MOUSE_CONNECTED`
- `QUERY_SET_CLIENT_SUPPORTS_VIRTUAL_GAMEPAD`
- `QUERY_SET_SUPPORTED_HID_TYPES`
- `QUERY_SYNTHESIZE_CLICK_EVENT`
- `QUERY_UPDATE_VIRTUAL_GAMEPAD_INPUT`

### IPC / backend

- `QUERY_IPC_EXTENSION_MESSAGE`
- `QUERY_IPC_MODULES_ACTIVE_NOTIFICATION`
- `QUERY_IPC_POP_MESSAGE`
- `QUERY_IPC_PUSH_MESSAGE`

### OSC host bridge

- `QUERY_OSC_DISPLAY_IS_DESKTOP_MODE`
- `QUERY_OSC_DROP_URL`
- `QUERY_OSC_REGISTER_CLOSE_EVENT`
- `QUERY_OSC_REGISTER_RESIZE_EVENT`
- `QUERY_OSC_SET_CURSOR_INFO`
- `QUERY_OSC_SET_DISPLAY_RECTS`
- `QUERY_OSC_SET_PAINTING`

### OSR / renderer

- `QUERY_OSR_CHECK_KEYPRESS_COMBINATION`
- `QUERY_OSR_REGISTER_KEYPRESS`
- `QUERY_OSR_REGISTER_KEYPRESS_CALLBACK`
- `QUERY_OSR_SET_OVERLAY_RESOLUTION`
- `QUERY_OSR_UNREGISTER_KEYPRESS`

### Window / host

- `QUERY_WIN_ALLOW_CLOSE`
- `QUERY_WIN_ALLOW_SET_FOREGROUND`
- `QUERY_WIN_CLOSE`
- `QUERY_WIN_CLOSE_OSC`
- `QUERY_WIN_CLOSE_OSR`
- `QUERY_WIN_COPY_TO_CLIPBOARD`
- `QUERY_WIN_DIR_INFO`
- `QUERY_WIN_FOCUS`
- `QUERY_WIN_KB_MESSAGE`
- `QUERY_WIN_MAXIMIZE`
- `QUERY_WIN_MINIMIZE`
- `QUERY_WIN_OPEN_OSC`
- `QUERY_WIN_OPEN_OSR`
- `QUERY_WIN_RECT`
- `QUERY_WIN_RESTORE`
- `QUERY_WIN_RESTORE_FROM_FULLSCREEN`
- `QUERY_WIN_TASKBAR_PROGRESS`

## Input / HID / focus command subset

These are the host-facing identifiers most relevant to pointer, keyboard, gamepad and overlay focus integration.

- `QUERY_GET_GAMEPAD_BITMAP`
- `QUERY_GFN_GET_CONNECTED_GAMEPADS`
- `QUERY_GFN_GET_KEYBOARD_LAYOUT`
- `QUERY_GFN_REGISTER_GAMEPAD_CHANGE_CALLBACK`
- `QUERY_GFN_REGISTER_GAMEPAD_EVENT_CALLBACK`
- `QUERY_GFN_REGISTER_ON_KEYBOARD_LAYOUT_CHANGED`
- `QUERY_GFN_SET_KEYBOARD_LAYOUT`
- `QUERY_KEYBOARD_MOUSE_CONNECTED`
- `QUERY_OSC_SET_CURSOR_INFO`
- `QUERY_OSR_CHECK_KEYPRESS_COMBINATION`
- `QUERY_OSR_REGISTER_KEYPRESS`
- `QUERY_OSR_REGISTER_KEYPRESS_CALLBACK`
- `QUERY_OSR_UNREGISTER_KEYPRESS`
- `QUERY_SET_CLIENT_SUPPORTS_VIRTUAL_GAMEPAD`
- `QUERY_SET_SUPPORTED_HID_TYPES`
- `QUERY_SYNTHESIZE_CLICK_EVENT`
- `QUERY_UPDATE_VIRTUAL_GAMEPAD_INPUT`
- `QUERY_WIN_FOCUS`
- `QUERY_WIN_KB_MESSAGE`

## Focus and spatial-navigation markers

| Marker | Bundle occurrences |
|---|---:|
| `nvSpatialNavigationContainer` | 19 |
| `nvTrapFocus` | 17 |
| `nvCaptureRestoreFocus` | 10 |
| `captureFocusForChild` | 11 |
| `cdkMonitorElementFocus` | 9 |
| `cdkFocusInitial` | 9 |
| `cdkFocusRegionStart` | 0 |
| `cdkFocusRegionEnd` | 0 |
| `focusEnabled` | 18 |
| `tabindex` | 102 |
| `rotaryButtonSub` | 8 |
| `nvSpatialNavigation` | 31 |

## Components using explicit input/focus markers

| Component | Markers found |
|---|---|
| `app-filter-section` | `tabindex` |
| `app-game-filters` | `tabindex` |
| `app-root` | `cdkFocusInitial`, `tabindex` |
| `gfn-ecom-dialog` | `nvTrapFocus` |
| `gfn-join-now` | `nvCaptureRestoreFocus`, `nvSpatialNavigation`, `nvSpatialNavigationContainer` |
| `gfn-login-bridge-state` | `nvTrapFocus` |
| `gfn-membership-not-updated` | `nvCaptureRestoreFocus`, `nvSpatialNavigation`, `nvSpatialNavigationContainer` |
| `gfn-membership-refresh-error` | `nvCaptureRestoreFocus`, `nvSpatialNavigation`, `nvSpatialNavigationContainer` |
| `gfn-membership-update-progress` | `nvCaptureRestoreFocus`, `nvSpatialNavigation`, `nvSpatialNavigationContainer` |
| `gfn-network-completed` | `tabindex` |
| `gfn-network-dialog-state` | `nvSpatialNavigation`, `nvSpatialNavigationContainer` |
| `gfn-network-test` | `nvCaptureRestoreFocus`, `nvSpatialNavigation`, `nvSpatialNavigationContainer`, `nvTrapFocus` |
| `gfn-network-test-error` | `cdkFocusInitial` |
| `gfn-nw-test-button-placer` | `cdkFocusInitial`, `tabindex` |
| `gfn-oobe-welcome` | `nvSpatialNavigation`, `nvSpatialNavigationContainer`, `nvTrapFocus`, `tabindex` |
| `gfn-playtestlive-feedbackhig` | `tabindex` |
| `gfn-playtime-not-updated` | `nvCaptureRestoreFocus`, `nvSpatialNavigation`, `nvSpatialNavigationContainer` |
| `gfn-playtime-update-progress` | `nvCaptureRestoreFocus`, `nvSpatialNavigation`, `nvSpatialNavigationContainer` |
| `gfn-uds-ui` | `cdkMonitorElementFocus`, `nvSpatialNavigation`, `nvTrapFocus` |
| `igo-general` | `tabindex` |
| `nv-dropdown` | `cdkMonitorElementFocus` |
| `nv-folder-browser` | `tabindex` |
| `nv-gallery-item` | `tabindex` |
| `nv-hig-bottom-sheet` | `nvSpatialNavigation`, `nvSpatialNavigationContainer`, `nvTrapFocus` |
| `nv-hig-carousel` | `cdkFocusInitial`, `nvSpatialNavigation` |
| `nv-hig-dialog` | `nvSpatialNavigation`, `nvSpatialNavigationContainer`, `nvTrapFocus`, `tabindex` |
| `nv-hig-fullpage-dialog` | `nvTrapFocus`, `tabindex` |
| `nv-hig-list-insert` | `cdkFocusInitial`, `tabindex` |
| `nv-hig-list-item-trail` | `cdkFocusInitial`, `cdkMonitorElementFocus` |
| `nv-hig-marquee` | `nvSpatialNavigation`, `tabindex` |
| `nv-hig-progress-circular` | `tabindex` |
| `nv-hig-rotary` | `cdkFocusInitial`, `cdkMonitorElementFocus`, `tabindex` |
| `nv-hig-sidebar` | `nvSpatialNavigation`, `tabindex` |
| `nv-hig-slider` | `tabindex` |
| `nv-hig-three-quarter-sheet` | `focusEnabled`, `nvSpatialNavigation`, `nvSpatialNavigationContainer`, `nvTrapFocus` |
| `nv-information-dialog` | `nvSpatialNavigation`, `nvSpatialNavigationContainer`, `nvTrapFocus` |
| `nv-input` | `focusEnabled`, `rotaryButtonSub`, `tabindex` |
| `nv-item-button` | `focusEnabled`, `rotaryButtonSub`, `tabindex` |
| `nv-keyboard` | `nvSpatialNavigation`, `nvSpatialNavigationContainer`, `nvTrapFocus` |
| `nv-rotary` | `cdkMonitorElementFocus`, `rotaryButtonSub`, `tabindex` |
| `nv-shortcut` | `tabindex` |
| `nv-sidebar` | `captureFocusForChild`, `nvSpatialNavigation`, `nvSpatialNavigationContainer` |
| `nv-survey` | `nvTrapFocus` |

## Angular event instruction names

Counts below are static instruction occurrences across bundles, not measured user input events.

| Event | Instruction occurrences |
|---|---:|
| `agreeButtonClick` | 1 |
| `animationend` | 1 |
| `backdropClick` | 1 |
| `blur` | 1 |
| `@bodyExpansion.done` | 1 |
| `cdkDragEnded` | 1 |
| `cdkObserveContent` | 2 |
| `change` | 35 |
| `changed` | 9 |
| `changedSelection` | 1 |
| `click` | 144 |
| `clicked` | 72 |
| `close` | 2 |
| `closeButtonClicked` | 3 |
| `created` | 1 |
| `dblclick` | 1 |
| `error` | 1 |
| `focus` | 9 |
| `focusin` | 1 |
| `@higSidebarOpacityAnimation.done` | 1 |
| `indexFocused` | 1 |
| `input` | 11 |
| `keydown` | 12 |
| `keydown.arrowleft` | 2 |
| `keydown.escape` | 1 |
| `keyup.esc` | 1 |
| `leftPositionChange` | 1 |
| `load` | 4 |
| `loadeddata` | 1 |
| `menuOpened` | 1 |
| `mousedown` | 6 |
| `mouseenter` | 4 |
| `mouseleave` | 1 |
| `mouseover` | 1 |
| `multiSelectMode` | 1 |
| `ngModelChange` | 36 |
| `_onCentered` | 1 |
| `onClosed` | 1 |
| `opened` | 2 |
| `orientationchange` | 1 |
| `primaryButtonClick` | 1 |
| `primaryButtonClicked` | 5 |
| `rzStart` | 1 |
| `scroll` | 2 |
| `scrolledIndexChange` | 1 |
| `selectedItemChange` | 4 |
| `selectionChange` | 3 |
| `selectionChanged` | 36 |
| `shortcutData` | 1 |
| `stringChange` | 2 |
| `submit` | 2 |
| `swipeleft` | 1 |
| `textChange` | 10 |
| `@transformPanel.done` | 1 |
| `@translateTab.start` | 1 |
| `tryAgain` | 2 |
| `valueChange` | 27 |

## Crimson shim routing boundary

- QUERY_IPC_EXTENSION_MESSAGE is intercepted by crimson-shim.js and routed through the NEXT Helper HTTP bridge to NEXT Backend.
- Non-IPC commands are forwarded to the original native cefQuery when CEF provides it. The harness mock is a fallback for tests, not a production host replacement.
- Persistent IPC subscriptions register a callback and receive subsequent events through the NEXT Helper /__crimson/events long-poll route; replacing them with one-shot requests would break state updates.
- Overlay page open/close intent is delivered through the persistent ShareServer window-state listener as overlayToggle/dismiss.

| Shim capability | Static code evidence |
|---|---|
| IPC interception | Found |
| Native CEF fallback | Found |
| Persistent long-poll | Found |
| Persistent request registration | Found |
| Page open/close action bridge | Found |

## Custom UI constraints

- Preserve focus capture/restoration and spatial navigation when replacing page content inside the existing sidebar shell.
- A full-screen transparent root is not itself an interactive surface. Preserve explicit pointer ownership on child surfaces and verify hit-testing in CEF.
- Pointer, keyboard, gamepad and rotary paths are separate input modes. Do not assume browser DOM focus alone covers gamepad navigation.
- Preserve native window focus and keyboard-message commands when the overlay is shown over a game.
- Do not route native host commands through the adapter unless the command is explicitly part of the IPC extension channel.
- The list of QUERY_* identifiers is descriptive; payload schemas and runtime success still require host-level testing.

## Validation status

- Completed: static scan of all JavaScript bundles and shim routing contract.
- Not completed: live CEF key/pointer/gamepad input tests, host command response tests, focus restore after route/dialog, or fullscreen game regression.
