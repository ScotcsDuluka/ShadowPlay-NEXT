# NEXT Worker

First event-driven workload: Game Profile manager snapshot. Runs as a sleeping Rust
worker thread owned by NEXT Backend (no extra process, polling, or persistent disk
cache). Actual OpenShare event/adoption schedules refresh once. Container USER is
the actual GPU manager. Helper keeps existing same-origin route and delegates the
manager and mutations to the authenticated internal Backend worker. Explicit running
program and picker calls remain on demand. Cache generation is invalidated by new
openings and mutations; failures are returned, never fabricated.

## ApplicationOntology
The Backend-owned worker checks the public version on startup, on an explicit request, and opportunistically on confirmed Overlay opening (30-minute successful check TTL; 60-second failure retry; single flight). Container User owns local catalog and cache. Newer artifacts use the fixed HTTPS endpoint, bounded exact bytes, SHA-256, matching version and counts, then Container validates and atomically commits. Offline/malformed/stale updates preserve the last valid local catalog. Status is available through authenticated internal Backend routes; Container event OntologyCatalogUpdated is emitted only on actual successful acceptance. UI notifier and full Container build are not yet qualified.
Tests: Container pure module 7/7 including offline reopen, worker 7/7 plus real public manifest and catalog download verified; full Container compile blocked by existing NEXT Account lib.rs corruption (user asked to skip). No active product or Build-DEV overwritten.
