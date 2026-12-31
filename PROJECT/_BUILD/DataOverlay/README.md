# NEXT Overlay Data

`data.json` is the persistent state document owned by `NEXT Backend`. `NEXT Helper`
is the only application-facing route to that backend; the Frontend does not write
this file directly.

The document uses this versioned envelope:

```json
{
  "schemaVersion": 1,
  "revision": 0,
  "values": {}
}
```

`values` contains Overlay settings. Writes use an expected revision to prevent
stale clients from silently replacing newer values. Updates are persisted through
a temporary file and atomic rename. Runtime-only state, such as whether the
overlay is currently open or focused, does not belong in this document.
