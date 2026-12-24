# Archived Node Adapter Tests

`adapter.test.cjs` is retained as historical test evidence for the previous Node-based `NEXT Overlay Adapter` implementation.

That adapter is not present in the current NEXT Overlay layout. The active runtime now uses NEXT Helper (Rust HTTP/IPC bridge) and NEXT Backend (Rust data/event service), so this suite is intentionally outside `Backend/src/tests` and is not part of the active test command.

Do not restore the retired adapter just to make this archived test pass. Port individual assertions into Helper/Backend tests only when the equivalent current contract is verified.
