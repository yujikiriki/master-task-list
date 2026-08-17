# Implementation Plan: Classification and Easy Pairing (Milestone 3 / Release 0.3)

**Branch**: `003-classification-easy-pairing` | **Date**: 2026-08-17 | **Spec**: [spec.md](./spec.md)

**Input**: Feature specification from `/specs/003-classification-easy-pairing/spec.md` plus Milestone 3 Technical Definition (editable Loro taxonomy, `TaskStore` operations mapped to existing commands, QR around the existing pairing payload, no sync-model / signaling / STUN / TURN changes).

## Summary

Make the topic taxonomy a lasting, synced part of the document and make pairing scannable when one device can scan. Add `Command::CreateTopic` / `Command::RenameTopic` with `Op::SetTopic` and `Op::RemoveTopic` so `decide` → `shell::crdt::apply` writes the existing `meta.topics` LoroMap **keyed by trimmed name** (concurrent same-name creates collapse to one topic); rename inserts the new key, removes the old, and retargets tasks. Keep `Command::Reclassify` for bucket/year/topic moves; keep buckets as the closed five-variant enum and years as task fields. Derive navigation and filter values in `core::project` from current `TaskState` (including empty topics). Encode the existing copy/paste pairing-payload string as a QR via the `qrcode` crate (SVG, no `image` crate); decode with the browser `BarcodeDetector` + camera in `shell::ui` when those capabilities exist. Completion demo: scan the offer; paste the answer if the other device cannot scan. Never remove copy/paste. Show a short currently-connected list as a view of the existing single `PeerSession`. Do not change WebRTC, Loro sync, signaling, STUN, or TURN.

## Technical Context

**Language/Version**: Rust stable → `wasm32-unknown-unknown` (unchanged from Milestones 1–2)

**Primary Dependencies**: Existing `loro`, `wasm-bindgen`, `web-sys`, `js-sys`, `serde`/`serde_json`, `uuid`/`getrandom` (shell/app; `uuid` remains for `TaskId` only). **Adds** `qrcode` `0.14` in **shell only**, with `default-features = false, features = ["std", "svg"]` (no `image` crate). Camera / `BarcodeDetector` / `<video>` via additional `web-sys` features and, if `BarcodeDetector` is not exported by the current `web-sys` feature set, a small `#[wasm_bindgen] extern` block in **wasm-gated `shell::ui`** — not a new crate, not in natively tested `pairing.rs`.

**Storage**: Unchanged Milestone 2 IndexedDB `LocalStore` (full Loro snapshots). Taxonomy lives inside those snapshots automatically once `meta.topics` is written. No new object store, no years catalog, no pairing-payload persistence.

**Testing**: Native `cargo test -p core` for `CreateTopic` / `RenameTopic` / uniqueness / empty-name / id-must-equal-name rejects, rename retargets tasks, and for `project()` exposing empty topics plus years/topics derived from state. Native `cargo test -p shell` for `SetTopic`/`RemoveTopic` apply + export/import (including two docs creating the same name → one topic) and for `qr_svg` on a fixture payload (success) plus an oversized payload (error). Manual laptop↔Android demo per spec SC-001 and SC-004 (scan offer, paste answer if needed; see quickstart.md). Existing copy/paste pairing tests remain.

**Target Platform**: Same as Milestone 2 — desktop and mobile browsers with WASM + WebRTC + IndexedDB (LAN); QR *scan* additionally needs `BarcodeDetector` and a camera; QR *display* does not. Single release artifact `master-task-list.html`.

**Project Type**: Single-page WASM web app (no backend) — unchanged.

**Performance Goals**: Unchanged. Taxonomy ops are small LoroMap writes; QR encode is once per pairing payload. No new latency SLA. Existing "prompt, no reload" peer visibility goal still applies to topic create/rename/reclassify.

**Constraints**: `core` MUST remain free of `loro` / `web-sys` / `js-sys` / `wasm-bindgen` / `getrandom` / `qrcode` (existing `xtask check-boundary` gate, extended to forbid `qrcode` in `core`). `iceServers = []` unchanged. No signaling service, STUN, or TURN. Pairing payloads are not persisted after a session. QR MUST wrap `pairing::encode_payload` / `decode_payload`, not a new payload schema. Copy/paste pairing MUST remain reachable in the same pairing panel. `device_label` still never crosses the wire.

**Scale/Scope**: Milestone 3 only — editable topics, reclassify, derived nav/filters, QR convenience, copy/paste preserved, short currently-connected list for the existing one-session peer. Topic delete, bucket editing, generic tags, import/export, undo/history, and multi-peer registries remain out of scope.

## Constitution Check

*GATE: Must pass before Phase 0 research. Re-check after Phase 1 design.*

| Gate | Status | Notes |
|------|--------|-------|
| I Correctness | PASS | Taxonomy writes go through `decide` → `Op` → `apply`; empty/duplicate names fail closed; name-as-key makes same-name creates one topic after merge (FR-006); QR failure leaves copy/paste usable; oversized QR is an error, not a truncated payload |
| II Contracts | PASS | Additive commands/ops; M1 `Reclassify` / pairing-payload JSON / peer-sync snapshot-on-connect unchanged; copy/paste pairing is not removed or hidden |
| III KISS / YAGNI | PASS | No `TaskStore` type; no years catalog; no ontology; no multi-peer registry; no signaling/STUN/TURN; QR is encode + optional browser decode, not a second pairing protocol; `qrcode` without `image` |
| IV Evidence | PASS | QR capacity treated as "fit or fail visibly" until a real LAN payload is measured too large; no compression/multi-QR invented up front |
| V Root cause | PASS | Empty topics missing from nav is fixed by deriving destinations from `TaskState.topics`, not by special-casing the first assigned task |
| VI Minimal interfaces | PASS | Two command variants, `SetTopic`/`RemoveTopic` ops, `qr_svg` as a free function next to `encode_payload`; UI constructs `CreateTopic.id` from the name (no extra mint API); no new facade |
| VII Explain why | PASS | This plan and research.md record what M3 adds and why (stable topic ids, QR-as-convenience, single-session connected list) |
| VIII FCIS | PASS | `decide` / `TopicName::try_new` / `project()` available-topics/years stay pure in `core`; `qr_svg` is a pure string→SVG function in `shell::pairing` (natively testable); camera/`BarcodeDetector`/IndexedDB/WebRTC stay in the wasm shell |
| FA-1…FA-11 | PASS | `SetTopic` is a value; illegal empty names unrepresentable after `try_new`; duplicate names rejected in `decide`; recovery/peer types unchanged |
| Architecture boundary | PASS | `qrcode` and `BarcodeDetector` live in `shell`/`app`; `xtask check-boundary` forbids them in `core` |
| Failure / errors | PASS | `Rejected` extended with explicit variants; QR/camera failures are visible and non-fatal; `decode_payload` errors reuse the existing pairing-error path |

**Milestone 3 capability ↔ module mapping (Principle III: domain names in code):**

| Capability (Technical Definition) | Module | Role |
|------------------------------------|--------|------|
| `reclassify_task()` | `core::command::Reclassify` + `core::decide` (existing) | Change a task's bucket/year/topic among known destinations |
| `create_topic()` / `rename_topic()` | `core::command::{CreateTopic, RenameTopic}` + `Op::SetTopic` / `Op::RemoveTopic` | Lasting taxonomy mutations; rename retargets tasks |
| Editable taxonomy in Loro | `shell::crdt::apply` / `read_state` | `meta.topics` keyed by trimmed name |
| Derive navigation and filters | `core::project` | `available_topics` / `available_years` / topic filter on `View` |
| QR around existing payload | `shell::pairing::qr_svg` + `shell::ui` | SVG encode in pairing.rs; camera + `BarcodeDetector` in ui.rs |
| Copy/paste pairing | `shell::pairing` + `shell::ui` (existing) | Unchanged encode/decode; fields stay in the pairing panel |
| Currently connected peers | `shell::ui` from `PeerStatus` + `device_label` | Zero-or-one-row list; no new session registry |

**Complexity Tracking**: none — no Constitution gate is violated. The `qrcode` crate is a justified dependency (QR encoding is a real present function; hand-rolling it would be worse).

## Project Structure

### Documentation (this feature)

```text
specs/003-classification-easy-pairing/
├── plan.md              # This file (/speckit-plan command output)
├── research.md          # Phase 0 output (/speckit-plan command)
├── data-model.md        # Phase 1 output (/speckit-plan command)
├── quickstart.md        # Phase 1 output (/speckit-plan command)
├── contracts/           # Phase 1 output (/speckit-plan command)
│   ├── taxonomy.md
│   ├── qr-pairing.md
│   └── connected-peers.md
└── tasks.md             # Phase 2 output (/speckit-tasks command - NOT created by /speckit-plan)
```

### Source Code (repository root)

```text
Cargo.toml                       # workspace: add qrcode 0.14; extra web-sys media/canvas/barcode features
crates/
  core/                           # Command::{CreateTopic, RenameTopic}; Op::{SetTopic, RemoveTopic};
                                  # TopicName::try_new; TopicId == trimmed name; Rejected variants;
                                  # project() available_* + selected_topic
  shell/
    src/
      pairing.rs                  # + qr_svg(payload) -> Result<String, QrError> (pure; no BarcodeDetector)
      crdt.rs                     # apply SetTopic/RemoveTopic → meta.topics; rename SetFields
      ui.rs                       # topic create/rename chrome; year type-in; QR display/scan
                                  # (BarcodeDetector extern here if needed); currently-connected list
      peer.rs                     # unchanged session/sync model
      store.rs                    # unchanged (snapshots already include meta)
    tests/
      convergence.rs              # + taxonomy create/rename/reclassify; same-name create collapses
      pairing_qr.rs               # NEW: qr_svg fixture + oversized-payload error (native)
  app/
    src/
      lib.rs                      # apply_command for create/rename (UI already set CreateTopic.id);
                                  # remap selected_topic on local rename; pass View.available_*
xtask/                            # check-boundary: also forbid qrcode in crates/core
web/                              # pairing panel: QR mount + scan control + connected-peers list
```

**Structure Decision**: Same workspace shape (`core` pure, `shell`/`app` effectful). No new crate, no new shell module. QR encoding sits next to `encode_payload` in `pairing.rs` because it is the same pairing payload in another skin. Camera capture stays in `ui.rs` with the other DOM effects.

## Complexity Tracking

| Violation | Why Needed | Simpler Alternative Rejected Because |
|-----------|------------|-------------------------------------|
| — | — | — |
