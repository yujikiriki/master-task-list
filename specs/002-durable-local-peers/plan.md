# Implementation Plan: Durable Local-First Peers (Milestone 2 / Release 0.2)

**Branch**: `002-durable-local-peers` | **Date**: 2026-08-14 | **Spec**: [spec.md](./spec.md)

**Input**: Feature specification from `/specs/002-durable-local-peers/spec.md` plus Milestone 2 Technical Definition (LocalStore/IndexedDB persistence, connection-state enum, PeerID/device-label constraints).

## Summary

Add a new `shell::store` module (**LocalStore**, backed by **IndexedDB**) that durably persists `current_snapshot`, `previous_snapshot`, `schema_version`, and `device_label`, so the app recovers the last task state across a full browser close/reopen instead of only the embedded seed. On boot, load from LocalStore **before** falling back to rendering the canonical embedded seed. Save full Loro snapshots on a short debounce after local mutations, always writing `previous_snapshot` and `current_snapshot` inside one atomic IndexedDB transaction (previous set from the old current, then current replaced). Keep Milestone 1's full-snapshot exchange on peer connect unchanged; extend `shell::peer::PeerStatus` to the seven states `Disconnected | Pairing | Connecting | Connected | Syncing | Synced | Error` so the UI can show live connection state. Add a locally-scoped, user-editable `device_label` shown next to the peer indicator, never transmitted over any pairing payload or DataChannel. Never call `LoroDoc::set_peer_id` — each session keeps Loro's own fresh random PeerID (per Loro's documented guidance), so a restored snapshot is always re-imported into a brand-new `LoroDoc`, not resumed under a reused identity. No new dependency on an update/operation log: only whole snapshots are ever persisted locally.

## Technical Context

**Language/Version**: Rust stable → `wasm32-unknown-unknown` (unchanged from Milestone 1)

**Primary Dependencies**: Existing `loro`, `wasm-bindgen`, `web-sys`, `js-sys`, `serde`/`serde_json`; **adds** `web-sys` IndexedDB interfaces (`IdbFactory`, `IdbOpenDbRequest`, `IdbDatabase`, `IdbObjectStore`, `IdbTransaction`, `IdbRequest`, `IdbVersionChangeEvent`) as Cargo feature flags on the already-present `web-sys` dependency — no new crate is added; IndexedDB is accessed the same way `peer.rs` already accesses WebRTC, through raw `web-sys` bindings in `shell`/`app`.

**Storage**: Browser **IndexedDB**, one database, one object store, one fixed-key record holding `{ schema_version: u32, current_snapshot: bytes, previous_snapshot: bytes, device_label: String }`. No incremental update/operation log is persisted — only whole Loro snapshots (per Technical Definition: "Do not add incremental persistence logs").

**Testing**: Native `cargo test` for the new pure recovery-selection function (`shell::store::select_recovery`, portable/non-wasm like today's `shell::crdt`); native dual-`LoroDoc` tests extended to cover "import a persisted snapshot into a fresh doc" (no special-casing needed — same `CrdtDoc::from_embedded_snapshot`-shaped constructor); manual laptop↔Android close/reopen/reconnect demo per spec SC-003; manual deliberate-corruption demo via browser DevTools per spec SC-006 (see quickstart.md).

**Target Platform**: Same as Milestone 1 — desktop and mobile browsers with WASM + WebRTC + IndexedDB (LAN); single release artifact `master-task-list.html`.

**Project Type**: Single-page WASM web app (no backend) — unchanged.

**Performance Goals**: Snapshot save debounced at a short, fixed interval (research.md records the chosen value) so rapid successive edits coalesce into one write; no other new performance targets. Existing M1 "prompt, no reload" peer visibility goal is unchanged.

**Constraints**: Boot MUST attempt LocalStore load before rendering the embedded seed; snapshot writes MUST write `previous_snapshot` from the prior `current_snapshot` before installing the new `current_snapshot`, inside one atomic IndexedDB transaction; no operation/update log persisted locally; Loro `PeerID` MUST NOT be persisted or reused across sessions — every boot re-imports into a freshly constructed `LoroDoc`; `device_label` MUST NOT cross any peer channel (pairing payload or DataChannel); `core` MUST remain free of `loro`/`web-sys`/`js-sys`/`wasm-bindgen`/`getrandom` (existing `xtask check-boundary` gate, unchanged).

**Scale/Scope**: Milestone 2 only — durable local persistence, two-generation snapshot fallback, connection-state visibility, and local-only peer naming for the same two-peer (laptop + Android) LAN scenario proven in Milestone 1. Multi-peer registries, taxonomy editing, JSON import/export UI, and history/undo remain out of scope.

## Constitution Check

*GATE: Must pass before Phase 0 research. Re-check after Phase 1 design.*

| Gate | Status | Notes |
|------|--------|-------|
| I Correctness | PASS | IndexedDB write is a single atomic transaction (rotate-then-replace within one commit); corrupt/unreadable snapshots are detected by attempting `CrdtDoc` import and never silently treated as valid |
| II Contracts | PASS | Extends `PeerStatus` (additive relabeling, no other public M1 contract removed); M1's full-snapshot-on-connect contract (`contracts/peer-sync.md`) is explicitly kept, not replaced |
| III KISS / YAGNI | PASS | No new crate (raw `web-sys` IndexedDB, matching the existing `peer.rs` style); no operation/update log; single fixed-key record instead of a multi-peer registry not yet required (FA-9); reuses the existing `set_error`-shaped notice mechanism pattern for the new recovery notice |
| IV Evidence | PASS | Debounce interval and IndexedDB atomicity claims are recorded with rationale in research.md; no performance claim asserted without reasoning; profiling deferred until a real regression is observed |
| V Root cause | PASS | Corruption fallback fixes the actual failure (unreadable snapshot) by trying the next valid generation, rather than masking it; self-heals on the next debounce write instead of adding special repair code |
| VI Minimal interfaces | PASS | One new module (`shell::store`) with a small surface (`open`, `load`, `save_snapshot`, `save_device_label`); `select_recovery` is a free function, not a new trait/abstraction; `PeerStatus` keeps its existing name |
| VII Explain why | PASS | This plan and research.md record what M2 adds and why (per-session PeerID rationale sourced from Loro's own docs) |
| VIII FCIS | PASS | `shell::store::select_recovery` (decision: which snapshot bytes to use) is pure and portable, like `shell::crdt`; only the actual IndexedDB open/get/put calls are effectful and wasm32-gated, like `peer.rs`/`ui.rs` |
| FA-1…FA-11 | PASS | `current_snapshot`/`previous_snapshot`/`schema_version`/`device_label` modeled as a small immutable value returned from `load()`; recovery outcome is a plain enum value, not a hidden side effect; no illegal state (e.g. "corrupt but treated as valid") is representable — `select_recovery` returns an explicit outcome variant for it |
| Architecture boundary | PASS | `web-sys` IndexedDB types stay in `shell`/`app`; `xtask check-boundary`'s forbidden-dependency scan of `crates/core` is unaffected because `core` is not touched by this milestone |
| Failure / errors | PASS | `LocalStore` returns `Result`/explicit outcome enums, never a silent "success" for an unread/corrupt record; existing `Rejected`/`ImportError` conventions extended, not replaced |

**Milestone 2 capability ↔ module mapping (Principle III: domain names in code):**

| Capability (Technical Definition) | Module | Role |
|------------------------------------|--------|------|
| LocalStore / IndexedDB persistence | `shell::store` | Open DB; load/save `{current_snapshot, previous_snapshot, schema_version, device_label}`; debounce + flush-on-hide |
| Recovery selection | `shell::store::select_recovery` (pure) | Given current/previous bytes, decide which imports successfully and which outcome to report |
| Connection state | `shell::peer::PeerStatus` (extended) | `Disconnected \| Pairing \| Connecting \| Connected \| Syncing \| Synced \| Error` |
| Peer/session UI | `shell::ui` | Render connection state, `device_label` input/display, recovery notice |

**Complexity Tracking**: none — no Constitution gate is violated.

## Project Structure

### Documentation (this feature)

```text
specs/002-durable-local-peers/
├── plan.md              # This file (/speckit-plan command output)
├── research.md          # Phase 0 output (/speckit-plan command)
├── data-model.md         # Phase 1 output (/speckit-plan command)
├── quickstart.md        # Phase 1 output (/speckit-plan command)
├── contracts/           # Phase 1 output (/speckit-plan command)
│   ├── local-store.md
│   └── connection-state.md
└── tasks.md             # Phase 2 output (/speckit-tasks command - NOT created by /speckit-plan)
```

### Source Code (repository root)

```text
Cargo.toml                       # add IndexedDB web-sys features (no new crate)
crates/
  core/                           # untouched by this milestone
  shell/
    src/
      lib.rs                      # export shell::store
      crdt.rs                     # unchanged (from_embedded_snapshot pattern reused for local snapshots)
      peer.rs                     # PeerStatus: 7 states
      pairing.rs                  # unchanged
      store.rs                    # NEW: LocalStore (IndexedDB) + select_recovery (pure)
      ui.rs                       # device_label input/display, recovery notice, connection-state rendering
    tests/
      convergence.rs              # unchanged
      recovery.rs                 # NEW: native tests for select_recovery over good/corrupt/absent snapshots
  app/
    src/
      lib.rs                      # async boot: LocalStore.load() before embedded-seed fallback; debounce wiring
xtask/                            # unchanged (check-boundary already excludes shell/app)
web/                              # unchanged host page (device_label input, connection/recovery UI hooks)
```

**Structure Decision**: Same workspace shape as Milestone 1 (`core` pure, `shell`/`app` effectful). This milestone adds exactly one new shell module, `shell::store`, split the same way `shell::crdt` already is: a portable, natively-testable decision function (`select_recovery`) plus a wasm32-gated effectful shell (IndexedDB open/get/put), matching the existing `crdt.rs` vs `peer.rs`/`ui.rs` split.

## Complexity Tracking

| Violation | Why Needed | Simpler Alternative Rejected Because |
|-----------|------------|-------------------------------------|
| — | — | — |
