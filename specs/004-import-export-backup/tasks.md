# Tasks: Import, Export, and Backup (Milestone 4 / Release 0.4)

**Input**: Design documents from `/specs/004-import-export-backup/`

**Prerequisites**: plan.md, spec.md, research.md, data-model.md, contracts/, quickstart.md

**Status**: Ready for implementation

**Tests**: Not requested as TDD in the spec — no failing-first test phases, matching Milestones 1–3. Native tests for `export_json` / `validate_json` / `merge_ops` (Foundational, US2, US4) and the Loro snapshot round-trip (US3) are still included because the design split that logic into a pure, natively testable `core::interchange` module and reuses testable `CrdtDoc` APIs (plan.md Constitution Check, Principle VIII).

**Organization**: Phases by user story (US1–US5), in spec.md priority order (P1, P1, P1, P1, P2).

## Format: `[ID] [P?] [Story] Description`

- **[P]**: Parallelizable (different files, no dependency on an incomplete task)
- **[Story]**: US1–US5
- Paths: `crates/core/` (`Cargo.toml`, `interchange.rs`, `lib.rs`, `model.rs`, `command.rs`), `crates/shell/` (`crdt.rs`, `ui.rs`, `lib.rs`, `tests/`), `crates/app/src/lib.rs`, `Cargo.toml`, `xtask/src/main.rs`, `web/index.html`, `web/styles.css`, `README.md`

---

## Phase 1: Setup (Shared Infrastructure)

**Purpose**: Give `core` the pure JSON codec dependency and give `shell` the browser file-transport surface, without loosening the boundary

- [X] T001 Move `serde_json` in `crates/core/Cargo.toml` from `[dev-dependencies]` to `[dependencies]` (workspace version), so the pure interchange module can serialize/parse `v1` JSON; run `cargo check -p core`
- [X] T002 [P] Add the `web-sys` features needed for file download/upload (`Blob`, `BlobPropertyBag`, `Url`, `HtmlAnchorElement`, `File`, `FileList`, `FileReader`, `HtmlInputElement`, plus `Event`/`EventTarget` if not already enabled) to the workspace `web-sys` feature list in `Cargo.toml`; run `cargo check -p shell` and drop or rename any feature the pinned `web-sys` does not provide
- [X] T003 [P] Run `cargo xtask check-boundary` and confirm `serde_json` in `crates/core` is **not** flagged (it is not on the forbidden list `loro`/`web-sys`/`js-sys`/`wasm-bindgen`/`getrandom`/`qrcode`); make **no** change to the forbidden list in `xtask/src/main.rs`

**Checkpoint**: Workspace compiles; `core` can use `serde_json`; `shell` can construct Blobs/anchors/file inputs; boundary check still green; no behavior yet

---

## Phase 2: Foundational (Blocking Prerequisites)

**Purpose**: The pure `core::interchange` module — the `master-task-list/v1` DTO, `export_json`, `validate_json`, `Portfolio`, `merge_ops`, `to_task_state`, and `ImportError` — that every JSON story depends on

**⚠️ CRITICAL**: No JSON user-story work (US1/US2/US4/US5) can begin until this phase is complete. US3 (snapshot) depends only on Setup + existing `CrdtDoc` and may proceed in parallel.

- [X] T004 Create `crates/core/src/interchange.rs` and add `pub mod interchange;` to `crates/core/src/lib.rs`; define the hand-written `PortfolioV1` serde DTO (`schema` const `"master-task-list/v1"`, `topics: Vec<String>`, `tasks: Vec<TaskV1>` with `id, text, completed, bucket, year: Option<String>, topic: Option<String>`) exactly per `contracts/json-interchange-v1.md`; use `#[serde(deny_unknown_fields)]`; do **not** `#[derive(Serialize/Deserialize)]` on `TaskState`
- [X] T005 Implement `export_json(state: &TaskState) -> String` in `crates/core/src/interchange.rs`: project `TaskState.order`→`tasks` (visible fields only, bucket via `Bucket::as_key`, topic as the trimmed name), `TaskState.topics` values→`topics`; stable key/element order; omit `created_at`/`updated_at`/`metadata`/numeric `schema_version` (research R7); read-only
- [X] T006 Implement `ImportError` (`NotJson`, `UnsupportedSchema { found }`, `Malformed { detail }`, `InvalidField { detail }` with `Display`) and `validate_json(&str) -> Result<Portfolio, ImportError>` in `crates/core/src/interchange.rs` with the ordered checks from `contracts/json-interchange-v1.md`: parse → schema tag → `PortfolioV1` shape (deny unknown) → per-field construction via `TaskText::try_new` / `Bucket::parse` / `Year::try_new` / `TopicName::try_new`, topic-name uniqueness (trimmed), task-`id` uniqueness, and every task `topic` resolves to a listed topic; return no partial value on error; define the validated `Portfolio` value (holds constructed model types)
- [X] T007 Implement `Portfolio::to_task_state(&self, now: Timestamp) -> TaskState` (task ids from the file, order = array order, timestamps from `now`, `Metadata` defaulted, `schema_version = 1`) and `merge_ops(current: &TaskState, imported: &Portfolio, ids: &[TaskId], now: Timestamp) -> Vec<Op>` (emit `Op::SetTopic` for each imported topic keyed by trimmed name **before** `Op::InsertTask` appending each imported task with the corresponding fresh id at the current tail) in `crates/core/src/interchange.rs` per `data-model.md`; `merge_ops` is total (preconditions guaranteed by callers)
- [X] T008 Add inline `#[cfg(test)]` tests in `crates/core/src/interchange.rs` per `contracts/json-interchange-v1.md` acceptance: `export_json` of a fixture `TaskState` equals expected visible-field JSON and does not mutate; round-trip property `validate_json(export_json(s)).unwrap().to_task_state(now)` equals `s` on visible fields; each rejection returns its specific `ImportError` with **no** `Portfolio` (non-JSON, absent/other `schema`, missing key, wrong type, unknown key, empty `text`, unknown `bucket`, bad `year`, duplicate topic name, dangling task `topic`, duplicate task `id`); empty portfolio round-trips; `merge_ops` appends imported tasks with the supplied ids and collapses a same-name topic to one `SetTopic`

**Checkpoint**: `cargo test -p core` covers the whole JSON contract; the interchange module is pure (no `loro`/`web-sys`); no UI yet

---

## Phase 3: User Story 1 - Take a portable, human-readable copy (Priority: P1) 🎯 MVP

**Goal**: One click exports the current portfolio as readable `master-task-list/v1` JSON that reproduces the visible task state; the live document is untouched.

**Independent Test**: Export JSON, open the file, confirm every visible task with text/completion/bucket/year/topic and the topic list in on-screen order; confirm the app’s list and stored state are unchanged (spec US1; quickstart Scenario 1)

### Implementation for User Story 1

- [X] T009 [US1] Add a pure-effect file-download helper `download_bytes(filename: &str, mime: &str, bytes: &[u8])` (and a `download_text` wrapper) to `crates/shell/src/ui.rs`: build a `Blob`, `Url::create_object_url_with_blob`, click a hidden `HtmlAnchorElement` with `download = filename`, then `revoke_object_url`; wasm-gated, no `core` involvement (research R9)
- [X] T010 [US1] Add an "Export JSON" control to `crates/shell/src/ui.rs` `mount()`/`render()`, styled in `web/styles.css` and wired in `web/index.html` if a static element is needed; add `UiEvent::ExportJson` and emit it on click
- [X] T011 [US1] Handle `UiEvent::ExportJson` in `crates/app/src/lib.rs` `handle_event`: call `core::interchange::export_json(&state.crdt.read_state())` and `download_text("portfolio.json", "application/json", &json)`; do **not** apply ops, send to a peer, or persist (export is read-only, FR-004)
- [X] T012 [US1] Run quickstart Scenario 1 (readable export reproduces visible state; list unchanged after export) and fix any gap in `export_json` or the download path

**Checkpoint**: User Story 1 is independently functional — the portfolio is portable out of browser storage (MVP)

---

## Phase 4: User Story 2 - Import supported JSON, Merge or Replace (Priority: P1)

**Goal**: Import a `v1` JSON file and choose Merge (add to current) or Replace (substitute after explicit confirmation); importing into a clean replica reconstructs the portfolio.

**Independent Test**: Import into an empty instance → full portfolio rebuilt; import the same file as Merge (existing tasks remain + added) and as Replace-with-confirm (only imported tasks remain); cancel Replace changes nothing (spec US2; quickstart Scenarios 2 and 5)

### Implementation for User Story 2

- [X] T013 [US2] Add a file-read helper to `crates/shell/src/ui.rs`: a hidden `HtmlInputElement type=file`; on `change`, read the chosen file via `FileReader` (`read_as_text` for JSON) and deliver the string to a callback; wasm-gated (research R9)
- [X] T014 [US2] Add an "Import" control with a Merge/Replace choice and, for Replace, an explicit confirmation dialog to `crates/shell/src/ui.rs` `mount()`/`render()` + `web/styles.css`; add `UiEvent::ImportJson { text: String, mode: ImportMode }` (define `ImportMode { Merge, Replace }`); only emit the Replace event after the user confirms (FR-007)
- [X] T015 [US2] Implement `import_json(app, text, mode)` in `crates/app/src/lib.rs` next to `apply_command`, per `contracts/import-operations.md`: `core::interchange::validate_json(&text)` → on `Err`, `set_error(..)` and stop (no mutation/send/persist). **Merge**: mint `N = portfolio.tasks.len()` fresh `TaskId`s + one `Timestamp`, `merge_ops(&current, &portfolio, &ids, now)`, `state.crdt.apply(&ops)` (one commit), `peer.send_update` if `can_send_update()`, `write_through_persist`, `rerender`. **Replace**: `portfolio.to_task_state(now)` → `CrdtDoc::from_task_state(&state)` into a temporary → swap `state.crdt` → `write_through_persist` → `rerender`. After a successful swap, reconcile stale `ViewParams` — a `selected_topic`/year no longer present in the new document is treated as unset (per M3), not an empty view
- [X] T016 [P] [US2] Add a native test `crates/shell/tests/interchange_apply.rs`: build a `Portfolio` via `validate_json`, apply `merge_ops` through `CrdtDoc::apply`, and assert `read_state()` shows existing tasks plus the appended imported tasks with one collapsed same-name topic; assert `CrdtDoc::from_task_state(&portfolio.to_task_state(now)).read_state()` reproduces the imported visible state
- [X] T017 [US2] Run quickstart Scenario 2 (reconstruct in a clean replica) and Scenario 5 (Merge vs Replace differ; cancel is a no-op); fix any gap in `import_json` or the UI import flow

**Checkpoint**: User Stories 1 AND 2 both work — export and import (Merge/Replace) round-trip a portfolio

---

## Phase 5: User Story 3 - Lossless snapshot export, restore, and backup (Priority: P1)

**Goal**: Export an exact `.loro` snapshot, restore one (reproducing the exact document and preserving peer convergence), and create a portable backup before a risky change.

**Independent Test**: Export a snapshot; restore it in a fresh instance → identical list that still converges with the original; back up, do a Replace, restore the backup → original state returns (spec US3; quickstart Scenarios 3 and 7)

### Implementation for User Story 3

- [X] T018 [US3] Add an "Export Snapshot" control in `crates/shell/src/ui.rs` (+ `web/styles.css`) with `UiEvent::ExportSnapshot`; handle it in `crates/app/src/lib.rs` by downloading `state.crdt.export_snapshot()` as `download_bytes("snapshot.loro", "application/octet-stream", &bytes)`; read-only (FR-004), reuse existing `CrdtDoc::export_snapshot()` unchanged
- [X] T019 [US3] Add a "Restore snapshot" file control (binary read via `FileReader::read_as_array_buffer` in `crates/shell/src/ui.rs`) with an explicit confirmation dialog, and `UiEvent::RestoreSnapshot { bytes: Vec<u8> }`; implement `restore_snapshot(app, bytes)` in `crates/app/src/lib.rs`: `CrdtDoc::from_snapshot(&bytes)` → on `Err`, `set_error(..)` and stop (current doc untouched, FR-011); on `Ok` (after confirm), swap `state.crdt` → `write_through_persist` → `rerender`; after the swap, reconcile stale `ViewParams` (a `selected_topic`/year absent from the restored document is treated as unset, per M3) (contracts/snapshot-backup.md)
- [X] T020 [US3] Add a "Back up first" affordance inside the Replace (`crates/shell/src/ui.rs`, US2) and Restore confirmation dialogs that triggers `ExportSnapshot` before the destructive action proceeds (FR-010); reuse T018’s path — no new format or storage
- [X] T021 [P] [US3] Extend `crates/shell/tests/convergence.rs` (or `recovery.rs`): assert `CrdtDoc::from_snapshot(&a.export_snapshot()).read_state()` equals `a.read_state()` and that a doc restored from A’s snapshot still converges with A under further exchanged updates (zero round-trip divergence, SC-003); assert a truncated snapshot yields `ImportError` and that a separately built "current" `CrdtDoc` is unchanged and still usable
- [X] T022 [US3] Run quickstart Scenario 3 (exact reproduction + convergence) and Scenario 7 (backup → Replace → restore backup) and fix any gap in the snapshot/restore/backup paths

**Checkpoint**: Lossless snapshot export/restore and pre-change backup work; the `.loro` format and sync model are unchanged

---

## Phase 6: User Story 4 - Invalid imports never damage the current document (Priority: P1)

**Goal**: Every unusable import (missing/malformed/wrong-shape/unsupported-version/truncated) is rejected with a clear message and leaves the active document — and the user’s place in it — exactly unchanged.

**Independent Test**: Attempt each bad import; confirm the task list, topics, order, and active search/filter/navigation are unchanged and a clear message appears; confirm nothing is sent to a peer (spec US4; quickstart Scenario 4)

### Implementation for User Story 4

- [X] T023 [US4] In `crates/app/src/lib.rs`, map every `core::interchange::ImportError` variant and the `shell::crdt::ImportError` (truncated/corrupt `.loro`) to a clear, non-destructive user message via the existing `set_error` path for both `import_json` and `restore_snapshot`; confirm the early-return on error performs no `apply`, no `send_update`, and no `write_through_persist` (FR-011/-013/-015)
- [X] T024 [P] [US4] Add a native test asserting the "active document unchanged" guarantee at the shell seam (the full JSON rejection matrix lives in T008, not here): in `crates/shell/tests/convergence.rs` assert `CrdtDoc::from_snapshot(truncated)` errors while a pre-populated `CrdtDoc` keeps its `read_state()` and remains usable, and that no `apply` is invoked when `validate_json` returns `Err`
- [X] T025 [US4] Run quickstart Scenario 4 (each invalid input leaves list/topics/order/active-filter unchanged with a clear message); confirm a rejected import causes **no view change** — the error surfaces via `set_error` while active search/filter/navigation (`ViewParams`) are untouched, i.e. the view is not reset or emptied

**Checkpoint**: Imports are provably safe — invalid input is atomic-rejected and the document and local view are intact

---

## Phase 7: User Story 5 - Imported changes reach connected peers (Priority: P2)

**Goal**: A successful Merge (and any lasting import result) is part of the shared document and appears on a connected peer without reload, like ordinary edits.

**Independent Test**: With two linked devices, Merge a JSON file on Peer A; the imported tasks appear on Peer B without reload; a rejected import sends nothing (spec US5; quickstart Scenario 6)

### Implementation for User Story 5

- [X] T026 [US5] Confirm `import_json(Merge)` in `crates/app/src/lib.rs` sends the `apply` update bytes when `peer.status().can_send_update()` (same path as `apply_command`); fix only if the merge commit produces empty update bytes or skips the send
- [X] T027 [P] [US5] Add a native dual-`LoroDoc` case in `crates/shell/tests/convergence.rs`: build merge `Op`s, `a.apply(&ops)`, `b.import(update_bytes)`, and assert `b.read_state()` shows the imported tasks and the (possibly collapsed) topic — SC-006 at the CRDT level
- [X] T028 [US5] Run quickstart Scenario 6 (Merge on Peer A appears on Peer B without reload) and confirm a rejected import produces no peer-visible change; fix gaps in `crates/app/src/lib.rs` or `crates/shell/src/crdt.rs`

**Checkpoint**: All five user stories independently functional; Release 0.4 completion conditions 1–6 covered

---

## Phase 8: Polish & Cross-Cutting Concerns

**Purpose**: Boundary/format checks, full test + quickstart walk, scope guardrails, release artifact

- [X] T029 [P] Run `cargo fmt --check` and `cargo xtask check-boundary`; confirm `crates/core` (including `interchange.rs`) imports none of `loro`/`web-sys`/`js-sys`/`wasm-bindgen`/`getrandom`/`qrcode`, and that `serde_json` is accepted
- [X] T030 [P] Run `cargo test -p core` and `cargo test -p shell` (interchange contract, `interchange_apply.rs`, snapshot round-trip in `convergence.rs`) and fix regressions
- [X] T031 Scope audit per spec Assumptions / plan: no second application state model or `TaskStore` type (interchange only projects to/from `TaskState`); only `master-task-list/v1` (no migration engine); no automatic/scheduled/cloud backup, no foreign-format import, no partial per-task import, no export encryption; `device_label` and other local-only data are **not** in the JSON schema; export is read-only — audit `crates/core/src/interchange.rs`, `crates/app/src/lib.rs`, `crates/shell/src/ui.rs`
- [X] T032 [P] Update `README.md` for Release 0.4: human-readable JSON export/import (Merge/Replace), lossless `.loro` snapshot export/restore, pre-change backup, and safe validation; keep the M3 taxonomy/QR and M2 recovery descriptions
- [X] T033 Repack `master-task-list.html` via `cargo xtask pack-html` and smoke-test on the packed single-file artifact: Export JSON → Import (Merge then Replace) → Export Snapshot → Restore snapshot
- [X] T034 Walk `specs/004-import-export-backup/quickstart.md` Scenarios 1–7 in full and fix any remaining gap

---

## Dependencies & Execution Order

### Phase Dependencies

- **Setup (Phase 1)** → **Foundational (Phase 2)**: blocks the JSON stories
- **US1 (Phase 3)**: after Foundational (`export_json`) — MVP
- **US2 (Phase 4)**: after Foundational (`validate_json`/`merge_ops`/`to_task_state`) and after US1 (reuses the download/UI chrome + file transport)
- **US3 (Phase 5)**: after Setup only (uses existing `CrdtDoc::export_snapshot`/`from_snapshot`); independent of the interchange module — can run in parallel with US1/US2 by a second person; its Back-up affordance (T020) touches the US2 Replace dialog, so sequence T020 after T014
- **US4 (Phase 6)**: after US2 and US3 (verifies the safety of both the JSON and snapshot import paths)
- **US5 (Phase 7)**: after US2 (Merge produces the synced update); depends on existing M1/M2 peer sync
- **Polish (Phase 8)**: after all desired stories

### User Story Dependencies

- **US1**: Foundational only
- **US2**: Foundational + US1 file-transport/UI chrome
- **US3**: Setup + existing `CrdtDoc` (not blocked by interchange); T020 waits on US2’s Replace dialog
- **US4**: US2 + US3 (both import paths exist to be checked)
- **US5**: US2 + existing peer sync

### Within Each User Story

- Helpers/models before the handlers that call them
- `core` pure functions before `shell`/`app` wiring
- Story implementation before its manual quickstart validation task

### Parallel Opportunities

- T002 // T003 in Setup (workspace `Cargo.toml` features vs. boundary check)
- T016 (shell test) can start once T007 lands, parallel to T015 (app handler)
- T021 (snapshot test) // the rest of US3 UI work once `export_snapshot`/`from_snapshot` exist (they already do)
- T024 // T027 native tests parallel to their stories’ manual tasks
- T029 // T030 // T032 in Polish
- US3 (Phase 5) can proceed in parallel with US1/US2 after Setup, since it edits `crdt`/`ui`/`app` snapshot paths, not `core::interchange`; serialize `ui.rs` edits in practice

---

## Parallel Example: Foundational

```bash
# Foundational is single-file (interchange.rs) so it is largely sequential:
# T004 (types) → T005 (export) → T006 (validate) → T007 (merge/replace) → T008 (tests)
# Setup, however, parallelizes:
Task: "Add web-sys file features to workspace Cargo.toml"      # T002
Task: "Run cargo xtask check-boundary (serde_json allowed)"    # T003
```

## Parallel Example: Polish

```bash
Task: "Run cargo fmt --check and cargo xtask check-boundary"   # T029
Task: "Run cargo test -p core and cargo test -p shell"         # T030
Task: "Update README.md for Release 0.4"                       # T032
```

---

## Implementation Strategy

### MVP First (User Story 1 only)

1. Setup → Foundational → US1 → validate quickstart Scenario 1
2. This alone proves the release premise — the portfolio is portable out of browser storage as readable JSON (completion condition 1)

### Incremental Delivery

1. Setup + Foundational → pure interchange module ready, no UI yet
2. US1 → Export JSON (MVP)
3. US2 → Import JSON (Merge/Replace) — reconstruct + the Merge/Replace distinction
4. US3 → lossless snapshot export/restore + pre-change backup
5. US4 → invalid-import safety proven end-to-end
6. US5 → imported changes sync to a connected peer
7. Polish → boundary, tests, quickstart, README, pack

### Notes

- No second application state model and no `TaskStore` type — the PRD names map to the pure `core::interchange` functions plus the existing `CrdtDoc`/`TaskState` (research.md, plan.md)
- JSON is a **projection** (`master-task-list/v1`, hand-written DTO), never `#[derive]`d on `TaskState`; the `.loro` snapshot is canonical/lossless
- Merge = `Op`s through `CrdtDoc::apply` (syncs to peers natively); Replace/restore = validate-before-swap of `AppState.crdt` (atomic; safest while disconnected)
- Every import validates fully before touching live state; a rejected import changes nothing and sends nothing
- Only `v1` ships — unsupported versions are rejected, not migrated (no speculative migration engine)
- `serde_json` stays out of the forbidden list; `core` remains free of `loro`/`web-sys`/`js-sys`/`wasm-bindgen`/`getrandom`/`qrcode`
