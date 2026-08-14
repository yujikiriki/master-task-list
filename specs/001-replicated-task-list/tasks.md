# Tasks: Direct Replicated Task List (Milestone 1 / Release 0.1)

**Input**: Design documents from `/specs/001-replicated-task-list/`

**Prerequisites**: plan.md, spec.md, research.md, data-model.md, contracts/

**Tests**: Not requested as TDD in the spec — no dedicated failing-first test phases. Polish includes plan/quickstart `cargo test` validation.

**Organization**: Phases by user story (US1–US4). Remediated after analyze decisions (Q1–Q10).

## Format: `[ID] [P?] [Story] Description`

- **[P]**: Parallelizable
- **[Story]**: US1–US4
- Paths: `crates/core`, `crates/shell` (`crdt.rs`, `peer.rs`, `pairing.rs`, `ui.rs`), `crates/app`, `web/`, `xtask/`

---

## Phase 1: Setup (Shared Infrastructure)

**Purpose**: Cargo workspace, crate skeletons, tooling, static web shell

- [X] T001 Create workspace layout with `Cargo.toml`, `crates/core/`, `crates/shell/`, `crates/app/`, `web/`, and `xtask/` per `specs/001-replicated-task-list/plan.md`
- [X] T002 Initialize `crates/core/Cargo.toml` as a pure library (no `loro`, `web-sys`, `js-sys`, `wasm-bindgen`, `getrandom`) with `crates/core/src/lib.rs` module declarations
- [X] T003 Initialize `crates/shell/Cargo.toml` with `loro`, `wasm-bindgen`, `web-sys`, `js-sys`, `serde`, `serde_json`, `uuid`, and `getrandom` (JS backend) plus path dep on `core`; stub `crates/shell/src/lib.rs`
- [X] T004 Initialize `crates/app` as `cdylib`/`wasm-bindgen` entry depending on `shell` + `core` in `crates/app/Cargo.toml` and `crates/app/src/lib.rs`
- [X] T005 [P] Add `web/index.html` and `web/styles.css` placeholders for the single-page host
- [X] T006 [P] Add `xtask/src/main.rs` skeleton with subcommands placeholders for `check-boundary`, `build-seed`, and `pack-html`
- [X] T007 [P] Configure `rustfmt` / `clippy` workspace defaults (e.g. `rust-toolchain.toml` or `.cargo/config.toml` as needed for `wasm32-unknown-unknown`)

---

## Phase 2: Foundational (Blocking Prerequisites)

**Purpose**: Pure domain types, Command/Op/decide/project, CRDT seed from portfolio JSON, app loop — blocks all stories

**⚠️ CRITICAL**: No user story UI/sync work until this phase completes

- [X] T008 Implement domain newtypes and `Task` / `TaskState` / `Bucket` / `Metadata` in `crates/core/src/model.rs` per `specs/001-replicated-task-list/data-model.md`
- [X] T009 [P] Implement `Command`, `Op`, `Field`, `Value`, and `Rejected` in `crates/core/src/command.rs` per `specs/001-replicated-task-list/contracts/commands.md`
- [X] T010 Implement pure `decide` in `crates/core/src/decide.rs` (`AddTask`, `EditText`, `SetCompleted`, `MoveTask`, `Reclassify`) returning `Result<Vec<Op>, Rejected>`
- [X] T011 [P] Implement pure `project` + `View` / `ViewParams` / metrics in `crates/core/src/project.rs` per `specs/001-replicated-task-list/contracts/view.md`
- [X] T012 Export public API from `crates/core/src/lib.rs` (`model`, `command`, `decide`, `project`) with `#![deny(unsafe_code)]`
- [X] T013 Implement `shell::crdt` in `crates/shell/src/crdt.rs`: `from_embedded_snapshot`, `apply`, `read_state`, `export_snapshot`, `import(..., Origin)` per `specs/001-replicated-task-list/contracts/crdt.md`
- [X] T014 Map Loro document shape (`meta` LoroMap + `tasks` MovableList of task maps including `metadata`) inside `crates/shell/src/crdt.rs`
- [X] T015 Implement `xtask` `build-seed` that converts `master-task-portfolio-state-2026-08-13T19-56-50-131Z.json` into a canonical Loro snapshot artifact (map export Done → `completed=true` with classification preserved; five commitment buckets only) under e.g. `crates/app/seed/` or `assets/`
- [X] T016 Embed the built snapshot and load it on startup in `crates/app/src/lib.rs` (or `crates/app/src/seed.rs`)
- [X] T017 Implement app event loop skeleton in `crates/app/src/lib.rs`: mint `TaskId` via shell `uuid`/`getrandom`, read clock for `Timestamp`, UI/`Command` → `decide(now, new_task_id)` → `crdt.apply` → `read_state` → `project` → render hook (no `shell::peer` yet)
- [X] T018 Implement `xtask` boundary check that fails if `crates/core` references forbidden crates; wire invoke in `xtask/src/main.rs`
- [X] T019 Stub `crates/shell/src/ui.rs`, `peer.rs`, and `pairing.rs` modules with documented M1 non-goals (no IndexedDB, QR, JSON I/O UI, history, taxonomy edit)

**Checkpoint**: Foundation ready — core pure; portfolio seed builds; `crdt` can seed/apply/read; app loop compiles for single-device wiring

---

## Phase 3: User Story 1 — Work the list alone on one device (Priority: P1) 🎯 MVP

**Goal**: One device can view the seeded portfolio and add/edit/complete/restore/reorder/reclassify/search/filter/navigate with live metrics — no peer required

**Independent Test**: Open the app on one device with no peer; exercise add, edit, complete, restore, reorder, reclassify among existing destinations, search, filter, navigate; metrics match the list (spec US1)

### Implementation for User Story 1

- [X] T020 [US1] Wire DOM event → `Command` parsing (text, bucket, year, topic, ids) with smart constructors at the boundary in `crates/shell/src/ui.rs`
- [X] T021 [US1] Render `View` into the DOM (task rows, sections, sticky toolbar chrome hooks) in `crates/shell/src/ui.rs`
- [X] T022 [US1] Implement add-task and edit-text flows through the app loop in `crates/app/src/lib.rs` + `crates/shell/src/ui.rs`
- [X] T023 [US1] Implement complete and restore (`SetCompleted`) without clearing classification in `crates/core/src/decide.rs` (verify) and UI controls in `crates/shell/src/ui.rs`
- [X] T024 [US1] Implement reorder via `MoveTask` / MovableList move in `crates/shell/src/crdt.rs` and drag/reorder UI in `crates/shell/src/ui.rs`
- [X] T025 [US1] Implement reclassify among seed-existing bucket/year/topic destinations in `crates/shell/src/ui.rs` (reject unknown topics via `decide`)
- [X] T026 [US1] Implement search, bucket filter, year filter, and bucket/topic navigation as `ViewParams`-only state in `crates/shell/src/ui.rs` + `crates/core/src/project.rs`
- [X] T027 [US1] Display total / done / outstanding / completion metrics from `View` in `crates/shell/src/ui.rs`
- [X] T028 [US1] Ensure initial render shows full embedded portfolio after seed import in `crates/app/src/lib.rs`

**Checkpoint**: US1 MVP — single-device list usable offline for the session (refresh reloads seed; no IndexedDB)

---

## Phase 4: User Story 2 — Pair two LAN devices and share live changes (Priority: P1)

**Goal**: Manual pairing payloads, one reliable ordered DataChannel, snapshot exchange on open, then local-update bytes; live edits converge without reload; `ViewParams` preserved

**Independent Test**: Laptop + LAN device; offer/answer paste; confirm link; edit across peers; both converge (spec US2 / quickstart Scenario D steps 1–11)

### Implementation for User Story 2

- [X] T029 [US2] Implement manual SDP offer/answer pairing-payload helpers in `crates/shell/src/pairing.rs` per `specs/001-replicated-task-list/contracts/peer-sync.md`
- [X] T030 [US2] Implement `shell::peer` with `RTCPeerConnection({ iceServers: [] })` and one reliable ordered `RTCDataChannel` in `crates/shell/src/peer.rs`
- [X] T031 [US2] On DataChannel open, exchange full Loro snapshots both ways via `crdt.export_snapshot` / `import(..., Origin::Remote)` in `crates/shell/src/peer.rs` + `crates/app/src/lib.rs`
- [X] T032 [US2] Subscribe to `crdt` local updates and send binary update bytes only for local origin in `crates/shell/src/crdt.rs` + `crates/shell/src/peer.rs`
- [X] T033 [US2] On channel message, `import` as `Origin::Remote` and re-project/render without rebroadcast in `crates/app/src/lib.rs`
- [X] T034 [US2] Preserve local `ViewParams` (search/filters/nav) across remote import and snapshot-handshake re-project in `crates/app/src/lib.rs` + `crates/shell/src/ui.rs`
- [X] T035 [US2] Add pairing UI (copy/paste offer & answer payloads, connection status) in `crates/shell/src/ui.rs`
- [X] T036 [US2] Surface pairing/import failures as user-visible errors without aborting the local list in `crates/shell/src/ui.rs` + `crates/shell/src/pairing.rs`

**Checkpoint**: US1 + US2 — live LAN sync with no server

---

## Phase 5: User Story 3 — Disconnect, diverge, reconnect, and converge again (Priority: P1)

**Goal**: After disconnect, each peer stays fully editable locally; after independent edits, a new pairing session converges both replicas again

**Independent Test**: Quickstart Scenario D disconnect→diverge→reconnect→converge / spec US3

### Implementation for User Story 3

- [X] T037 [US3] Implement explicit disconnect that tears down PeerConnection/DataChannel while leaving `shell::crdt` usable in `crates/shell/src/peer.rs` + `crates/app/src/lib.rs`
- [X] T038 [US3] Ensure post-disconnect local Commands still follow decide→apply→project→render with no network calls required in `crates/app/src/lib.rs`
- [X] T039 [US3] Support a fresh pairing round after disconnect (new offer/answer payloads) that re-runs snapshot exchange then local-update sync in `crates/shell/src/pairing.rs` + `crates/shell/src/peer.rs`
- [X] T040 [US3] Verify divergent offline Ops merge correctly on reconnect (native dual-doc exercise or documented manual matrix) using `crates/shell/src/crdt.rs` apply/import paths; scalar text = Loro LWW

**Checkpoint**: Full Milestone 1 sync thesis

---

## Phase 6: User Story 4 — Session-local offline use and one-file release (Priority: P2)

**Goal**: Visual character, offline-open without network errors, single `master-task-list.html`; document session-local (refresh → seed) limitation

**Independent Test**: Network blocked; visual review; one HTML file; refresh restores seed (spec US4)

### Implementation for User Story 4

- [X] T041 [US4] Apply Master Task List visual language in `web/styles.css` (serif primary, sans utility, light ground, thin borders, square controls, sticky toolbar, responsive nav, print rules, minimal motion)
- [X] T042 [US4] Structure DOM chrome in `crates/shell/src/ui.rs` + `web/index.html` for wide left nav and narrow horizontal nav without decorative gradients/icon clutter
- [X] T043 [US4] Confirm app startup and US1 flows do not require network (no fetch to servers) in `crates/app/src/lib.rs` / `crates/shell/src/peer.rs`
- [X] T044 [US4] Implement `xtask` pack step that emits single-file `master-task-list.html` (inline WASM/JS/CSS) in `xtask/src/main.rs` and document invoke path in repo root `README.md`
- [X] T045 [US4] Smoke-open packed `master-task-list.html` locally and fix load/path issues in `web/index.html` / pack output
- [X] T046 [US4] Document M1 session-local behavior (refresh reloads seed; IndexedDB deferred) in `README.md` and/or `web/index.html` user-visible copy if appropriate

**Checkpoint**: Distributable Release 0.1 artifact matches one-file + visual + honest durability scope

---

## Phase 7: Polish & Cross-Cutting Concerns

**Purpose**: Boundary enforcement, validation against quickstart, M1 scope guardrails

- [X] T047 [P] Run `xtask` boundary check and fix any `crates/core` dependency leaks
- [X] T048 [P] Add focused native unit tests for `decide` / `project` order & metrics invariants in `crates/core/tests/` or `crates/core/src/*.rs` test modules (quickstart Scenario A)
- [X] T049 [P] Add native dual-`LoroDoc` convergence tests for apply/import/origin gating in `crates/shell/tests/convergence.rs` (quickstart Scenario B)
- [X] T050 Walk `specs/001-replicated-task-list/quickstart.md` Scenarios C–E and fix gaps in `crates/app/src/lib.rs`, `crates/shell/src/ui.rs`, and `crates/shell/src/peer.rs` as needed
- [X] T051 Confirm M1 non-goals absent by auditing `crates/shell/src/` and `web/` for IndexedDB, QR, JSON import/export UI, history/undo UI, and create/rename topic UI
- [X] T052 [P] Trim dead stubs/comments in `crates/` and ensure commit-ready `wasm32-unknown-unknown` build via workspace `Cargo.toml`

---

## Dependencies & Execution Order

### Phase Dependencies

- **Phase 1 Setup** → **Phase 2 Foundational** (blocks stories)
- **US1** after Foundational (MVP)
- **US2** after US1 loop + `crdt`
- **US3** after US2 pairing/DataChannel
- **US4** after US1 minimum (pack after app works); ideally after US2/US3 for full demo artifact
- **Polish** last

### User Story Dependencies

- **US1**: Foundational only
- **US2**: Needs US1 Commands through `crdt`
- **US3**: Needs US2 disconnect/reconnect
- **US4**: Visual/packaging; SC-006 after pack

### Parallel Opportunities

- T005–T007 after T001
- T009 // T011 after T008
- T047–T049 in Polish
- T041 CSS can overlap US2 if US1 DOM exists

---

## Implementation Strategy

### MVP First (US1)

1. Setup → Foundational (including **build-seed** from portfolio JSON) → US1 → validate Scenario C

### Milestone 1 complete

US1 + US2 + US3 + US4 + Polish

### Notes

- Code modules: `crdt` / `peer` / `pairing` / `ui` — not `TaskStore` / `PeerManager`
- Seed source: `master-task-portfolio-state-2026-08-13T19-56-50-131Z.json`
- No IndexedDB / QR / JSON UI / history / editable taxonomy in M1
- Refresh reloads seed (accepted)
- Preserve `ViewParams` on remote updates
- Scalar text LWW via Loro
