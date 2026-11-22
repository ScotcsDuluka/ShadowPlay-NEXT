# ShadowPlay NEXT — documentation hub

**Updated: 13 November 2026.** Start here to find the application map, owner guides, contracts, and historical evidence. This index is navigation, not a claim that every feature or report has been revalidated.

## Start here

1. [Application structure](APP-STRUCTURE.md) — product layers, ownership boundaries, and end-to-end flows.
2. [Project README in English](../README.md) · [ภาษาไทย](../README.th.md) — product overview and release framing.
3. [Project source map](../Project/PROJECT-MAP.md) — where to start for source changes and how the main components connect.
4. [Session-Centric Recording Contract](architecture/SESSION-CENTRIC-RECORDING-CONTRACT.md) · [คำอธิบายภาษาไทย](architecture/SESSION-CENTRIC-RECORDING-TH.md) — accepted Duluka recording architecture.

## Which document should I trust?

Use the closest authoritative source:

1. **Accepted architecture contract** for design invariants. For Duluka Capture, the Session-Centric Recording Contract is canonical.
2. **Subsystem README and owner contracts** for source ownership, current behavior, and subsystem-specific verification.
3. **Dated audit, handoff, or test report** only as evidence for the revision and scope stated in that report.
4. **Root README** for product overview, not detailed implementation status.

If documents disagree, do not silently combine claims. Check the accepted contract, current source, and owner README; retain dated evidence as historical evidence.

## Find a subsystem

| Area | Start with | Ownership boundary |
|---|---|---|
| Launcher | [Launcher README](../Project/Launcher.Cef/README.md) · [Core catalog contract](../Project/Launcher.Cef/Modules/CORE-CATALOG-SERVER-CONTRACT.md) | Launcher presents the shell and issues requests; visible process state is not recording proof. |
| Overlay / OSC | [Overlay overview](../Project/Overlay%20On-Screen%20Control/README.md) · [Native host](../Project/Overlay%20On-Screen%20Control/NVIDIA%20OSC/README.md) · [NodeAPI](../Project/Overlay%20On-Screen%20Control/NVIDIA%20NodeAPI/README.md) | UI, native host, and local API are separate layers. |
| Container | [Container README](../Project/NVIDIA%20Container/README.md) | Orchestration and relay, not frame acquisition or media ownership. |
| Capture | [Capture README](../Project/NVIDIA%20Capture/README.md) · [Duluka Capture](../Project/NVIDIA%20Capture/EngineCapture/Duluka%20Capture/README.md) | NvCapture owns recording execution; Duluka's single session owns its clock/timeline/output. |
| Adapters / Hook | [Adapter overview](../Project/NVIDIA%20Adapter/README.md) · [OSC Adapter](../Project/NVIDIA%20Adapter/OSC%20Adapter/README.md) · [Duluka Hook](../Project/NVIDIA%20Adapter/OSC%20Adapter/Duluka%20Hook/README.md) | Game-facing hook/render transport is separate from the recording pipeline. |
| Graphics | [Graphics README](../Project/NVIDIA%20Graphics/README.md) | GPU inventory/preferences are distinct from observing the active renderer. |
| Config | [Config README](../Project/NVIDIA%20Config/README.md) · [ownership matrix](CONFIG_OWNERSHIP_MATRIX.md) · [runtime contract](CONFIG_RUNTIME_CONTRACT.md) | Config has explicit readers and writers; source flags do not prove deployed state. |
| FFmpeg | [FFmpeg README](../Project/FFmpeg/README.md) | Integration/tooling boundary; listed codecs do not guarantee runtime capability. |
| Duluka Account | [Account tooling README](../tools/duluka-account/README.md) | The account Server is a separate repository; this local guide covers tooling, not its runtime. |

## Browse the documentation collections

| Location | Contents |
|---|---|
| `docs/architecture/` | Accepted architecture contracts. |
| `docs/reports/` | Dated tests, audits, integration reports, and worktree evidence. |
| `docs/osc/` | OSC inventories, investigations, and legacy reverse-engineering records. |
| `docs/archive/` | Preserved historical documents; consult for provenance, not as current instructions. |
| Root `docs/*.md` | Build/config contracts, audits, handoffs, designs, phase records, and status snapshots. Check each file's date and status label. |
| `Project/**/README.md` | Module-owner guides near the source and tests; use these for module-specific work. |

There are many revision-scoped documents, so this hub points to owners and collections rather than duplicating every report. Search the repository for a report or feature name not listed here.

## Key engineering references

- [Repository organization](REPO-ORGANIZATION.md)
- [Build/deploy policy](BUILD-DEPLOY-POLICY.md) · [Build protocol](BUILD_PROTOCOL.md)
- [Config ownership matrix](CONFIG_OWNERSHIP_MATRIX.md) · [Config runtime contract](CONFIG_RUNTIME_CONTRACT.md)
- [OSC / backend architecture audit](osc/OSC-BACKEND-FULL-ARCHITECTURE-AUDIT-20261025.md)
- [AORUS / MateBook worktree status](WORKTREE-STATUS-20261025.md)
- [Capture architecture audit](reports/CAPTURE-UNIFIED-ARCHITECTURE-AUDIT-20261027.md)

## Evidence and status language

- **Architecture / contract** describes intended boundaries; it is not implementation proof.
- **Source/tests** show what exists and what a scoped test exercised.
- **Build, deployment, and live runtime** are separate acceptance stages. A successful build or mock test does not prove a deployed feature or saved media.
- **Historical / spike** docs are retained for evidence; check their dates and the current owner guide before relying on them.

The [README coverage inventory](README-COVERAGE-20261024.md) catalogs README-like files and contains a 13 November repository-wide link scan. Its older test results remain historical; link validity does not mean every listed statement is current.
