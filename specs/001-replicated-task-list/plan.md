# Implementation Plan: Direct Replicated Task List (Milestone 1 / Release 0.1)

**Branch**: `001-replicated-task-list` | **Date**: 2026-08-13 | **Spec**: [spec.md](./spec.md)

**Input**: Feature specification from `/specs/001-replicated-task-list/spec.md` plus PRD Milestone 1 Technical Definition; remediated after `/speckit-analyze` decisions.

## Summary

Ship Release 0.1 as **one self-contained HTML file** that proves local-first task editing and **LAN peer convergence** with no server. Implement a pure Rust **core** (model, commands/ops, decide, project) and a thin **shell** (`crdt`, `peer`, `pairing`, `ui`). Canonical state lives in a `LoroDoc` (`meta` map + `tasks` MovableList of task maps). Peers use empty `iceServers`, one reliable ordered DataChannel, manual SDP copy/paste as **pairing payloads**, full snapshot exchange on open, then local-update binary bytes. Seed from portfolio JSON → embedded Loro snapshot. **Out of scope for M1:** IndexedDB, QR pairing, JSON import/export UI, history UI, editable taxonomy.

## Technical Context

**Language/Version**: Rust stable → `wasm32-unknown-unknown`

**Primary Dependencies**: `loro`, `wasm-bindgen`, `web-sys`, `js-sys`, `serde`, `serde_json`, `uuid` + `getrandom` (JS backend) in **shell/app only**

**Storage**: None durable in M1 — in-memory `LoroDoc` seeded from one **canonical embedded Loro snapshot** built from `master-task-portfolio-state-2026-08-13T19-56-50-131Z.json`; refresh reloads seed (IndexedDB deferred)

**Testing**: Native `cargo test` for core decide/project; native dual-`LoroDoc` convergence tests in `shell::crdt`; manual laptop↔Android SDP demo per spec SC-001

**Target Platform**: Desktop and mobile browsers with WASM + WebRTC (LAN); release artifact `master-task-list.html`

**Project Type**: Single-page WASM web app (no backend)

**Performance Goals**: Correct interactive use at personal portfolio size; full state read + section re-render acceptable until measured otherwise (Constitution IV). Peer visibility is “prompt, no reload” — no hard latency SLA (SC-003).

**Constraints**: No server/STUN/TURN; `iceServers = []`; random Loro PeerIDs; core MUST NOT import `loro` / `web-sys` / `js-sys` / `wasm-bindgen` / `getrandom`; FCIS one-way dependency; one HTML release file; preserve local `ViewParams` across remote imports

**Scale/Scope**: Milestone 1 only — two-peer manual pairing, fixed taxonomy from seed, session-local state, no persistence/QR/JSON-UI/history/taxonomy editing

## Constitution Check

*GATE: Must pass before Phase 0 research. Re-check after Phase 1 design.*

| Gate | Status | Notes |
|------|--------|-------|
| I Correctness | PASS | Mutations only via decide→Ops→`shell::crdt`; sync origin gating; fail-closed rejects |
| II Contracts | PASS | M1 public contracts documented; no parallel APIs |
| III KISS / YAGNI | PASS | Skips IndexedDB, QR, JSON I/O UI, history, editable taxonomy, version vectors; module names are domain (`crdt`/`peer`), not `*Manager` |
| IV Evidence | PASS | Full snapshot on connect + full read on change accepted until profiled |
| V Root cause | PASS | Origin tag prevents rebroadcast loops |
| VI Minimal interfaces | PASS | Single Command/Op surface; thin shell modules |
| VII Explain why | PASS | Plan + research record M1 cuts and FCIS mapping |
| VIII FCIS | PASS | Pure core; shell owns Loro/WebRTC/DOM/clock/RNG |
| FA-1…FA-11 | PASS | Immutable TaskState; Ops as values; parse-at-boundary; architecture-as-code + deny check |
| Architecture boundary | PASS | `core` vs shell; mechanical forbid of effect crates in core |
| Failure / errors | PASS | `Rejected` / `ImportError` values; no fatal assert on bad SDP or empty text |

**PRD capability ↔ module mapping (Principle III: domain names in code):**

| Capability (PRD) | Module | Role |
|------------------|--------|------|
| Document / apply / read | `shell::crdt` | Owns `LoroDoc`; apply Ops; read `TaskState`; export/import; local-update subscribe |
| WebRTC transport | `shell::peer` | `RTCPeerConnection` + DataChannel send/recv; origin-aware broadcast |
| Manual SDP | `shell::pairing` | Offer/answer pairing payloads (copy/paste) |
| UI projection | `core::project` + `shell::ui` | Pure `View`; DOM bind/render |

**Complexity Tracking**: none — M1 deferrals are FA-9.

## Project Structure

### Documentation (this feature)

```text
specs/001-replicated-task-list/
├── plan.md
├── research.md
├── data-model.md
├── quickstart.md
├── contracts/
│   ├── commands.md
│   ├── view.md
│   ├── crdt.md
│   └── peer-sync.md
└── tasks.md
```

### Source Code (repository root)

```text
Cargo.toml
crates/
  core/
    src/
      lib.rs
      model.rs
      command.rs
      decide.rs
      project.rs
  shell/
    src/
      lib.rs
      crdt.rs              # LoroDoc façade
      peer.rs              # WebRTC
      pairing.rs           # SDP payloads
      ui.rs
  app/
    src/
      lib.rs
      seed.rs              # optional: embed snapshot
web/
xtask/                     # boundary check; seed build; pack-html
assets/
  master-task-portfolio-state-2026-08-13T19-56-50-131Z.json   # source portfolio (or repo root)
```

**Structure Decision**: Workspace with pure `core` and effectful `shell`/`app`. Code uses domain module names; PRD “TaskStore/PeerManager” are capabilities, not type names.

## Complexity Tracking

| Violation | Why Needed | Simpler Alternative Rejected Because |
|-----------|------------|-------------------------------------|
| — | — | — |
