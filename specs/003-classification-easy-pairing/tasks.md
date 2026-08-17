# Tasks: Classification and Easy Pairing (Milestone 3 / Release 0.3)

**Input**: Design documents from `/specs/003-classification-easy-pairing/`

**Prerequisites**: plan.md, spec.md, research.md, data-model.md, contracts/, quickstart.md

**Status**: Complete

**Closed**: 2026-08-17

**Tests**: Not requested as TDD in the spec — no dedicated failing-first test phases, matching Milestones 1–2. Native tests for `decide` / `project` / `Op::SetTopic` round-trip / `qr_svg` are still included (Foundational, US2, US3, Polish) because the design split that logic out to be natively testable (plan.md Constitution Check, Principle VIII).

**Organization**: Phases by user story (US1–US5), in spec.md priority order (P1, P1, P1, P1, P2).

## Format: `[ID] [P?] [Story] Description`

- **[P]**: Parallelizable (different files, no dependency on an incomplete task)
- **[Story]**: US1–US5
- Paths: `Cargo.toml`, `crates/core/` (`model.rs`, `command.rs`, `decide.rs`, `project.rs`, `lib.rs`), `crates/shell/` (`crdt.rs`, `pairing.rs`, `ui.rs`, `lib.rs`, `tests/`), `crates/app/src/lib.rs`, `xtask/src/main.rs`, `web/styles.css`

---

## Phase 1: Setup (Shared Infrastructure)

**Purpose**: Add the QR encoder crate and browser media surface this milestone needs; keep `core` forbidden from both

- [x] T001 Add workspace dependency `qrcode = { version = "0.14", default-features = false, features = ["std", "svg"] }` in `Cargo.toml` and depend on it from `crates/shell/Cargo.toml` only (not `crates/core`); add `web-sys` features needed for QR scan (`HtmlVideoElement`, `HtmlCanvasElement`, `CanvasRenderingContext2d`, `MediaDevices`, `MediaStream`, `MediaStreamConstraints`, `NavigatorMediaDevices`, `BarcodeDetector` / `DetectedBarcode` if the pinned `web-sys` exports them) in the workspace `web-sys` feature list in `Cargo.toml`; run `cargo check -p shell` and drop or replace any feature name the crate does not provide (BarcodeDetector may instead be a `#[wasm_bindgen] extern` in T021)
- [x] T002 [P] Extend the forbidden-dependency list in `xtask/src/main.rs` `check_boundary()` to include `qrcode`, so `crates/core` cannot depend on or import it; run `cargo xtask check-boundary` and confirm it still passes

**Checkpoint**: Workspace compiles with `qrcode` available to shell; boundary check still green; no behavior yet

---

## Phase 2: Foundational (Blocking Prerequisites)

**Purpose**: Topic identity/name constructors, create/rename commands, `Op::SetTopic` apply, and `project()` derivation every taxonomy story needs

**⚠️ CRITICAL**: No user-story work in this milestone can begin until this phase is complete

- [x] T003 Change `TopicName` in `crates/core/src/model.rs` to `try_new` (trim; reject empty/whitespace-only), matching `TaskText`; add `TopicId::from_name(&TopicName)` so the id **is** the trimmed name (not a UUID); update call sites in `crates/core/src/decide.rs`, `crates/core/src/project.rs`, `crates/shell/src/crdt.rs` (on `read_state`, **skip** entries whose stored name fails `try_new` — do not panic and do not invent a fallback key), `crates/shell/tests/convergence.rs`, `crates/shell/tests/recovery.rs`, and `xtask/src/main.rs`
- [x] T004 [P] Add `Command::CreateTopic { id, name }`, `Command::RenameTopic { id, name }`, `Op::SetTopic { id, name }`, `Op::RemoveTopic { id }`, and `Rejected::{EmptyTopicName, DuplicateTopicName, TopicIdNameMismatch}` in `crates/core/src/command.rs` per `contracts/taxonomy.md`; keep existing `UnknownTopic` for rename-of-missing-id and reclassify/add
- [x] T005 Implement `decide` arms for `CreateTopic` and `RenameTopic` in `crates/core/src/decide.rs`: reject empty names, reject `CreateTopic` when `id` ≠ trimmed name (`TopicIdNameMismatch`), reject duplicate names (trimmed, case-sensitive, excluding the topic being renamed), reject rename of unknown id; `CreateTopic` emits `SetTopic` only; `RenameTopic` emits `SetTopic` (new key) + `RemoveTopic` (old key) + `SetField { Topic }` for every task that stored the old id
- [x] T006 Apply `Op::SetTopic` and `Op::RemoveTopic` in `crates/shell/src/crdt.rs` `apply`: insert/delete `meta.topics` keys then the existing commit / local-update export path (no new broadcast mechanism)
- [x] T007 Extend `View` / `ViewParams` in `crates/core/src/project.rs` with `available_topics: Vec<(TopicId, String)>` (every `state.topics` entry, empty included), `available_years: Vec<String>` (distinct years on tasks, sorted), and `selected_topic: Option<TopicId>` on `ViewParams`; apply `selected_topic` in `visible()`; if `selected_topic` is absent from `state.topics`, treat it as unset (do not render an empty list); stop dropping taxonomy-only empty topics from the data the UI will use for nav (occupied bucket grouping may still omit empty buckets)
- [x] T008 [P] Document next to `mint_task_id()` in `crates/shell/src/lib.rs` that topic ids are **not** UUID-minted: `CreateTopic.id` is `TopicId::from_name` in the UI (analyze F3: B). Do not add `mint_topic_id()`.
- [x] T009 Re-export new `Command` / `Op` / `Rejected` variants from `crates/core/src/lib.rs` if anything is not already covered by `pub use command::*`
- [x] T010 Add native tests in `crates/core/src/decide.rs` and `crates/core/src/project.rs`: create succeeds and appears in `available_topics` with zero tasks; empty names, duplicate names, and `id` ≠ name are rejected; rename inserts the new name, removes the old, and retargets tasks; `Reclassify` onto the new topic succeeds; `available_years` includes a newly assigned year; `selected_topic` filters visibility and a missing id is treated as unset

**Checkpoint**: `cargo test -p core` covers taxonomy decide/project; `shell::crdt` can apply `SetTopic`; nothing user-visible until a story phase wires UI

---

## Phase 3: User Story 1 - Organize the list with a living taxonomy (Priority: P1) 🎯 MVP

**Goal**: On one device, create a topic, rename a topic, reclassify by bucket/year/topic (including a newly created topic and a previously unseen year), and see navigation and filter values update from current document data. Done stays a derived view.

**Independent Test**: No peer. Create a topic (appears in nav and destinations while unused). Rename a topic (new name everywhere, old name gone). Move a task’s bucket, year, and topic. Complete it — Done still shows it with classification intact (spec US1; quickstart Scenario C)

### Implementation for User Story 1

- [x] T011 [US1] Add topic create/rename chrome (name field, create control, rename of an existing topic) to the markup in `crates/shell/src/ui.rs` `mount()` / `render()`, styled in `web/styles.css`, matching existing editorial chrome; after `TopicName::try_new`, set `id = TopicId::from_name(&name)` and emit `UiEvent::Command(Command::CreateTopic { id, name })` / `RenameTopic` (validation failures → existing `ValidationFailed`)
- [x] T012 [US1] Handle create/rename `Command`s in `crates/app/src/lib.rs` `handle_event` / `apply_command` only (do **not** mint a second id); reuse the existing apply → debounce-save path; on successful local `RenameTopic`, remap `ViewParams.selected_topic` from the old id to the new name if it was selected
- [x] T013 [US1] Change add/reclass year controls in `crates/shell/src/ui.rs` so the user can type a year that is not yet in `available_years` (datalist or adjacent input); keep Done out of bucket destination lists
- [x] T014 [US1] Rebuild add/reclass topic lists, year filter, and navigation from `View.available_topics` / `available_years` in `crates/shell/src/ui.rs`; list **all** taxonomy topics in nav (empty included); add a topic filter control bound to `ViewParams.selected_topic`
- [x] T015 [US1] Change `rerender` in `crates/app/src/lib.rs` to pass `View`’s `available_*` into `Ui::render` instead of separately collecting topics/years from `TaskState`; preserve search/bucket/year/`selected_topic` on `UiEvent::ViewParams`; remote import follows T007 (missing `selected_topic` id is unset)

**Checkpoint**: User Story 1 is independently functional — living taxonomy on one device, no peer required

---

## Phase 4: User Story 2 - Share new topics and moves with a connected peer (Priority: P1)

**Goal**: Create/rename/reclassify are lasting document mutations that appear on a linked peer without reload, including nav/filter values on both sides

**Independent Test**: Two linked devices. Peer A creates a topic; Peer B receives it; Peer B moves tasks into it; Peer A receives the moves; nav and filters match (spec US2; quickstart Scenario D)

### Implementation for User Story 2

- [x] T016 [US2] Add a native dual-`LoroDoc` case in `crates/shell/tests/convergence.rs`: A applies `CreateTopic`, B imports the update bytes, B applies `Reclassify` onto that topic, A imports; both `read_state().topics` and the task’s topic id match; rename on one side retargets tasks on the other after import; **two docs that `CreateTopic` the same trimmed name and exchange updates end with one topic**, not two
- [x] T017 [US2] Confirm `apply_command` in `crates/app/src/lib.rs` already `peer.send_update`s when `can_send_update()` for `SetTopic` / `RemoveTopic` / rename `SetField` ops (same as other mutations); fix only if taxonomy commits produce empty update bytes or skip the send
- [x] T018 [US2] Confirm remote import in `crates/app/src/lib.rs` re-reads `TaskState` (topics included), re-projects, and preserves search/bucket/year; if `selected_topic` is missing after a remote rename, it is treated as unset (T007) rather than an empty view
- [x] T019 [US2] Run quickstart.md Scenario D (laptop + Android, copy/paste pairing is enough) and fix any gap in `crates/shell/src/crdt.rs`, `crates/app/src/lib.rs`, or `crates/shell/src/ui.rs`

**Checkpoint**: User Stories 1 AND 2 both work — taxonomy is local-first and peer-synced

---

## Phase 5: User Story 3 - Pair two compatible devices by scanning a code (Priority: P1)

**Goal**: When at least one device can scan, the offer is scanned from a displayed QR. The answer is scanned if a camera is available, otherwise pasted. Same WebRTC/Loro path as copy/paste.

**Independent Test**: Laptop displays an offer QR; phone scans it. Phone shows an answer QR. Scan the answer if the laptop has a camera, otherwise paste it. Confirm a direct peer link and a lasting edit (spec US3; quickstart Scenario E)

### Implementation for User Story 3

- [x] T020 [US3] Implement pure `qr_svg(payload: &str) -> Result<String, QrError>` in `crates/shell/src/pairing.rs` using `qrcode` (`QrCode::new` on the UTF-8 bytes of `encode_payload`’s string, SVG render); on capacity/encode failure return `QrError` — never a truncated code; no wasm gate
- [x] T021 [US3] If `web-sys` lacks `BarcodeDetector` after T001, add a small `#[wasm_bindgen] extern` block for `BarcodeDetector` / `detect` / `rawValue` in wasm-gated `crates/shell/src/ui.rs` only (not `pairing.rs`); do not add a JS QR library or a Rust decoder crate
- [x] T022 [P] [US3] Add native tests in `crates/shell/tests/pairing_qr.rs`: `qr_svg` on a fixture `encode_payload` JSON returns SVG containing a `<svg` root; an oversized payload returns `Err`; export `qr_svg` from `crates/shell/src/lib.rs`
- [x] T023 [US3] When offer-out / answer-out text is set, call `qr_svg` and mount the SVG next to those fields in `crates/shell/src/ui.rs`; on `QrError`, show a visible message and leave the textarea usable
- [x] T024 [US3] Add a Scan control in `crates/shell/src/ui.rs` that feature-detects `BarcodeDetector`, requests `getUserMedia` (`facingMode: "environment"` then any camera), runs `detect` on a live `<video>`, and on `rawValue` fills the corresponding offer-in / answer-in field and triggers the existing accept-offer / accept-answer path
- [x] T025 [US3] If `BarcodeDetector` is missing, camera permission is denied, or detect fails, disable or hide Scan without setting `PeerStatus::Error` solely for that; keep pairing in `Pairing`/`Connecting` only when the user is actually exchanging payloads (`contracts/qr-pairing.md`)
- [x] T026 [US3] Run quickstart.md Scenario E (scan offer; paste answer if the laptop cannot scan) and fix gaps in `crates/shell/src/pairing.rs`, `ui.rs`, or `crates/app/src/lib.rs` — confirm no signaling/STUN/TURN was introduced in `crates/shell/src/peer.rs`

**Checkpoint**: QR pairing works on compatible devices; sync model unchanged

---

## Phase 6: User Story 4 - Copy/paste pairing still works every time (Priority: P1)

**Goal**: Copy/paste offer/answer remains complete and unhidden after QR lands; mixed-capability devices can finish a step by paste

**Independent Test**: On the QR-enabled build, pair using only textareas; also confirm a no-camera device is not blocked (spec US4; quickstart Scenario F)

### Implementation for User Story 4

- [x] T027 [US4] Audit the pairing panel in `crates/shell/src/ui.rs` so offer/answer textareas and Create/Accept buttons stay visible and enabled when QR is shown; QR is additive, not a replacement
- [x] T028 [US4] Confirm a scan failure or missing camera leaves the user able to paste into the same fields and complete accept-offer / accept-answer in `crates/app/src/lib.rs` (existing handlers); add a short in-panel note only if the scan path failed, not a hard error
- [x] T029 [US4] Run quickstart.md Scenario F (copy/paste only, QR present) and Scenario E’s mixed-capability edge (display without scan) and fix any gap

**Checkpoint**: Copy/paste contract from Milestone 1 is intact on the Milestone 3 build

---

## Phase 7: User Story 5 - See who is connected right now (Priority: P2)

**Goal**: A short list of *currently* connected peers — zero or one row for the existing single session — using the local `device_label`

**Independent Test**: While linked, the list shows one nickname row; after disconnect it is empty without reload; Pairing/Connecting do not look connected (spec US5; quickstart Scenario G)

### Implementation for User Story 5

- [x] T030 [US5] Add a connected-peers list element in `crates/shell/src/ui.rs` `mount()` / `render()`, styled in `web/styles.css`: one row labeled with `device_label` when `PeerStatus` is `Connected`, `Syncing`, or `Synced`; zero rows for `Disconnected`, `Pairing`, `Connecting`, `Error` per `contracts/connected-peers.md`
- [x] T031 [US5] Drive that list from the existing `apply_peer_status` path in `crates/app/src/lib.rs` (pass status into `Ui` alongside the current label) so it updates without reload on the same `on_status` callback Milestone 2 already uses
- [x] T032 [US5] Run quickstart.md Scenario G and confirm the list never shows disconnected/historical sessions and never puts `device_label` on a pairing payload or DataChannel frame (`crates/shell/src/pairing.rs`, `peer.rs`)

**Checkpoint**: All five user stories independently functional; Milestone 3 completion checklist covered

---

## Phase 8: Polish & Cross-Cutting Concerns

**Purpose**: Boundary enforcement, test suite, quickstart walk, scope guardrails, release artifact

- [x] T033 [P] Run `cargo xtask check-boundary` and confirm `qrcode` is forbidden in `crates/core` while shell may use it
- [x] T034 [P] Run `cargo test -p core` and `cargo test -p shell` (including `convergence.rs` taxonomy case and `pairing_qr.rs`) and fix regressions
- [x] T035 Walk `specs/003-classification-easy-pairing/quickstart.md` Scenarios A–G in full and fix any gap found
- [x] T036 Confirm Milestone 3 non-goals absent by auditing `crates/core/src/command.rs`, `crates/shell/src/crdt.rs`, `pairing.rs`, and `peer.rs`: no user-facing `DeleteTopic` command (`RemoveTopic` only as rename), no years LoroMap, no `TaskStore` type, no signaling/STUN/TURN, no pairing-payload persistence in `store.rs`, no multi-peer registry, no `mint_topic_id` UUID
- [x] T037 [P] Update `README.md` title/pairing description for Release 0.3: editable topics, QR convenience when capable, copy/paste still the always-available path; keep IndexedDB recovery from 0.2
- [x] T038 Repack `master-task-list.html` via `cargo xtask pack-html` and smoke-test create-topic + copy/paste pairing against the packed single-file artifact

---

## Dependencies & Execution Order

### Phase Dependencies

- **Setup (Phase 1)** → **Foundational (Phase 2)**: blocks all user stories
- **US1 (Phase 3)**: after Foundational; no dependency on other stories — MVP
- **US2 (Phase 4)**: after US1 (needs create/rename/reclassify UI and `SetTopic` apply); native convergence test T016 can start once T006 exists, but the demo T019 needs US1 UI
- **US3 (Phase 5)**: after Setup’s `qrcode`/media features (T001); independent of US1/US2 taxonomy work — sequenced after US2 so the headline classification demo is already pairable with copy/paste
- **US4 (Phase 6)**: after US3 (proves copy/paste still works *once QR is present*)
- **US5 (Phase 7)**: after Foundational conceptually, and after US4 in this list so the pairing panel is stable; code depends only on existing `PeerStatus` + `device_label` (Milestone 2)
- **Polish (Phase 8)**: after all desired stories

### User Story Dependencies

- **US1**: Foundational only
- **US2**: US1 (shared document mutations + UI) + existing M1/M2 peer sync
- **US3**: Setup (qrcode, media features); not blocked by taxonomy
- **US4**: US3
- **US5**: Milestone 2 connection state; not blocked by taxonomy or QR

### Parallel Opportunities

- T001 // T002 in Setup (T002 is `xtask`, T001 is Cargo.toml)
- T004 // T008 in Foundational (command.rs vs shell/lib.rs doc)
- T010 can overlap T006 once T005 is in (tests vs crdt.rs)
- T022 // T023 once T020 exists (tests vs UI mount)
- T033 // T034 // T037 in Polish

US3 could be implemented in parallel with US1/US2 by a second person after Setup+Foundational, because QR does not share the `decide`/`project` files those stories edit. US5 likewise shares only `ui.rs` with US1/US3 — serialize `ui.rs` edits in practice.

---

## Parallel Example: Foundational

```bash
# After T003 (TopicName::try_new + TopicId::from_name) lands:
Task: "Add CreateTopic/RenameTopic/SetTopic/RemoveTopic in crates/core/src/command.rs"
Task: "Document no mint_topic_id in crates/shell/src/lib.rs"
```

## Parallel Example: Polish

```bash
Task: "Run cargo xtask check-boundary"
Task: "Run cargo test -p core and cargo test -p shell"
Task: "Update README.md for Release 0.3"
```

---

## Implementation Strategy

### MVP First (User Story 1 only)

1. Setup → Foundational → US1 → validate quickstart Scenario C
2. This alone proves “easier to organize”: create/rename topics, reclassify, nav/filters from current data, Done still derived

### Incremental Delivery

1. Setup + Foundational → taxonomy primitives ready, no UI yet
2. US1 → single-device living taxonomy (MVP)
3. US2 → shared taxonomy across peers (classification demonstration)
4. US3 → QR pairing on compatible devices
5. US4 → copy/paste regression lock
6. US5 → currently-connected list
7. Polish → boundary, tests, quickstart, README, pack

### Notes

- No `TaskStore` type — PRD names map to `Command` / `Op` / `shell::crdt` (research.md)
- Topic id **is** the trimmed name; UI sets `CreateTopic.id` via `TopicId::from_name`; rename retargets tasks; same-name creates collapse on merge
- QR wraps `encode_payload` / `decode_payload`; scan the offer; paste the answer if needed; copy/paste fields stay
- `iceServers = []` unchanged; no signaling, STUN, or TURN
- Connected-peers list is zero-or-one row, not a multi-peer registry
- `qrcode` stays out of `core`; camera/`BarcodeDetector` stay wasm-gated in `ui.rs`
