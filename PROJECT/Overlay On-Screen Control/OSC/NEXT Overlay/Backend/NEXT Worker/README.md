# NEXT Worker

First event-driven workload: Game Profile manager snapshot. Runs as a sleeping Rust
worker thread owned by NEXT Backend (no extra process, polling, or persistent disk
cache). Actual OpenShare event/adoption schedules refresh once. Container USER is
the actual GPU manager. Helper keeps existing same-origin route and delegates the
manager and mutations to the authenticated internal Backend worker. Explicit running
program and picker calls remain on demand. Cache generation is invalidated by new
openings and mutations; failures are returned, never fabricated.
