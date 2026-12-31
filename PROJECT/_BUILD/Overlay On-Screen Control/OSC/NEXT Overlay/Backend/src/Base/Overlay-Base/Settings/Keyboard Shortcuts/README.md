# Keyboard Shortcuts

Uses the original NVIDIA native settings page and native chord editor. `hotkey-monitor.js` only owns the temporary page lifecycle lease. The UI's `GetHotkeyShortcut`, `SetHotkeyShortcut`, `ResetHotkeysToDefault`, `GetHotkeyMonitoring` and `SetHotkeyMonitoring` are forwarded by NEXT Helper to the token-protected NEXT Backend, never handled by NativeUI's mock state.

NEXT Backend recognizes the native action aliases, validates normalized Win32 Ctrl/Alt/Shift/Win + one main key, rejects reserved or duplicate chords, and atomically stores canonical action overrides under `values.hotkeys` in versioned DataOverlay. [] disables an optional binding; the OpenShare binding cannot be erased. Reset clears only hotkey overrides. No default chords were invented. Current deployment retains the existing PROJECT DataOverlay path.

The settings page pauses all global shortcut dispatch via an ephemeral 20-second renewable lease, not a persistent monitor setting. The lease is refreshed only while the native keyboard page exists, released on normal exit/pagehide and when Backend receives an explicit overlay close, and expires after renderer/session disconnect. The authoritative config cursor changes when editing starts/ends, and stale dispatch is rejected at Backend. NEXT SPHelper owns Windows registration, unregisters while editing, and waits for held modifier/main keys to release before re-registering. No key assignment executes the corresponding action. Unsupported actual feature providers remain unsupported; configuration and preview controls do not implement capture.

Runtime OS claims can still fail due to a chord already reserved by another program; a saved preference is not proof Windows granted registration. Verify the desired chord on the real desktop after an authorized build deployment. Do not test with synthetic live hotkeys during editing.

## Ordered editor and registrar

The owned native-keyboard-shortcuts.cjs modifies the native Angular shortcut component's local desktop handlers only. It reuses its existing selected class and text binding, previews Press any key then modifier order, emits on the first main-key down (not release), and updates the parent row optimistically while returning to confirmed data on save errors. The Backend retains modifier order, permits one/two modifiers for new assignments, normalizes left/right variants, and rejects duplicate physical Win32 chord sets. Existing legacy/default sequences remain readable. Async edit sequences prevent older writes from overriding newer ones within the page lease. The native row focus lifecycle no longer ends the page-wide hotkey pause.

NEXT SPHelper remains the sole Win32 RegisterHotKey dispatcher. A narrowly scoped in-memory WH_KEYBOARD_LL tracker observes only modifier and configured main-key transitions, verifies the ordered sequence using a one-shot event timestamp token, and rejects injected/repeated/stale or wrong-order events; no key text is logged or stored. The cursor and release-gating remain in force. Windows may still consume a physically registered chord whose press order is rejected, but no application action is fired. Real desktop hook-to-WM_HOTKEY behavior needs manual verification after deployment.

## Active versus dormant actions

Both Backend and SPHelper include the same repository policy,
`Common/next_hotkey_policy.rs`. Only local native editable rows with a
supported dispatch path reserve a physical chord: OpenShare, MicToggle,
FPS plus the four native PerfMon actions, recording/replay (RecordToggle,
DVRToggle, RecordSave), Screenshot, ModsUI, three ModsPreset actions, and
NvCameraUI. Native feature-dependent rows remain supported when exposed.

Legacy ModsToggle (including Shift+Alt+F3) and InstantReplayToggle (Alt+F6),
BroadcastToggle/Pause, CameraToggle, CommentsToggle, three CustomOverlay
switches, OcToolUIToggle and OverlayFocus have no current native local
Shortcuts row. PTT may have a conditional native row, but has no complete
key-down/key-up provider and cannot dispatch. These actions are dormant:
they never reserve a physical chord, register with SPHelper or dispatch.
GetHotkeyShortcut and stored legacy/dormant overrides remain readable for
compatibility, and the existing Reset operation still resets overrides
only when explicitly invoked. The effective HotkeyConfig emits dormant
actions as empty arrays, preventing even the older registrar's default
fallback from silently claiming them. An unsupported editor row may
still display its saved binding; it is not an active registration.
