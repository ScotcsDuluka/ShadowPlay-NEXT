// Native local GFE Keyboard Shortcuts rows that have a dispatch path in NEXT.
// A known legacy binding is not necessarily an active/assignable OS chord.
// Keep the original user's configuration, but reserve and register only these
// actions. Extend this list only when adding a real native row and provider.
//
// PTT may appear on a native GFE row, but it needs key-down AND key-up;
// the current hotkey IPC cannot implement it, so PTT remains dormant.
pub(crate) const ACTIVE_ACTIONS: &[&str] = &[
    "OpenShare",
    "MicToggle",
    "FPS",
    "PMOCOverlayCycle",
    "PMOCOverlayVisibility",
    "PMOCLoggingToggle",
    "PMOCResetAverageMetrics",
    "RecordToggle",
    "DVRToggle",
    "RecordSave",
    "Screenshot",
    "ModsUI",
    "ModsPreset1",
    "ModsPreset2",
    "ModsPreset3",
    "NvCameraUI",
];

pub(crate) fn is_active(action: &str) -> bool {
    ACTIVE_ACTIONS.contains(&action)
}
