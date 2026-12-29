# Game Profiles

Native Angular settings child port of the retired ShadowPlay Game Profiles
module. Current NEXT Container owns GPU inventory, visible running-game
enumeration, persisted profiles, Windows Graphics preference backup,
verification and notifications. The page does not launch the retired backend
or require the optional standalone NEXT Graphics window.

- Uses the vendor Settings navigation, item button, dropdown, input, divider,
  Material actions, theme tokens and translated existing labels.
- Three native Angular routes: Game Profile (Add Program + all saved profiles), Running Programs (visible candidates and running saved profiles), and Details (name, path, GPU preference, bottom Add/Apply). Both entry routes hand off data to the same Details page. Native Back returns to its origin. Selecting a running app creates only a draft; the bottom Add confirms backend visibility and duplicate checks, saves the name/GPU choice and applies the Windows preference. Browse remains available in Running Programs. Rename, path, save-only, reset and confirmed removal are available under Details.
- Reads the manager once on entry or explicit refresh. Running game enumeration
  occurs only when opening Running programs or explicitly refreshing that list, never on a timer.
- Browse executable uses the Container's native picker; cancellation does
  not add anything. Save only persists the profile. Apply explicitly saves
  the selection and requests a verified Windows GPU preference change.
  System default removes the Windows preference. Remove requires two clicks
  and applies only to an existing profile.
- Reports the backend error, including partial success if save succeeds but
  apply fails. All requests carry the same-origin profile header. Destroying
  the page aborts unfinished client requests; already accepted server actions
  may complete, so re-entry reloads authoritative state.
- No vendored bundle or geometry modification. The pinned NativeUI manifest
  installs this route through NEXT Helper. No new capture or graphics polling.

The tests exercise native route compilation and use mocked API requests only;
no real GPU preference writes or live CEF validation are performed by the tests.
