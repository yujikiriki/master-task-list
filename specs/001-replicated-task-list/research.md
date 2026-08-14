# Research: Direct Replicated Task List (Milestone 1)

**Feature**: `001-replicated-task-list`  
**Date**: 2026-08-13  
**Input**: PRD Milestone 1 Technical Definition + constitution v1.0.0

All Technical Context items are resolved. No open `NEEDS CLARIFICATION` remain for M1 planning.

---

## 1. FCIS vs PRD component names

**Decision**: Keep Constitution VIII FCIS. Implement PRD capabilities as domain-named shell modules: `crdt`, `peer`, `pairing`, `ui` (plus pure `core::project`). Do **not** use `TaskStore` / `PeerManager` as Rust type or file names (Principle III).

**Rationale**: Constitution is binding. PRD names describe capabilities; code names carry domain meaning.

**Alternatives considered**:
- Keep `TaskStore`/`PeerManager` identifiers — rejected after analyze (Q10: B).
- Flat impure document holding all domain rules — rejected (VIII).

---

## 2. Language and dependencies

**Decision**: Rust stable, `wasm32-unknown-unknown`, crates as specified: `loro`, `wasm-bindgen`, `web-sys`, `js-sys`, `serde`, `serde_json`. Shell/app also use `uuid` + `getrandom` (JS) for TaskId minting and a clock source for `Timestamp` passed into `decide`. Core stays free of RNG/clock crates.

**Rationale**: Matches PRD technical definition + analyze Q8; keeps core pure.

**Alternatives considered**:
- JS-first UI framework — rejected by PRD and Principle III.
- Automerge/Yjs — rejected; Loro is specified.
- IDs/time implied without naming deps — rejected after analyze (Q8: A).

---

## 3. Canonical document and seed

**Decision**:

```text
LoroDoc
├── meta: LoroMap
└── tasks: LoroMovableList
      └── task: LoroMap
```

Task map fields: `id`, `text`, `completed`, `bucket`, `year`, `topic`, `created_at`, `updated_at`, `metadata`.

Bootstrap from **one canonical embedded Loro snapshot** built offline/at build time from repo portfolio export `master-task-portfolio-state-2026-08-13T19-56-50-131Z.json` (export “Done” → `completed=true` with classification preserved). Random PeerID per `LoroDoc` instance (Loro default); never pin PeerID to device/user.

**Rationale**: PRD canonical state; MovableList enables move/reorder ops; checked-in JSON is the source of truth for the initial portfolio (analyze Q3).

**Alternatives considered**:
- JSON applied via many Ops at every startup — slower path; prefer prebuilt snapshot bytes.
- Fixed PeerID per browser profile — Loro docs warn this risks corruption across tabs.
- Empty seed for M1 — rejected; FR-003 requires full portfolio.

---

## 4. Persistence (M1 cut)

**Decision**: **Do not implement IndexedDB** in Milestone 1. Session state is in-memory + embedded seed on load.

**Rationale**: Explicit PRD M1 technical “do not.” Still satisfies “open and use without network” for a session. Refresh resets to seed — accepted M1 limitation; document in quickstart. Spec P2 durability story partially deferred to Milestone 2.

**Alternatives considered**:
- Minimal IndexedDB anyway — rejected (YAGNI vs written M1 cut).

---

## 5. Sync and pairing

**Decision**:
- `RTCPeerConnection({ iceServers: [] })`
- One reliable ordered `RTCDataChannel`
- Manual copy/paste SDP offer/answer (Pairing module)
- On channel open: **both directions full Loro snapshot** exchange and import
- Afterward: subscribe to **local** Loro updates; send binary update bytes; import remote as remote-origin; **never rebroadcast** remote

**Rationale**: Exact PRD M1 sync model; empty ICE enforces LAN-only/no server; snapshot-on-connect avoids version-vector code (Constitution IV / FA-9).

**Alternatives considered**:
- QR pairing — deferred (explicit do-not).
- STUN/TURN — forbidden for M1 thesis.
- Incremental-only without snapshot handshake — harder first sync correctness.

---

## 6. UI

**Decision**: Direct Rust DOM bindings (`web-sys`). Shell maps DOM events → `Command`; renders `View` from `core::project`. Preserve visual character via CSS in the single HTML artifact. Section re-render on change; no keyed diffing until measured.

**Rationale**: PRD + Principle III; DOM is never source of lasting task state.

**Alternatives considered**:
- Yew/Leptos/Dioxus — rejected for M1.

---

## 7. Explicit non-goals (M1)

| Item | Status |
|------|--------|
| IndexedDB persistence | Deferred |
| QR pairing | Deferred |
| JSON import/export | Deferred (remove active M1 interchange contract) |
| History / undo UI | Deferred |
| Editable taxonomy (create/rename topics) | Deferred — reclassify among **seed-existing** destinations only |
| Server / signaling / STUN / TURN | Never for M1 success |

**Decision**: Do not leave stub plugin APIs for these; add modules when the milestone requires them (FA-9).

---

## 8. Reorder

**Decision**: Use Loro `MovableList` move operations for drag/reorder; core emits `Op::Move`; `shell::crdt` applies.

**Rationale**: PRD requirement; keeps order CRDT-native.

---

## 9. `metadata` field

**Decision**: Persist `metadata` as a Loro-compatible map/opaque JSON-ish value on each task map for forward compatibility with seed data. Core treats it as an opaque `Metadata` value (e.g. `BTreeMap` or `serde_json::Value` **only if** that does not pull I/O — prefer a plain owned structure in core). M1 UI does not require editing arbitrary metadata.

**Rationale**: Field is in PRD task schema; ignoring it would drop seed data. Editing UI is YAGNI.

**Alternatives considered**:
- Strip metadata on read — risks losing seed information on re-export later.

---

## 10. Release packaging

**Decision**: Build may use multiple crates/assets; **release** packs WASM + JS glue + CSS into `master-task-list.html` (xtask or equivalent).

**Rationale**: Spec FR-002 / SC-006; PRD one-artifact principle.

---

## 11. Testing

**Decision**: Native tests for `decide`/`project`; native two-`LoroDoc` apply/import convergence; manual two-device demo for WebRTC. No browser required for CRDT matrix.

**Rationale**: Constitution VIII testability; PRD demo remains the acceptance ceremony.
