# NEXT Backend

`NEXT Backend` owns the persistent Overlay Data document at
`PROJECT\DataOverlay\data.json`. It listens on loopback `127.0.0.1:59015`; it
does not bind to a remote interface.

| Route | Contract |
|---|---|
| `GET /health` | Reports Backend health and data schema version. |
| `GET /v1/overlay-data` | Returns `{ schemaVersion, revision, values }`. |
| `PUT /v1/overlay-data` | Replaces `values`; body requires `expectedRevision` and an object-valued `values`. |
| `PATCH /v1/overlay-data` | Shallow-merges the supplied top-level `patch`; body requires `expectedRevision`. |
| `GET /events?since=N` | Returns newer Crimson events; `X-Crimson-Wait: 1` enables bounded long polling. |
| `POST /Backend/v.1.0/ContainerEvents` | Validates and queues Container-owned events for the UI shim. |
| `GET /Backend/v.1.0/HotkeyConfig` | Returns the hotkey snapshot and revision cursor; `?after=<cursor>` long-polls for changes and returns `204` when unchanged. |
| `GET /Backend/v.1.0/OpenShare` | Returns `open` or `closed`; `X-SPN-OpenShare-Wait` enables bounded state polling. |
| `POST /Backend/v.1.0/OpenShare` | Sets/toggles OpenShare; requires `X-SPN-Overlay-Control`. |
| `POST /?hk=<Name>` | Queues a supported hotkey event; requires `X-SPN-Overlay-Control`. |

A stale `expectedRevision` returns `409` with the current revision. Writes are
size-limited and atomically replace the JSON file. Set
`NEXT_OVERLAY_DATA_FILE` to an absolute path to isolate a test or override the
default file. `NEXT_OVERLAY_CONTROL_TOKEN_FILE` points to the shared token used
for control routes; a missing or invalid token disables those actions.
