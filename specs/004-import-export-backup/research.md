# Phase 0 Research: Import, Export, and Backup

All Technical-Context unknowns are resolved below. There are no remaining `NEEDS CLARIFICATION` items; the spec shipped with zero clarification markers and the Technical Definition fixed the remaining engineering choices.

## R1 — JSON is a projection, not canonical storage

**Decision**: Define a hand-written DTO `PortfolioV1` in `core::interchange` with a `"schema": "master-task-list/v1"` tag and explicit, stable field names. `export_json`/`validate_json` convert between `PortfolioV1` and `TaskState`. **Do not** `#[derive(Serialize/Deserialize)]` the wire format directly on `TaskState`.

**Rationale**: The Technical Definition says "JSON is a projection, not canonical storage." The canonical store stays the Loro snapshot. A hand-written DTO decouples the human-readable contract from internal storage, so `TaskState` can be refactored (fields added/renamed, `Metadata` reshaped) without breaking existing export files or requiring a schema bump — directly serving Principle II (existing contracts) and FA-9 (late decision making). It also lets the JSON omit internal-only data (e.g. `schema_version` is represented by the `schema` tag; `Metadata`'s opaque bag is included only if it carries user-meaningful data — see R7).

**Alternatives considered**:
- *Derive serde on `TaskState` and dump it*: rejected — couples the public file format to private storage; every internal refactor becomes a breaking change to exported files (violates II) and the format leaks internals (violates FA-6/FA-10).
- *Store JSON as the canonical format*: rejected — loses CRDT identity/convergence; contradicts the whole peer-sync architecture and the Technical Definition.

## R2 — Where each operation lives (FCIS split)

**Decision**:
- **Pure `core::interchange`**: `export_json(&TaskState) -> String`, `validate_json(&str) -> Result<Portfolio, ImportError>`, `merge_ops(&TaskState, &Portfolio, &[TaskId], Timestamp) -> Vec<Op>`, `Portfolio::to_task_state(&self) -> TaskState`, and `ImportError`.
- **Effectful `shell`/`app`**: file download/upload (DOM), `CrdtDoc::{export_snapshot, from_snapshot, from_task_state, apply}`, fresh `TaskId`/`Timestamp` minting, peer send, and `write_through_persist`.

**Rationale**: Principle VIII / FA-2. JSON (de)serialization and merge planning are deterministic value transformations — the definition of the functional core. `serde_json` is pure (no I/O, clock, or randomness) and is not on the `check-boundary` forbidden list, so it belongs in `core`. Minting IDs and timestamps is non-deterministic and stays in the shell, exactly as the existing `AddTask` path already does.

**Alternatives considered**:
- *Parse JSON in the shell, pass a validated struct to core*: rejected — pushes a domain decision (what a valid portfolio is) out of the core and duplicates model knowledge in the shell.
- *Make `merge_ops` mint its own IDs*: rejected — that introduces randomness/clock into `core`, breaking FA-2.

## R3 — Merge semantics: express as `Op`s applied to the live `CrdtDoc`

**Decision**: Merge = `validate_json` → shell mints `N` fresh `TaskId`s (N = imported task count) and one `Timestamp` → `merge_ops` returns `Op::SetTopic` for each imported topic (keyed by trimmed name, so same-name collapses) followed by `Op::InsertTask` appending each imported task with a fresh id → `CrdtDoc::apply(&ops)` in **one** commit → the returned update bytes are sent to a connected peer when `can_send_update()` → `write_through_persist`.

**Rationale**: "Keep all import changes inside `TaskStore`" + "synchronizes normally to connected peers" (FR-015, SC-006). Routing through the existing `Op`/`apply` pipeline means merged tasks are ordinary CRDT updates that replicate exactly like a manual `AddTask` — no special sync path (FA-4, Principle III). One `apply` call = one commit = **atomic** merge (Principle I): because `validate_json` already produced a fully valid `Portfolio`, `merge_ops` is total and the commit cannot partially fail on validation grounds. Imported tasks are **new items with new identity** (spec: Merge adds, never de-duplicates), and topic identity is the trimmed name (reuses Milestone 3 rule), so importing an overlapping topic collapses to one.

**Alternatives considered**:
- *Compute a merged `TaskState` and rebuild the doc*: rejected — discards CRDT history and breaks incremental peer sync; would make Merge behave like Replace.
- *Replay imported items as individual `Command`s through `decide`*: rejected — applies incrementally (not atomic) and re-runs validation that `validate_json` already guaranteed; a mid-sequence reject would leave a half-merged doc (violates FR-012, Principle I).

## R4 — Replace and restore: explicit whole-document replacement with validate-before-swap

**Decision**: Both build a **candidate** `CrdtDoc` first and swap `AppState.crdt` only on success:
- `replace_from_json`: `validate_json(text)?` → `Portfolio::to_task_state()` → `CrdtDoc::from_task_state(&state)` → (user confirmation) → swap → `write_through_persist` → rerender.
- `replace_from_loro_snapshot`: `CrdtDoc::from_snapshot(bytes)?` → (user confirmation) → swap → persist → rerender.

**Rationale**: "Validate before mutating live state" + atomic (FR-011/-012/-016). Constructing the new doc into a temporary and swapping only after it exists means a malformed JSON or truncated snapshot returns `Err` **before** the live `AppState.crdt` is touched — the current document is provably unchanged. Both discard the current tasks, so both gate on an explicit confirmation (spec FR-007/-016). Snapshot restore reuses the already-tested `from_snapshot` and reproduces the exact document (SC-003).

**Replace/restore while connected to a live peer**: the swap replaces the local doc with a fresh Loro document whose version vector is unrelated to the connected peer's. Per the spec's edge case and assumption, Replace/restore is **safest performed while disconnected**; when connected, the swapped state is the local device's lasting state and convergence follows existing CRDT rules on reconnect (snapshot-on-connect). The UI therefore encourages a **backup first** and does not attempt a bespoke "push my whole doc over the live channel" path (KISS; no new sync model). SC-006 (sync) is demonstrated primarily via **Merge**, which the incremental-update pipeline handles natively.

**Alternatives considered**:
- *Mutate the existing doc in place to look like the imported one*: rejected — no reliable way to "delete then re-add" across a CRDT without resurrection anomalies; the swap is simpler and correct locally.

## R5 — Lossless snapshot export/import reuses existing `CrdtDoc` API

**Decision**: `export_loro_snapshot` = the existing `CrdtDoc::export_snapshot()` (`LoroDoc::export(ExportMode::snapshot())`), downloaded as a `.loro` binary. `replace_from_loro_snapshot` = the existing `CrdtDoc::from_snapshot(&[u8])`. The **backup** artifact is this same snapshot; "backup" is a labeled snapshot download, offered before Replace/restore.

**Rationale**: These functions already exist and are exercised by `tests/convergence.rs` and `tests/recovery.rs`; reusing them guarantees the exact-document round-trip (SC-003) and peer convergence with zero new surface (Principle VI). A snapshot is lossless by construction (it *is* the canonical format), so no separate "lossless" codec is needed. Backup ≠ a new concept; it is export-snapshot with intent (Principle III).

**Alternatives considered**:
- *A distinct backup format/store*: rejected — YAGNI; the snapshot is already the faithful, portable capture, and off-device storage is explicitly out of scope.

## R6 — Validation model: parse-don't-validate into `ImportError`

**Decision**: `validate_json` performs, in order: (1) parse as JSON (`ImportError::NotJson`); (2) check the `schema` tag equals `master-task-list/v1` (`ImportError::UnsupportedSchema { found }`); (3) deserialize into `PortfolioV1` (`ImportError::Malformed { detail }` for shape/type errors); (4) convert every field through the model's smart constructors — `TaskText::try_new`, `Bucket::parse`, `Year::try_new`, `TopicName::try_new`, topic-id-equals-trimmed-name, referential integrity that every task's topic exists and every `order` id exists — collecting the first failure as `ImportError::InvalidField { … }`. Success yields a `Portfolio` that can only hold valid data. Any failure yields **no** partial value.

**Rationale**: FA-11 / Principle I. Untrusted input is parsed once, at the boundary, into a type that downstream code cannot misuse; `merge_ops`/`to_task_state` then never re-validate (no scattered defensive checks). All-or-nothing validation is what makes imports atomic (FR-012) and guarantees a rejected import changes nothing (FR-011/-013).

**Alternatives considered**:
- *Lenient import that skips bad records*: rejected — the spec requires atomic all-or-nothing; partial import is a correctness/expectation hazard.
- *Validate during apply*: rejected — too late; live state could already be touched.

## R7 — Schema field coverage (what `v1` carries)

**Decision**: `master-task-list/v1` carries exactly the user-meaningful, spec-named fields: per task — `id`, `text`, `completed`, `bucket` (key form), `year` (optional), `topic` (optional, by topic id = trimmed name); the topic taxonomy (list of topic names); and the global `order`. It carries the `schema` tag. It **omits** `schema_version` (implied by the tag) and per-task `created_at`/`updated_at` timestamps and the opaque `Metadata` bag from the *human-readable* JSON, because they are internal/round-trip data, not user-facing classification (the lossless `.loro` snapshot is the format that preserves them exactly).

**Rationale**: Spec FR-001/-003 — JSON reproduces the **visible** task state and must be human-readable; timestamps and the opaque metadata bag are not visible classification and would clutter the readable file. The lossless path (R5) is the guarantee for exact/complete state, so the two formats have clear, non-overlapping jobs (Principle VI, spec Assumptions). On JSON import, `to_task_state`/`merge_ops` supply timestamps from the shell (as `AddTask` does) and default `Metadata`.

**Open sub-decision deferred to data-model.md**: exact JSON key names and whether `id` is emitted for JSON tasks. For Replace-into-clean-replica fidelity (SC-002) the export includes each task's `id` so order and topic references are stable; for Merge the importer mints fresh ids and the file's ids are used only for internal referential integrity, not adopted. This is specified concretely in `data-model.md` and `contracts/json-interchange-v1.md`.

## R8 — Single schema version; unsupported versions are rejected, not migrated

**Decision**: Ship only `v1`. `validate_json` rejects any `schema` value other than `master-task-list/v1` with `ImportError::UnsupportedSchema`. No migration engine, no forward-compat "ignore unknown fields beyond tolerance."

**Rationale**: Principle III / YAGNI and spec Assumptions — there is exactly one version today; a migration framework is speculative generality. Rejecting unknown versions fails closed (Principle I) with a clear message (FR-011). When a `v2` is ever needed, it is built then, with the real requirement in hand (FA-9).

## R9 — File transport (download/upload) is a thin shell effect

**Decision**: Download = build a `Blob` from the bytes/string, create an object URL, click a hidden anchor with a suggested filename (`portfolio.json` / `snapshot.loro`), revoke the URL. Upload = a hidden `<input type=file>`; on change, read via `FileReader` (text for JSON, array buffer for `.loro`) and hand the bytes/string to the app handler. All of this lives in `shell::ui`; `core` never sees a file.

**Rationale**: Principle VIII — file I/O is the archetypal shell effect. Standard browser file APIs need no new crate and no network, satisfying FR-017 (no account/server/Internet). Filenames are suggestions; where the file lands is the browser's/user's choice (spec: the artifact leaves browser storage under the user's control).

**Alternatives considered**:
- *File System Access API (`showSaveFilePicker`)*: rejected for now — inconsistent browser/mobile support; the anchor-download + file-input pattern is universally available. Could be adopted later behind the same shell function (FA-9) without touching core.
