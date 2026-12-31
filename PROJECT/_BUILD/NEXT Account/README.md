# NEXT Account
Shared Rust library intended to run in NEXT Container User (not an extra background service).

Implemented and tested:
- Persistent non-exportable Windows P-256 device key, explicit TPM or software CNG provider selection (software tested; TPM still requires hardware testing). No automatic replacement of a missing/revoked key.
- Sign only valid account/device-bound entitlement challenges.
- Verify the server's P-256 signature, issuer, audience, CBT cycle, account, device ID, local device public key hash, and exactly 30-day validity. Pin the production signing public key in the client; do not trust keys supplied by an HTTP response.
- DPAPI user-scoped cache encryption with an authenticated lease and high-water timestamp; offline reads advance the recorded timestamp and reject expiry/rollback. The caller must persist the new ciphertext atomically before granting access.
- Actual staging lease fixture; 14 tests with Community and 11 without Community passed on Windows. No production keys or personal data included.

Integration plan:
1. Container User owns account/device state and credentials. Launcher and Overlay display its status through authenticated local IPC. Do not create a second background process.
2. Browser account portal uses short-lived, one-time, user-approved desktop authorization; do not copy browser sessions into native processes or pass credentials in command-line arguments.
3. Once authenticated, check owner-granted CBT access, get a server challenge, prove possession of the persistent CNG key, receive the signed 30-day lease and store encrypted cache.
4. Online renewal on launch and periodically (not on every Overlay open). On explicit revoked/denied or invalid credentials, do not treat the error as an offline grace period. Only an unavailable network/server may use a valid previously cached lease.
5. Frontend account UI, production public key pin, trusted HTTPS gateway, and device authorization are not integrated or deployed yet. Do not gate existing Overlay until integration tests pass. DPAPI and non-exportable keys protect ordinary copying, not arbitrary local administrator compromise or rollback of the entire Windows profile/state.
## 2026-12-27 source recovery
The original `src/lib.rs` was byte-corrupted in the working tree and Git. The reconstructed implementation preserves the documented v1 protocol, strict P-256/P1363 signature verification, current-user DPAPI, exact 30-day expiry and atomic high-water cache contract. The four intact sibling sources were not rewritten. It is not a byte-for-byte restoration: the old opaque DPAPI format/entropy cannot be proven compatible. Existing credentials/device cache are not migrated or deleted. An unreadable device cache fails closed instead of creating a new identity. The caller must pin a trusted production signing public key; the staging test signer is never a production trust default. The entitlement library is not yet wired to gate Overlay, and no existing user login was used in testing.
