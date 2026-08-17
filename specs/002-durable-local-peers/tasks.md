# Tasks: Durable Local-First Peers (Milestone 2 / Release 0.2)

**Input**: Design documents from `/specs/002-durable-local-peers/`

**Prerequisites**: plan.md, spec.md, research.md, data-model.md, contracts/, quickstart.md

**Tests**: Not requested as TDD in the spec — no dedicated failing-first test phases, matching Milestone 1's convention. Native tests for the new pure recovery logic are still included (Foundational + Polish) because the design specifically split that logic out to be natively testable (plan.md Constitution Check, Principle VIII).

**Organization**: Phases by user story (US1–US5), in spec.md priority order (P1, P1, P1, P2, P2).

## Format: `[ID] [P?] [Story] Description`

- **[P]**: Parallelizable (different files, no dependency on an incomplete task)
- **[Story]**: US1–US5
- Paths: `Cargo.toml`, `crates/shell/` (`store.rs`, `crdt.rs`, `peer.rs`, `pairing.rs`, `ui.rs`, `tests/`), `crates/app/src/lib.rs`, `web/`

---

## Phase 1: Setup (Shared Infrastructure)

**Purpose**: Add the IndexedDB surface this milestone needs; no new crate

- [X] T001 Add IndexedDB `web-sys` feature flags (`IdbFactory`, `IdbOpenDbRequest`, `IdbDatabase`, `IdbObjectStore`, `IdbTransaction`, `IdbTransactionMode`, `IdbRequest`, `IdbVersionChangeEvent`) to the `web-sys` dependency in `Cargo.toml`; run `cargo check -p shell` to confirm the flags exist for the pinned `web-sys` version and adjust names if the crate uses different ones
- [X] T002 [P] Declare the new `pub mod store;` in `crates/shell/src/lib.rs` (wasm32-gated submodule for the effectful half, matching how `peer`/`ui` are gated; the pure half stays ungated) and create the empty `crates/shell/src/store.rs` file with the module doc comment describing LocalStore/IndexedDB per `contracts/local-store.md`

**Checkpoint**: Workspace compiles with the new feature flags and empty module; no behavior yet

---

## Phase 2: Foundational (Blocking Prerequisites)

**Purpose**: The `shell::store` types and pure recovery logic every user story in this milestone needs

**⚠️ CRITICAL**: No user-story work in this milestone can begin until this phase is complete

- [X] T003 Implement `LocalStoreRecord { schema_version, current_snapshot, previous_snapshot, device_label }` and `RecoveryOutcome { NoLocalState, Loaded, RecoveredFromPrevious, Unrecoverable }` as plain, ungated (native-buildable) types in `crates/shell/src/store.rs` per `data-model.md`
- [X] T004 Implement pure `select_recovery(current: Option<&[u8]>, previous: Option<&[u8]>) -> RecoveryOutcome` in `crates/shell/src/store.rs`, trying `CrdtDoc` import of `current` first then `previous`, with no `#[cfg(target_arch = "wasm32")]` gate and no I/O, per `contracts/local-store.md`
- [X] T005 [P] Add a `CrdtDoc` constructor for "import bytes into a fresh doc" reusable by both the embedded-seed path and the local-snapshot path (e.g. generalize/alias `from_embedded_snapshot`'s body in `crates/shell/src/crdt.rs`) so `select_recovery` and the boot path share one "fresh doc + import" code path and never call `set_peer_id`
- [X] T006 Implement the wasm32-gated `LocalStore` effectful shell in `crates/shell/src/store.rs`: `open() -> Result<LocalStore, StoreError>` (open/create the `master-task-list` database and `local_store` object store) and `load() -> Result<Option<LocalStoreRecord>, StoreError>`, per `contracts/local-store.md` schema
- [X] T007 Implement `LocalStore::save_snapshot(&self, bytes: &[u8], schema_version: u32) -> Result<(), StoreError>` in `crates/shell/src/store.rs` as one atomic `readwrite` IndexedDB transaction that rotates the existing `current_snapshot` into `previous_snapshot` before writing the new `current_snapshot` and `schema_version` (research.md: "one atomic transaction satisfies write-previous-before-current")
- [X] T008 [P] Implement `LocalStore::save_device_label(&self, label: &str) -> Result<(), StoreError>` in `crates/shell/src/store.rs` as an independent, non-debounced write
- [X] T009 [P] Extend `PeerStatus` in `crates/shell/src/peer.rs` from `{Idle, Connecting, Connected, Disconnected, Failed}` to `{Disconnected, Pairing, Connecting, Connected, Syncing, Synced, Error}` per `contracts/connection-state.md`; update every existing `set_status`/match call site in `peer.rs` to the new variant names (`Idle`→`Disconnected` initial state, `Failed`→`Error`) so the crate still compiles — do not yet emit `Pairing`/`Syncing`/`Synced` transitions (that wiring is US4's task)
- [X] T010 [P] Add native tests for `select_recovery` in `crates/shell/tests/recovery.rs`: good `current` → `Loaded`; corrupt `current` + good `previous` → `RecoveredFromPrevious`; both corrupt → `Unrecoverable`; both absent → `NoLocalState`

**Checkpoint**: `shell::store` compiles and is unit-tested for its pure decision logic; `PeerStatus` has its final 7-variant shape (transitions still M1-only); nothing in `crates/app` has changed yet — no user-visible behavior change until a story phase wires it in

---

## Phase 3: User Story 1 - Close the browser and get everything back (Priority: P1) 🎯 MVP

**Goal**: A single device durably persists task state across a full browser close/reopen and recovers it on next boot with no peer involved

**Independent Test**: Add/edit/complete/reorder/reclassify tasks on one device with no peer ever connected, close the browser entirely, reopen, and confirm the exact same state (spec US1; quickstart Scenario B)

### Implementation for User Story 1

- [X] T011 [US1] Change `boot()` in `crates/app/src/lib.rs` to run inside `spawn_local` (async): call `LocalStore::open()` + `LocalStore::load()`, pass the result to `select_recovery`, and only render the embedded seed for `RecoveryOutcome::NoLocalState` (per `contracts/local-store.md` boot contract — "load IndexedDB before rendering the canonical seed")
- [X] T012 [US1] For `RecoveryOutcome::Loaded`, construct the app's `CrdtDoc` from `current_snapshot` (via the shared fresh-doc-import path from T005) instead of the embedded seed, in `crates/app/src/lib.rs`
- [X] T013 [US1] Implement a debounced save scheduler in `crates/app/src/lib.rs` (or a small helper in `crates/shell/src/store.rs`) using `window.setTimeout`/`clearTimeout`: on trigger, `crdt.export_snapshot()` then `LocalStore::save_snapshot(bytes, schema_version)`
- [X] T014 [US1] Call the debounce scheduler from the end of `apply_command`'s success path (local mutation) in `crates/app/src/lib.rs`, whenever `!update.is_empty()`
- [X] T015 [US1] Add `visibilitychange` (state `hidden`) and `pagehide` listeners in `crates/app/src/lib.rs` that immediately flush any pending debounced save (cancel the timeout, run the save now) per research.md's flush-on-hide decision
- [X] T016 [US1] Persist `device_label`'s current value at boot if `LocalStoreRecord` carried one, and initialize a placeholder (e.g. "Paired device") when absent, in `crates/app/src/lib.rs`

**Checkpoint**: User Story 1 is independently functional — durable close/reopen recovery works for a single device with no peer

---

## Phase 4: User Story 2 - Work fully offline, indefinitely, without any peer (Priority: P1 — sequenced after US1 in this task list because it hardens US1's save/load path, not because it is lower priority)

**Goal**: Confirm and lock in that no capability in this release ever blocks on, or requires, a peer being present — including on the very first save when no `previous_snapshot` exists yet

**Independent Test**: Full local task-management flow across ≥3 close/reopen cycles on a device that has never paired (spec US2; quickstart Scenario B repeated)

### Implementation for User Story 2

- [X] T017 [US2] Verify and, if needed, fix `LocalStore::save_snapshot` (T007) to handle the first-ever save correctly when no prior record exists (`previous_snapshot` stays absent rather than erroring) in `crates/shell/src/store.rs`
- [X] T018 [US2] Make `LocalStore::open()`/`load()` failures (e.g. IndexedDB blocked by browser privacy settings) fall back to booting as `RecoveryOutcome::NoLocalState` rather than failing app startup, in `crates/app/src/lib.rs`, per `contracts/local-store.md` Failure table
- [X] T019 [US2] Audit `boot()` and the debounce/save path in `crates/app/src/lib.rs` to confirm no code path awaits, requires, or errors on `state.peer` being present or connected

**Checkpoint**: User Stories 1 AND 2 both work independently — durability and zero-peer-dependency are both proven

---

## Phase 5: User Story 3 - Diverge offline across restarts, then reconnect and converge (Priority: P1)

**Goal**: Two devices that already synced can each fully close, reopen independently, edit offline, and converge again on reconnect — proving durability and M1's convergence compose correctly

**Independent Test**: Full Milestone 2 demonstration script — sync, close both, reopen both, diverge, reconnect, converge (spec US3; quickstart Scenario C)

### Implementation for User Story 3

- [X] T020 [US3] Call the debounce scheduler (T013) from the success branch of `on_peer_message` (remote-origin import) in `crates/app/src/lib.rs`, **not** from `shell::crdt`'s local-update subscription — that subscription is deliberately broadcast-suppressed for `Origin::Remote` (see `crdt.rs`'s `BroadcastGuard`) and reusing it here would silently skip persisting peer-merged changes (data-model.md lifecycle note)
- [X] T021 [US3] Confirm (native test or documented manual check) that a `CrdtDoc` restored via `select_recovery`/T012 still participates correctly in the existing M1 full-snapshot-exchange-on-open flow (`contracts/peer-sync.md`) — no special-casing should be needed since it's the same `CrdtDoc` shape, but verify explicitly since this is the milestone's primary completion scenario
- [X] T022 [US3] Run quickstart.md Scenario C end-to-end (laptop + Android) and fix any gap found in `crates/app/src/lib.rs`, `crates/shell/src/store.rs`, or `crates/shell/src/peer.rs`

**Checkpoint**: Full Milestone 2 sync-plus-durability thesis proven end-to-end

---

## Phase 6: User Story 4 - See who else is connected (Priority: P2)

**Goal**: Live connection-state indicator through the 7-state machine, plus a local, unsynced human-readable nickname for the paired device

**Independent Test**: Pair two devices, watch the indicator move through states, disconnect, and confirm the local nickname is per-device and never transmitted (spec US4; quickstart Scenario D)

### Implementation for User Story 4

- [X] T023 [US4] Wire the full `PeerStatus` transition sequence from `contracts/connection-state.md` into `crates/shell/src/peer.rs` / `crates/app/src/lib.rs`: `Disconnected → Pairing` on `create_offer`/`accept_offer` start, `→ Connecting` once SDP is set, `→ Connected` on DataChannel `open`, `→ Syncing` when `on_channel_open`'s snapshot exchange begins, `→ Synced` once the initial remote snapshot import completes
- [X] T024 [US4] Add `Ui::set_peer_label`/read a `device_label` input in `crates/shell/src/ui.rs` and `web/index.html`, shown next to the connection-state indicator whenever `PeerStatus` is anything other than `Disconnected`/`Error`
- [X] T025 [US4] Wire the `device_label` input's change event to `LocalStore::save_device_label` (T008) in `crates/app/src/lib.rs`, confirming the value is never written into a `PairingPayload` (`crates/shell/src/pairing.rs`) or sent as a DataChannel frame (`crates/shell/src/peer.rs`)
- [X] T026 [US4] Update `crates/shell/src/ui.rs`'s peer-status rendering to display all 7 states distinctly (not just reuse the old 5-state strings) per `contracts/connection-state.md`

**Checkpoint**: Connection state and local peer naming are both visible and correctly scoped

---

## Phase 7: User Story 5 - Recover automatically from a corrupted save (Priority: P2)

**Goal**: A corrupted `current_snapshot` falls back to `previous_snapshot` automatically, with a clear, distinct user-facing notice; total loss is also clearly reported and never confused with a fresh install

**Independent Test**: Deliberately corrupt the latest local save via DevTools, reopen, confirm fallback and notice (spec US5; quickstart Scenario E)

### Implementation for User Story 5

- [X] T027 [US5] Add `Ui::set_recovery_notice` / `clear_recovery_notice` in `crates/shell/src/ui.rs` (mirroring the existing `set_error`/`clear_error` pair) and a notice element in `web/index.html`
- [X] T028 [US5] In `boot()` (`crates/app/src/lib.rs`), call `set_recovery_notice` with a "recovered from an earlier snapshot — very recent changes may be missing" message for `RecoveryOutcome::RecoveredFromPrevious`, and a distinct "no local state could be recovered" message for `RecoveryOutcome::Unrecoverable`; leave both cleared for `NoLocalState`/`Loaded`
- [X] T029 [US5] Run quickstart.md Scenario E end-to-end (corrupt `current_snapshot` only, then corrupt/remove both generations) and confirm the two distinct notices from T028 appear at the right times and never appear for a genuine first run

**Checkpoint**: All five user stories independently functional; Milestone 2 completion checklist fully covered

---

## Phase 8: Polish & Cross-Cutting Concerns

**Purpose**: Boundary enforcement, validation against quickstart, scope guardrails

- [X] T030 [P] Run `xtask check-boundary` and confirm it still passes unchanged (this milestone does not touch `crates/core`)
- [X] T031 [P] Run `cargo test -p shell` (including new `recovery.rs`) and `cargo test -p core` and fix any regressions
- [X] T032 Walk `specs/002-durable-local-peers/quickstart.md` Scenarios A–E in full and fix any gap found
- [X] T033 Confirm Milestone 2 non-goals absent by auditing `crates/shell/src/store.rs`, `peer.rs`, and `pairing.rs`: no incremental update/operation log persisted, no `set_peer_id` call anywhere, no `device_label` field added to `PairingPayload` or any DataChannel frame type
- [X] T034 [P] Update `README.md`'s "Session-local durability (M1)" section and "Milestone 1 non-goals" list to reflect Milestone 2's durable behavior (remove "IndexedDB persistence" from the non-goals list; describe the new close/reopen recovery and corruption fallback)
- [X] T035 Repack `master-task-list.html` via `xtask pack-html` and smoke-test close/reopen durability against the packed single-file artifact (not just the dev multi-file host)

---

## Dependencies & Execution Order

### Phase Dependencies

- **Setup (Phase 1)** → **Foundational (Phase 2)**: blocks all user stories in this milestone
- **US1 (Phase 3)**: after Foundational; no dependency on other stories in this milestone
- **US2 (Phase 4)**: after Foundational; builds directly on US1's save/load path (T017–T019 harden T007/T011), so implement after US1
- **US3 (Phase 5)**: after US1 (needs durable save/load working) and after M1's existing peer-sync (unchanged); T020 specifically depends on US1's debounce scheduler (T013)
- **US4 (Phase 6)**: after Foundational's `PeerStatus` shape (T009); independent of US1/US2/US3's persistence work, but connection-state transitions during US3's reconnect are easier to verify once US4 lands — implement after US3 for a coherent demo, though the code itself has no hard dependency
- **US5 (Phase 7)**: after US1 (needs the boot/`select_recovery` wiring from T011–T012) and after US4's notice-shaped UI pattern is established (T027 mirrors `set_error`, no hard dependency on US4's other tasks)
- **Polish (Phase 8)**: after all desired stories are complete

### Parallel Opportunities

- T001 // T002 in Setup
- T005 // T008 // T009 // T010 in Foundational (different files/functions, no interdependency)
- T024 // T026 in US4 (both `ui.rs`, but distinct rendering concerns — verify no merge conflict before parallelizing in practice)
- T030 // T031 // T034 in Polish

---

## Implementation Strategy

### MVP First (User Story 1 only)

1. Setup → Foundational → US1 → validate quickstart Scenario B
2. This alone proves the milestone's headline promise: durable close/reopen recovery, single device, no peer

### Milestone 2 complete

US1 + US2 + US3 + US4 + US5 + Polish — implemented and checked off T001–T035. Browser proof lives in `e2e/` (scenarios B–E against the packed HTML). Known follow-up, not in this spec: `#disconnect` re-enters `RefCell` (documented in `e2e/README.md`); the suite uses reload for close/reopen, matching US1/US3.

### Incremental Delivery

1. Setup + Foundational → durability primitives ready, no behavior change yet
2. US1 → durable single-device recovery (MVP)
3. US2 → confirm/harden zero-peer-dependency edge cases
4. US3 → full two-device diverge/reconnect/converge across restarts (headline demo)
5. US4 → connection-state visibility + local peer naming
6. US5 → corruption fallback safety net
7. Polish → boundary check, quickstart walk, README, repack

### Notes

- No new crate — IndexedDB via existing `web-sys` dependency, same style as `peer.rs`'s raw WebRTC bindings
- `shell::store`'s decision logic (`select_recovery`) is portable/native-testable, matching `shell::crdt`; only the actual IndexedDB calls are wasm32-gated, matching `peer.rs`/`ui.rs`
- No incremental persistence log; no `set_peer_id`; `device_label` never crosses a peer channel
- Debounce-save must be armed from both local mutation and remote-origin import call sites (T014, T020) — never from the broadcast-suppressed local-update subscription alone
