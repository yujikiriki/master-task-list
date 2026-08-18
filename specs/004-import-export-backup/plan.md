# Implementation Plan: Import, Export, and Backup (Milestone 4 / Release 0.4)

**Branch**: `004-import-export-backup` | **Date**: 2026-08-17 | **Spec**: [spec.md](./spec.md)

**Input**: Feature specification from `/specs/004-import-export-backup/spec.md` plus the Milestone 4 Technical Definition (versioned `master-task-list/v1` JSON interchange as a *projection*; `export_json` / `validate_json` / `merge_json` / `replace_from_json` / `export_loro_snapshot` / `replace_from_loro_snapshot`; keep import changes inside the existing store or an explicit whole-document replacement; validate before mutating live state; persist imported state to IndexedDB; export binary Loro snapshots directly from the `LoroDoc`; do not create a second application state model).

## Summary

Make the portfolio portable without inventing a second state model. Add a **pure `core` interchange module** that owns a versioned, stable JSON schema tagged `"schema": "master-task-list/v1"` and three pure functions over the existing `TaskState`: `export_json` (project `TaskState` → JSON text), `validate_json` (parse JSON text → a fully-validated `Portfolio` value in which illegal states are unrepresentable), and `merge_ops` (given the current `TaskState`, a validated `Portfolio`, and shell-supplied fresh `TaskId`s + a `Timestamp`, produce the `Vec<Op>` that adds the imported tasks/topics). JSON is a **projection, not canonical storage**: the schema is a hand-written DTO, never `#[derive]`d on `TaskState`, so the wire format is decoupled from internal storage.

The **shell/app** stays thin and owns every effect. **Merge** = `validate_json` → mint ids/timestamp → `merge_ops` → one `CrdtDoc::apply(&ops)` commit → send the resulting update to a connected peer (when `can_send_update()`) → `write_through_persist` — exactly the existing `apply_command` shape, so merged tasks sync as ordinary incremental updates. **Replace** and **restore** are explicit whole-document replacements: build a candidate `CrdtDoc` first (`from_task_state` for JSON, `from_snapshot` for `.loro`), and only on success swap `AppState.crdt`, then persist and rerender — validate-before-mutate, atomic. **Snapshot export / backup** reuses the existing `CrdtDoc::export_snapshot()` bytes; **backup** is that same snapshot download, encouraged before a Replace/restore. New DOM effects (Blob download, file-input read) live in `shell::ui`; orchestration lives in new `app` handlers next to `apply_command`. No new store, no new sync model, no change to the Loro snapshot format or the peer wire.

**Vocabulary mapping** (the Technical Definition uses names this codebase does not literally have): the user's `TaskStore` is the existing `shell::crdt::CrdtDoc` (the single façade over the one `LoroDoc`) together with `core::TaskState`; "export binary Loro snapshots directly from `LoroDoc`" is `CrdtDoc::export_snapshot()`, which already calls `LoroDoc::export(ExportMode::snapshot())`.

## Technical Context

**Language/Version**: Rust stable → `wasm32-unknown-unknown` (unchanged from Milestones 1–3).

**Primary Dependencies**: Existing `loro`, `wasm-bindgen`, `web-sys`, `js-sys`, `serde`, `serde_json`. **One dependency change**: promote `serde_json` in `crates/core` from a **dev-dependency to a normal dependency** so the pure interchange module can serialize/parse the `v1` schema. `serde_json` is pure computation and is **not** on the `check-boundary` forbidden list, so this respects the architecture boundary. No new third-party crate. File download/upload uses `web-sys` `Blob` / `File` / `FileReader` / anchor-click features (add to `shell` only if not already enabled).

**Storage**: Unchanged Milestone 2 IndexedDB `LocalStore` (full Loro snapshots, current/previous rotation, `SAVE_DEBOUNCE_MS`). A successful import/restore persists through the existing `write_through_persist` path — no new object store, no import log, no separate export storage. Exported files leave the browser via download and are the user's responsibility (not tracked by the app).

**Testing**: Native `cargo test -p core` for the interchange module: `export_json` round-trips through `validate_json` to an equal `TaskState`; the schema tag is `master-task-list/v1`; `validate_json` rejects non-JSON, wrong shape, unsupported/absent schema, and forbidden field values (unknown bucket, empty task text, empty/duplicate topic name) with typed `ImportError` and **no partial value**; `merge_ops` over a current state produces InsertTask + SetTopic ops that append imported tasks and collapse same-name topics; property test: `validate_json(export_json(s)) == s` for arbitrary valid `TaskState`. Native `cargo test -p shell` for the Loro round-trip: `from_snapshot(export_snapshot())` reproduces the exact document and still converges with a peer (extend `tests/convergence.rs`); a truncated snapshot yields `ImportError` and leaves a pre-existing `CrdtDoc` usable. Manual browser demo per quickstart for SC-001…SC-007 (export file readable; import into empty replica; merge vs replace; invalid import unchanged; merge syncs to peer; backup-then-restore).

**Target Platform**: Same as Milestone 2/3 — desktop and mobile browsers with WASM + IndexedDB; WebRTC for the sync demonstration. Single release artifact `master-task-list.html`. File download/upload needs only ordinary browser file APIs (no camera, no network).

**Project Type**: Single-page WASM web app (no backend) — unchanged.

**Performance Goals**: Unchanged; no new latency SLA. Export/import are user-initiated one-shot operations. Merge is a single Loro commit; Replace/restore builds one new doc. Snapshot export is the existing operation. Portfolios are personal-scale (tens–hundreds of tasks); no streaming or chunking is introduced (KISS — add only if a measured file proves too large, per Principle IV).

**Constraints**: `core` MUST remain free of `loro` / `web-sys` / `js-sys` / `wasm-bindgen` / `getrandom` / `qrcode` (existing `xtask check-boundary` gate — unchanged; `serde_json` is permitted). The `v1` JSON schema MUST be a hand-written projection, never a `#[derive]` on `TaskState`, so internal storage stays free to change (Principle II, FA-9). Every import path MUST validate fully before any live mutation; a rejected import MUST leave `TaskState`, topics, order, and active local filters/navigation unchanged (FR-011/-013). Imports MUST be atomic: merge applies as **one** `apply` commit; replace/restore swaps only after the candidate doc is successfully built. `device_label` and other local-only IndexedDB data are **not** part of the JSON schema and never cross an export. No account, server, signaling, STUN, or TURN is introduced.

**Scale/Scope**: Milestone 4 only — the six named operations, one `v1` JSON schema, Merge/Replace, lossless snapshot export/restore, pre-change backup, and safe validation. **Out of scope** (per spec): automatic/scheduled backups, cloud/off-device backup storage, importing foreign/third-party formats, selective/partial per-task import, undo/version history beyond user-saved backups, encryption, and a second/newer JSON schema version (only `v1` ships; forward-compat is a rejection, not a migration).

## Constitution Check

*GATE: Must pass before Phase 0 research. Re-check after Phase 1 design.*

| Gate | Status | Notes |
|------|--------|-------|
| I Correctness | PASS | Validate-before-mutate on every path; merge is one atomic `apply` commit; replace/restore swaps only after the candidate doc builds; corrupt/wrong input → typed `ImportError`, live doc untouched; `export_json` is read-only |
| II Contracts | PASS | Purely additive. Loro snapshot format, existing commands/ops, peer wire, and `LocalStore` rotation are unchanged. The `v1` JSON schema is a *new* stable contract, deliberately decoupled from internal `TaskState` so storage can evolve without breaking exports |
| III KISS / YAGNI | PASS | No second state model, no `TaskStore` type, no new store or import log, no format registry/plugins. Merge reuses `Op`/`apply`; replace reuses `from_task_state`; snapshot reuses `export_snapshot`/`from_snapshot`. Only one schema version (`v1`); no speculative migration engine. Only dependency move is promoting `serde_json` (a function, not a framework) in `core` |
| IV Evidence | PASS | No perf claim made; snapshot round-trip and convergence are proven by tests, not asserted. No compression/chunking invented before a real oversized file is measured |
| V Root cause | PASS | Atomicity comes from the validate→build→single-swap/commit structure, not from guard checks that undo a half-applied import after the fact |
| VI Minimal interfaces | PASS | The six named operations each have a real in-tree consumer (the export/import UI controls). `ImportError` variants exist only for cases the UI must distinguish. No `…2`/flag variants of existing functions |
| VII Explain why | PASS | This plan + research.md record the load-bearing decisions: JSON-as-projection vs canonical, merge-as-ops (syncs) vs replace-as-swap, single-`v1` schema, `serde_json` in core |
| VIII FCIS | PASS | `export_json` / `validate_json` / `merge_ops` are pure `core` functions (serde_json is pure compute, no I/O, no clock, no randomness). All effects — file download/upload, Loro snapshot bytes, IndexedDB persist, peer send, fresh-id/timestamp minting — live in `shell`/`app`. `validate_json` parses untrusted text into a `Portfolio` value that cannot hold invalid data (parse-don't-validate) |
| FA-1…FA-11 | PASS | `Op`s and `Portfolio` are values (FA-3); illegal imports unrepresentable after `validate_json` (FA-11, parse-don't-validate at the shell boundary); `merge_ops` composes with the existing `apply` pipeline rather than adding a parallel mechanism (FA-4); JSON schema hidden behind `export_json`/`validate_json` (FA-6/FA-10) so callers never touch raw serde |
| Architecture boundary | PASS | Interchange logic is pure and lives in `core`; `loro`, file APIs, and persistence stay in `shell`/`app`. `check-boundary` forbidden list is unchanged and still satisfied (`serde_json` is not forbidden) |
| Failure / errors | PASS | `ImportError` is an ordinary value returned up to the shell; bad input never panics. `export_snapshot`'s internal `.expect` only serializes our own already-valid doc, not untrusted input; a failed import releases the candidate doc and changes nothing |

**Milestone 4 capability ↔ module mapping (Principle III: domain names in code):**

| Capability (Technical Definition) | Module | Role |
|------------------------------------|--------|------|
| `export_json()` | `core::interchange::export_json(&TaskState) -> String` | Pure projection of the document to `v1` JSON |
| `validate_json()` | `core::interchange::validate_json(&str) -> Result<Portfolio, ImportError>` | Parse + fully validate untrusted JSON into a value that can only hold valid data |
| `merge_json()` | `core::interchange::merge_ops(&TaskState, &Portfolio, &[TaskId], Timestamp) -> Vec<Op>` (pure) + `app::import_json(Merge)` orchestration | Add imported tasks/topics via one `CrdtDoc::apply` commit; topics collapse by trimmed name |
| `replace_from_json()` | `core::Portfolio::to_task_state()` (pure) + `app::import_json(Replace)` | Build candidate `CrdtDoc::from_task_state`, confirm, swap `AppState.crdt`, persist |
| `export_loro_snapshot()` | `shell::crdt::CrdtDoc::export_snapshot()` (existing) + `shell::ui` download | Lossless binary snapshot straight from the `LoroDoc`; also the backup artifact |
| `replace_from_loro_snapshot()` | `shell::crdt::CrdtDoc::from_snapshot()` (existing) + `app::restore_snapshot()` | Build candidate doc from snapshot bytes, confirm, swap, persist |
| Persist imported state | `app::write_through_persist` → `LocalStore` (existing) | Reuse the Milestone 2 IndexedDB path; no new storage |
| File download / upload | `shell::ui` (Blob/anchor download; file-input + `FileReader`) | The only new DOM effects; kept out of `core` and out of the pure interchange module |

**Complexity Tracking**: none — no Constitution gate is violated. Promoting `serde_json` to a normal `core` dependency is justified (owning the schema in the pure core is exactly FCIS; the alternative — parsing in the shell — would push a domain decision out of the core).

## Project Structure

### Documentation (this feature)

```text
specs/004-import-export-backup/
├── plan.md              # This file (/speckit-plan command output)
├── research.md          # Phase 0 output (/speckit-plan command)
├── data-model.md        # Phase 1 output (/speckit-plan command)
├── quickstart.md        # Phase 1 output (/speckit-plan command)
├── contracts/           # Phase 1 output (/speckit-plan command)
│   ├── json-interchange-v1.md
│   ├── import-operations.md
│   └── snapshot-backup.md
├── checklists/
│   └── requirements.md  # From /speckit-specify
└── tasks.md             # Phase 2 output (/speckit-tasks command - NOT created by /speckit-plan)
```

### Source Code (repository root)

```text
Cargo.toml                       # workspace: (no new crate) — serde_json feature/version unchanged at workspace level
crates/
  core/
    Cargo.toml                    # move serde_json from [dev-dependencies] to [dependencies]
    src/
      interchange.rs              # NEW pure module: PortfolioV1 DTO (schema="master-task-list/v1");
                                  #   export_json / validate_json / merge_ops; Portfolio::to_task_state;
                                  #   ImportError; no loro, no serde derive on TaskState
      lib.rs                      # pub mod interchange;
      model.rs                    # unchanged (TaskState/Task/Bucket/Year/Topic* reused as the projection source)
      command.rs                  # unchanged (Op::{InsertTask, SetTopic} reused by merge_ops)
  shell/
    src/
      crdt.rs                     # unchanged public API: export_snapshot / from_snapshot / from_task_state / apply reused
      ui.rs                       # NEW: Export JSON / Export Snapshot(Backup) / Import controls;
                                  #   Merge|Replace choice + confirm dialog; Blob download + file-input read;
                                  #   import-error surface (reuses set_error path)
      store.rs                    # unchanged (write_through_persist reuses persist_snapshot_sync)
      peer.rs                     # unchanged
    tests/
      convergence.rs              # + snapshot export→from_snapshot reproduces doc and still converges with peer
      interchange_roundtrip.rs    # NEW (native): export/validate round-trip at the shell edge if needed
  app/
    src/
      lib.rs                      # NEW handlers next to apply_command:
                                  #   export_json_download(), export_snapshot_download(),
                                  #   import_json(mode: Merge|Replace), restore_snapshot(bytes);
                                  #   each validates → (apply|swap) → send-if-connected → write_through_persist → rerender
xtask/                            # unchanged (check-boundary forbidden list already correct; serde_json not forbidden)
web/                             # index.html: export/import/backup controls + file input; styles.css tweaks
```

**Structure Decision**: Same workspace shape (`core` pure, `shell`/`app` effectful). The one genuinely new unit is `core::interchange` — a pure module whose entire job is the `TaskState ⇄ v1-JSON` projection; it sits in `core` because it is domain logic with no I/O, and owning the schema there is the FCIS-correct place. Everything else is reuse: Merge threads through the existing `Op`/`apply`/persist pipeline; Replace and restore reuse `from_task_state`/`from_snapshot` plus an `AppState.crdt` swap; snapshot/backup reuse `export_snapshot`. No new crate, no new store, no `TaskStore` type, no second state model.

## Complexity Tracking

| Violation | Why Needed | Simpler Alternative Rejected Because |
|-----------|------------|-------------------------------------|
| — | — | — |
