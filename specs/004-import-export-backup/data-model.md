# Phase 1 Data Model: Import, Export, and Backup

This feature adds **no new persisted domain state**. It adds one pure `core` module (`interchange`) that projects the existing `core::model::TaskState` to/from a versioned JSON DTO, plus a typed import error. The canonical store remains the Loro snapshot inside `LocalStore`.

## Reused existing types (unchanged)

From `core::model` — the projection source and target; **not** modified by this feature:

- `TaskState { order: Vec<TaskId>, tasks: BTreeMap<TaskId, Task>, topics: BTreeMap<TopicId, TopicName>, schema_version: u32 }`
- `Task { id, text, completed, bucket, year: Option<Year>, topic: Option<TopicId>, created_at, updated_at, metadata }`
- Smart-constructed newtypes: `TaskId`, `TaskText` (`try_new`), `Bucket` (`parse`/`as_key`), `Year` (`try_new`), `TopicId` (`from_name`), `TopicName` (`try_new`).

From `core::command` — reused by merge; **not** modified:

- `Op::InsertTask { at, task }`, `Op::SetTopic { id, name }`.

From `shell::crdt::CrdtDoc` — reused by snapshot/replace; **not** modified:

- `export_snapshot() -> Vec<u8>`, `from_snapshot(&[u8]) -> Result<Self, ImportError>`, `from_task_state(&TaskState) -> Self`, `apply(&[Op]) -> Result<Vec<u8>, ApplyError>`, `read_state() -> TaskState`.

## New types (in `core::interchange`)

### `PortfolioV1` (JSON DTO — the wire projection)

The **only** serialized shape. Hand-written; never derived on `TaskState`. Concrete key names are fixed by `contracts/json-interchange-v1.md`.

| Field | JSON key | Type | Notes |
|-------|----------|------|-------|
| schema tag | `schema` | string | MUST equal `"master-task-list/v1"` |
| topics | `topics` | array of string | Topic names (trimmed). Topic id = trimmed name, so names are sufficient |
| tasks | `tasks` | array of `TaskV1` | In document order (the array order **is** `TaskState.order`) |

`TaskV1`:

| Field | JSON key | Type | Notes |
|-------|----------|------|-------|
| id | `id` | string | Stable within the file; used for referential integrity and for Replace fidelity. Merge mints a fresh id and does not adopt this value |
| text | `text` | string | Non-empty after trim (`TaskText::try_new`) |
| completed | `completed` | bool | |
| bucket | `bucket` | string | One of the five bucket keys (`Bucket::parse`) |
| year | `year` | string \| null | Optional; when present must pass `Year::try_new` |
| topic | `topic` | string \| null | Optional; when present must be a trimmed topic name present in `topics` |

Deliberately **omitted** from `v1` JSON (per research R7): `created_at`, `updated_at`, `metadata`, numeric `schema_version`. The lossless `.loro` snapshot preserves those exactly; the human-readable JSON reproduces visible classification only.

### `Portfolio` (validated in-memory value)

The result of `validate_json`. A value that **can only hold valid data** (parse-don't-validate). It holds already-constructed model types (`TaskText`, `Bucket`, `Year`, `TopicName`, `TopicId`) and guarantees:

- every `topic` reference on a task resolves to a topic in the set;
- every topic name is unique after trimming (no duplicate destinations);
- task ids are unique within the file;
- task order equals the array order.

`Portfolio` exposes:

- `to_task_state(&self, mint: impl FnMut() -> Timestamp) -> TaskState` — build a full state for **Replace** (task ids taken from the file; timestamps supplied by the shell; `metadata` defaulted). *(Signature detail — whether timestamps are threaded via closure or a single `Timestamp` — is finalized in the contract; the shell supplies them either way to keep `core` pure.)*

There is **no** second application state model: `Portfolio` is a transient boundary value that is immediately turned into either `Vec<Op>` (Merge) or a `TaskState` (Replace) and then dropped.

### `ImportError` (typed rejection value)

Returned by `validate_json` (and surfaced by the shell for snapshot restore). No panics on bad input.

| Variant | Cause | User-facing meaning |
|---------|-------|---------------------|
| `NotJson` | input is not valid JSON text | "This file isn't valid JSON." |
| `UnsupportedSchema { found: String }` | missing/other `schema` tag | "Unsupported or unrecognized file version." |
| `Malformed { detail: String }` | JSON shape/type mismatch to `PortfolioV1` | "This file isn't a Master Task List export." |
| `InvalidField { detail: String }` | a value fails a model constructor or referential check (empty text, unknown bucket, bad year, empty/duplicate topic, dangling topic ref) | "The file contains an invalid value and was not imported." |

The shell maps `shell::crdt::ImportError` (truncated/corrupt `.loro`) onto the same user-facing "could not be read; nothing changed" surface for restore.

## Pure functions (in `core::interchange`)

| Function | Signature | Purity | Purpose |
|----------|-----------|--------|---------|
| `export_json` | `fn(&TaskState) -> String` | pure | Project current document to `v1` JSON text (read-only) |
| `validate_json` | `fn(&str) -> Result<Portfolio, ImportError>` | pure | Parse + fully validate untrusted JSON; no partial value on error |
| `merge_ops` | `fn(&TaskState, &Portfolio, &[TaskId], Timestamp) -> Vec<Op>` | pure & total | Ops that append imported tasks (fresh ids) + `SetTopic` for imported topics (same-name collapses) |

`merge_ops` preconditions (guaranteed by callers, not re-checked): `ids.len() == portfolio.tasks.len()`; `Portfolio` already valid. It emits `SetTopic` ops before `InsertTask` ops so a task's topic reference is present when applied.

## Validation rules (traceability)

| Rule | Source | Enforced in |
|------|--------|-------------|
| Rejected import changes nothing | FR-011, FR-013 | `validate_json` returns `Err` before any shell mutation; candidate-doc-then-swap for Replace/restore |
| Atomic all-or-nothing | FR-012 | `validate_json` yields no partial value; Merge is one `apply` commit |
| Unknown/unsupported version rejected | FR-011, Assumptions | `validate_json` step 2 (`UnsupportedSchema`) |
| Text non-empty, bucket known, year valid | model constructors | `validate_json` step 4 (`InvalidField`) |
| Topic names unique; task topic refs resolve | FR-006 reuse, spec edge cases | `Portfolio` construction invariants |
| Merge adds, never deletes; same-name topics collapse | FR-006 | `merge_ops` (fresh ids for tasks; `SetTopic` keyed by trimmed name) |
| Export is read-only | FR-004 | `export_json` takes `&TaskState`, returns `String`, no mutation |
| JSON decoupled from storage | FR (II), research R1 | hand-written `PortfolioV1`, not derived on `TaskState` |

## State transitions (document lifecycle under import)

```text
Export JSON / Export Snapshot:   TaskState --(read-only)--> file        (document unchanged)

Import JSON (Merge):   file -> validate_json -> Portfolio
                       -> merge_ops(current, portfolio, fresh_ids, now)
                       -> CrdtDoc::apply(ops)  [one commit]
                       -> send update if peer connected
                       -> write_through_persist
   (invalid file -> ImportError -> no apply, no send, no persist, document unchanged)

Import JSON (Replace) / Restore snapshot:
                       JSON:  validate_json -> Portfolio -> to_task_state -> CrdtDoc::from_task_state
                       .loro: CrdtDoc::from_snapshot(bytes)
                       -> [candidate doc built OK] -> user confirm -> swap AppState.crdt
                       -> write_through_persist -> rerender
   (invalid input -> Err before swap -> live AppState.crdt untouched)
```
