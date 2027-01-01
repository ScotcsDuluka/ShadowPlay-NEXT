//! Render-mode decision for the overlay. Desktop is the external compositor
//! over the game window; Hook is drawn inside the game by the NEXT Hook. The
//! Container owns the decision. Hook is entered only for a Container-approved
//! attach of a pinned catalog game, and is kept only while the in-game
//! consumer keeps proving frames. Any lost proof falls back to Desktop.
use serde_json::{json, Value};
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};

// Time a pending attach may take to show its first proven frame.
const ATTACH_TTL: Duration = Duration::from_secs(10);
// A proven hook must keep proving frames at least this often.
const PROOF_TTL: Duration = Duration::from_secs(3);
const MAX_BODY: usize = 4096;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Preference {
    Auto,
    Desktop,
    Hook,
}
impl Preference {
    fn parse(text: &str) -> Option<Self> {
        match text {
            "auto" => Some(Self::Auto),
            "desktop" => Some(Self::Desktop),
            "hook" => Some(Self::Hook),
            _ => None,
        }
    }
    fn name(self) -> &'static str {
        match self {
            Self::Auto => "auto",
            Self::Desktop => "desktop",
            Self::Hook => "hook",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Mode {
    Desktop,
    HookPending,
    Hook,
}
impl Mode {
    fn name(self) -> &'static str {
        match self {
            Self::Desktop => "desktop",
            Self::HookPending => "hook-pending",
            Self::Hook => "hook",
        }
    }
}

// One running game process the Container approved for an attach.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Target {
    pub game_id: String,
    pub pid: u32,
}

struct State {
    preference: Preference,
    mode: Mode,
    target: Option<Target>,
    deadline: Option<Instant>,
    reason: &'static str,
    fallbacks: u64,
}
impl State {
    fn resting(reason: &'static str) -> Self {
        Self {
            preference: Preference::Auto,
            mode: Mode::Desktop,
            target: None,
            deadline: None,
            reason,
            fallbacks: 0,
        }
    }
    fn holds(&self, game_id: &str, pid: u32) -> bool {
        self.target
            .as_ref()
            .is_some_and(|t| t.game_id == game_id && t.pid == pid)
    }
    // Expiry always wins over a late event; the mode drops before it is read.
    fn expire(&mut self, now: Instant) {
        if self.deadline.is_some_and(|until| now >= until) {
            self.fall_back(match self.mode {
                Mode::Hook => "hook-proof-timeout",
                Mode::HookPending => "hook-attach-timeout",
                Mode::Desktop => "idle",
            });
        }
    }
    fn fall_back(&mut self, reason: &'static str) {
        if self.mode != Mode::Desktop {
            self.fallbacks += 1;
        }
        self.mode = Mode::Desktop;
        self.target = None;
        self.deadline = None;
        self.reason = reason;
    }
    fn snapshot(&self) -> Value {
        json!({"schemaVersion":1,"preference":self.preference.name(),"renderMode":self.mode.name(),
            "hookReady":self.mode==Mode::Hook,
            "target":self.target.as_ref().map(|t|json!({"gameId":t.game_id,"pid":t.pid})),
            "reason":self.reason,"fallbacks":self.fallbacks})
    }
}

struct Controller {
    state: Mutex<State>,
}
impl Controller {
    fn new() -> Self {
        Self {
            state: Mutex::new(State::resting("idle")),
        }
    }
    fn with<T>(&self, now: Instant, apply: impl FnOnce(&mut State, Instant) -> T) -> T {
        let mut state = self.state.lock().expect("render-mode state poisoned");
        state.expire(now);
        apply(&mut state, now)
    }
    // A user choice never enters Hook by itself; it only permits an attach.
    fn set_preference(&self, preference: Preference, now: Instant) {
        self.with(now, |state, _| {
            state.preference = preference;
            if preference == Preference::Desktop && state.mode != Mode::Desktop {
                state.fall_back("desktop-preferred");
            } else if state.mode == Mode::Desktop {
                state.reason = if preference == Preference::Desktop {
                    "desktop-preferred"
                } else {
                    "idle"
                };
            }
        });
    }
    fn attach_authorized(&self, game_id: &str, pid: u32, now: Instant) -> bool {
        self.with(now, |state, now| {
            if state.preference == Preference::Desktop {
                state.reason = "desktop-preferred";
                return false;
            }
            // One target at a time; PID 0 is not a running game process.
            if state.mode != Mode::Desktop || pid == 0 || game_id.is_empty() || game_id.len() > 128 {
                return false;
            }
            state.mode = Mode::HookPending;
            state.target = Some(Target {
                game_id: game_id.to_owned(),
                pid,
            });
            state.deadline = Some(now + ATTACH_TTL);
            state.reason = "await-consumer";
            true
        })
    }
    fn consumer_bound(&self, game_id: &str, pid: u32, now: Instant) -> bool {
        self.with(now, |state, now| {
            if !state.holds(game_id, pid) || state.mode != Mode::HookPending {
                return false;
            }
            state.deadline = Some(now + ATTACH_TTL);
            state.reason = "await-first-frame";
            true
        })
    }
    fn frame_proven(&self, game_id: &str, pid: u32, now: Instant) -> bool {
        self.with(now, |state, now| {
            if !state.holds(game_id, pid) || state.mode == Mode::Desktop {
                return false;
            }
            state.mode = Mode::Hook;
            state.deadline = Some(now + PROOF_TTL);
            state.reason = "hook-frame-proven";
            true
        })
    }
    fn lost(&self, game_id: &str, pid: u32, now: Instant, reason: &'static str) -> bool {
        self.with(now, |state, _| {
            if !state.holds(game_id, pid) || state.mode == Mode::Desktop {
                return false;
            }
            state.fall_back(reason);
            true
        })
    }
    fn status(&self, now: Instant) -> Value {
        self.with(now, |state, _| state.snapshot())
    }
}

fn controller() -> &'static Controller {
    static CURRENT: OnceLock<Controller> = OnceLock::new();
    CURRENT.get_or_init(Controller::new)
}

// Proof events reach the Container from the attach broker, not from callers
// of the loopback API: a page or another process cannot declare a hook ready.
#[allow(dead_code)] // bound/lost producers arrive with the broker pipe wiring
pub(super) fn attach_authorized(game_id: &str, pid: u32) -> bool {
    controller().attach_authorized(game_id, pid, Instant::now())
}
#[allow(dead_code)]
pub(super) fn consumer_bound(game_id: &str, pid: u32) -> bool {
    controller().consumer_bound(game_id, pid, Instant::now())
}
#[allow(dead_code)]
pub(super) fn frame_proven(game_id: &str, pid: u32) -> bool {
    controller().frame_proven(game_id, pid, Instant::now())
}
#[allow(dead_code)]
pub(super) fn proof_lost(game_id: &str, pid: u32) -> bool {
    controller().lost(game_id, pid, Instant::now(), "hook-proof-lost")
}
#[allow(dead_code)]
pub(super) fn target_exited(game_id: &str, pid: u32) -> bool {
    controller().lost(game_id, pid, Instant::now(), "target-exited")
}
pub(super) fn status() -> Value {
    controller().status(Instant::now())
}

pub(super) fn route(method: &str, path: &str, body: &[u8]) -> Option<(u16, Value)> {
    if !path.starts_with("/v1/overlay/render-mode") {
        return None;
    }
    if body.len() > MAX_BODY {
        return Some((413, json!({"error":"request-bounds"})));
    }
    Some(match (method, path) {
        ("GET", "/v1/overlay/render-mode") => (200, status()),
        ("POST", "/v1/overlay/render-mode") => match serde_json::from_slice::<Value>(body) {
            Ok(request) if request.is_object() => match request["preference"]
                .as_str()
                .and_then(Preference::parse)
            {
                Some(preference) => {
                    controller().set_preference(preference, Instant::now());
                    (200, status())
                }
                None => (400, json!({"error":"preference must be auto, desktop or hook"})),
            },
            _ => (400, json!({"error":"invalid-json"})),
        },
        _ => (404, json!({"error":"not-found"})),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const GAME: &str = "5minlab.smash-legends";
    const PID: u32 = 42;

    #[test]
    fn desktop_is_the_resting_mode_and_hook_needs_authorization() {
        let now = Instant::now();
        let mode = Controller::new();
        let resting = mode.status(now);
        assert_eq!(resting["renderMode"], "desktop");
        assert_eq!(resting["preference"], "auto");
        assert_eq!(resting["hookReady"], false);
        // Nothing but a Container-approved attach may start a hook.
        assert!(!mode.frame_proven(GAME, PID, now));
        assert!(!mode.consumer_bound(GAME, PID, now));
        assert_eq!(mode.status(now)["renderMode"], "desktop");
    }

    #[test]
    fn hook_lifecycle_requires_proof_from_the_same_target() {
        let now = Instant::now();
        let mode = Controller::new();
        mode.set_preference(Preference::Hook, now);
        assert_eq!(mode.status(now)["renderMode"], "desktop", "a preference alone never switches");
        assert!(mode.attach_authorized(GAME, PID, now));
        assert_eq!(mode.status(now)["renderMode"], "hook-pending");
        assert_eq!(mode.status(now)["hookReady"], false, "pending is not ready");
        assert_eq!(mode.status(now)["target"]["pid"], PID);
        // Another process cannot prove or bind this target.
        assert!(!mode.frame_proven(GAME, PID + 1, now));
        assert!(!mode.consumer_bound(GAME, PID + 1, now));
        assert!(!mode.attach_authorized(GAME, PID + 1, now), "one target at a time");
        assert!(mode.consumer_bound(GAME, PID, now));
        assert_eq!(mode.status(now)["reason"], "await-first-frame");
        assert!(mode.frame_proven(GAME, PID, now));
        let ready = mode.status(now);
        assert_eq!(ready["renderMode"], "hook");
        assert_eq!(ready["hookReady"], true);
        assert_eq!(ready["reason"], "hook-frame-proven");
        // Proof keeps the hook; its absence drops it back to Desktop.
        assert!(mode.frame_proven(GAME, PID, now + PROOF_TTL - Duration::from_millis(1)));
        assert_eq!(mode.status(now + PROOF_TTL - Duration::from_millis(1))["renderMode"], "hook");
        let dropped = mode.status(now + 2 * PROOF_TTL);
        assert_eq!(dropped["renderMode"], "desktop");
        assert_eq!(dropped["hookReady"], false);
        assert_eq!(dropped["reason"], "hook-proof-timeout");
        assert_eq!(dropped["fallbacks"], 1);
        assert!(dropped["target"].is_null());
    }

    #[test]
    fn attach_times_out_without_a_first_frame() {
        let now = Instant::now();
        let mode = Controller::new();
        assert!(mode.attach_authorized(GAME, PID, now));
        let bound = now + ATTACH_TTL / 2;
        assert!(mode.consumer_bound(GAME, PID, bound));
        let late = bound + ATTACH_TTL;
        assert_eq!(mode.status(late)["reason"], "hook-attach-timeout");
        assert!(!mode.frame_proven(GAME, PID, late), "a late frame cannot revive an expired attach");
    }

    #[test]
    fn desktop_preference_refuses_every_attach() {
        let now = Instant::now();
        let mode = Controller::new();
        mode.set_preference(Preference::Desktop, now);
        assert!(!mode.attach_authorized(GAME, PID, now));
        assert_eq!(mode.status(now)["reason"], "desktop-preferred");
        // Choosing Desktop while hooked returns at once.
        let hooked = Controller::new();
        assert!(hooked.attach_authorized(GAME, PID, now));
        assert!(hooked.frame_proven(GAME, PID, now));
        hooked.set_preference(Preference::Desktop, now);
        assert_eq!(hooked.status(now)["renderMode"], "desktop");
        assert_eq!(hooked.status(now)["fallbacks"], 1);
    }

    #[test]
    fn invalid_targets_exit_and_lost_proof_fall_back_at_once() {
        let now = Instant::now();
        let mode = Controller::new();
        assert!(!mode.attach_authorized(GAME, 0, now), "PID 0 is not a process");
        assert!(!mode.attach_authorized("", PID, now));
        // Events for an unknown target change nothing.
        assert!(!mode.frame_proven(GAME, PID, now));
        assert!(mode.attach_authorized(GAME, PID, now));
        assert!(mode.frame_proven(GAME, PID, now));
        assert!(mode.lost(GAME, PID, now, "hook-proof-lost"));
        assert_eq!(mode.status(now)["renderMode"], "desktop");
        assert!(mode.attach_authorized(GAME, PID, now));
        assert!(mode.lost(GAME, PID, now, "target-exited"));
        assert_eq!(mode.status(now)["reason"], "target-exited");
        assert_eq!(mode.status(now)["fallbacks"], 2);
    }

    #[test]
    fn routes_only_set_the_preference() {
        let get = route("GET", "/v1/overlay/render-mode", b"").unwrap();
        assert_eq!(get.0, 200);
        assert_eq!(get.1["schemaVersion"], 1);
        assert_eq!(get.1["hookReady"], false);
        let posted = route("POST", "/v1/overlay/render-mode", br#"{"preference":"hook"}"#).unwrap();
        assert_eq!(posted.0, 200);
        assert_eq!(posted.1["preference"], "hook");
        assert_eq!(posted.1["renderMode"], "desktop", "no route can switch to hook");
        assert_eq!(
            route("POST", "/v1/overlay/render-mode", br#"{"preference":"hook-pending"}"#).unwrap().0,
            400
        );
        assert_eq!(route("POST", "/v1/overlay/render-mode", b"no").unwrap().0, 400);
        assert_eq!(route("POST", "/v1/overlay/render-mode", &[0u8; MAX_BODY + 1]).unwrap().0, 413);
        assert_eq!(route("GET", "/v1/overlay/render-mode/other", b"").unwrap().0, 404);
        assert!(route("GET", "/v1/ontology/status", b"").is_none());
        // Restore the resting preference for other tests in this process.
        route("POST", "/v1/overlay/render-mode", br#"{"preference":"auto"}"#).unwrap();
    }
}
