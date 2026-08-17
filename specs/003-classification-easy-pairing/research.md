# Research: Classification and Easy Pairing (Milestone 3)

**Feature**: `003-classification-easy-pairing`
**Date**: 2026-08-17

The Technical Definition for this milestone was specific enough to leave no open `NEEDS CLARIFICATION` markers in Technical Context. This file records the design decisions that turn that definition into an implementable, constitution-compliant approach.

## Decision: PRD `TaskStore` names map onto existing `Command` / `Op` / `shell::crdt` — no new `TaskStore` type

**Decision**: Implement `reclassify_task()`, `create_topic()`, and `rename_topic()` as `Command::Reclassify` (already exists), plus new `Command::CreateTopic` and `Command::RenameTopic`. Apply them through the existing `decide` → `Op` → `shell::crdt::apply` path. Do **not** introduce a Rust type or module named `TaskStore`.

**Rationale**: Milestone 1 already decided this (research.md §1; `contracts/crdt.md`: "PRD capability name: TaskStore (docs only; code uses `crdt`)"). Constitution III forbids a parallel interface for a use case the existing command surface already covers. Reclassify is already a lasting mutation; create/rename are the same kind of mutation against `meta.topics`.

**Alternatives considered**: A new `TaskStore` facade wrapping `CrdtDoc` — rejected, a forwarding layer with one implementation (Principle III / FA-6). A separate taxonomy crate — rejected, the taxonomy is a handful of ops on the document that already exists.

## Decision: Editable taxonomy is the existing `meta.topics` LoroMap; buckets stay a closed enum; years stay task fields

**Decision**: Keep this document shape, already used in Milestone 1:

```text
LoroDoc
├── meta: LoroMap
│     schema_version
│     topics: LoroMap   # TopicId → TopicName  (now writable)
└── tasks: LoroMovableList
```

- **Buckets**: still `core::model::Bucket` (five variants). Not stored as an editable catalog. Not created, renamed, or deleted.
- **Years**: still `Option<Year>` on each task. Not a Loro map. Filter values are the distinct years present on tasks. Users may type a year that is not yet in that set; once assigned, it appears in filters.
- **Topics**: `TaskState.topics: BTreeMap<TopicId, TopicName>` already round-trips through `shell::crdt::read_state`. Milestone 3 adds `Op::SetTopic` / `Op::RemoveTopic` so `apply` writes that map, keyed by trimmed name.

**Rationale**: The Technical Definition says keep the data model `buckets / years / topics` and "Do not build an ontology or generic tag framework." The map is already in the document; M1 treated it as read-only seed metadata. Making it writable is the smallest change that satisfies "Move editable taxonomy into Loro." A years catalog would invent empty-year destinations the spec explicitly does not require.

**Alternatives considered**: A generic tag graph or ontology store — rejected by the Technical Definition. A `meta.years` map mirroring topics — rejected, spec Assumptions: years are values on tasks, not a created catalog. Stable UUID `TopicId` with rename-only-the-value — rejected after analyze (F1: B); concurrent same-name creates would violate FR-006 uniqueness after merge.

## Decision: Topic identity is the trimmed name (LoroMap key); rename retargets tasks

**Decision** (analyze F1: B):

- `TopicId` **is** the trimmed display name. Seed topics already use name strings as ids (e.g. `"Taxes"`). New topics use the same rule: `TopicId` equals `TopicName` after `try_new`.
- The UI constructs `CreateTopic { id, name }` with `id` taken from that name (no UUID). `decide` requires `id` to match the trimmed name (`Rejected` if not).
- `meta.topics` is keyed by that id. Concurrent `CreateTopic` of `"Taxes"` writes the same LoroMap key and **collapses to one topic** after merge (FR-006 document invariant).
- `Command::RenameTopic { id, name }` emits: `SetTopic` for the **new** key, `RemoveTopic` for the **old** key, and `SetField { Topic }` on every task that stored the old id. Tasks follow the rename (FR-005). There is no user-facing delete-topic command; `RemoveTopic` exists only as a rename step.
- `TopicName::try_new` trims and rejects empty/whitespace-only names (same shape as `TaskText`).
- `decide` still rejects a local create or rename whose trimmed name matches another topic (case-sensitive). That is the fail-closed local check; the map key is what makes uniqueness survive merge.

**Rationale**: FR-006 requires uniqueness in the document, including after peers merge. Name-as-key is the smallest CRDT shape that gives that for free on create (Constitution III). The extra rename ops (new key + remove old + retarget tasks) are required by FR-005 ("every task that uses that topic MUST show the new name") once identity *is* the name. Concurrent *renames* of one topic to two different names can yield two topics, with each task's topic field last-write-wins — recorded, not a second merge engine.

**Alternatives considered**: Stable UUID ids with uniqueness only in `decide` — rejected (analyze F1: A); two `"Taxes"` topics after concurrent create. Post-import fold of duplicate names — rejected, a second merge pass when the map key already solves create. Case-insensitive uniqueness — rejected, the spec only ignores surrounding whitespace.

## Decision: Navigation and filter values come from `project()`, including empty topics

**Decision**: Extend `View` with:

- `available_topics: Vec<(TopicId, String)>` — every entry in `TaskState.topics`, including topics with zero tasks
- `available_years: Vec<String>` — distinct years present on tasks, sorted

`shell::ui` uses these instead of the parallel `topics`/`years` arguments `app` currently computes. Category nav still groups occupied topics under buckets (current behavior). In addition, nav lists **all** taxonomy topics (empty included) so a newly created topic is a visible destination before any task uses it. Filter controls (bucket, year, and topic destination lists on add/reclassify) rebuild from those `View` fields on every render.

Add `ViewParams.selected_topic: Option<TopicId>` so topic is a first-class filter value derived from the taxonomy (FR-008). Preserve `ViewParams` across remote import, including this field (Milestone 1 remote-update rule). Because topic id **is** the name, a rename changes the id: if `selected_topic` is missing from `state.topics` after a remote rename, `project` treats it as unset (preserve search/bucket/year). Local rename SHOULD remap `selected_topic` old→new in the app so the user's place stays coherent.

Year reclassify/add: keep the existing `<select>` of known years and add a way to type a year that is not yet present (a `<datalist>`-backed input, or an adjacent text field). Once assigned, `available_years` includes it. No empty-year catalog.

**Rationale**: Spec FR-004/FR-007 require a created topic to appear in navigation and as a destination even with no tasks. Today's `project()` drops empty topics ("cleaner DOM"); that drop is wrong for an editable taxonomy. Putting derivation in `project()` keeps it pure and natively testable (VIII / FA-2), and removes duplicated year/topic collection in `app`.

**Alternatives considered**: Leave empty topics only in the add/reclass dropdowns, not in nav — rejected, FR-004 says navigation. Invent a bucket for unassigned empty topics — rejected, topics are not buckets. Keep deriving years/topics in `app` — rejected, that is view derivation living in the shell.

## Decision: QR encodes the existing pairing-payload string; scan is a browser-capability convenience

**Decision**:

1. **Encode (pure, in `shell::pairing`)**: `qr_svg(payload: &str) -> Result<String, QrError>` runs `qrcode::QrCode::new(payload.as_bytes())` and renders SVG. Dependency: `qrcode` with `default-features = false, features = ["std", "svg"]` — **no `image` crate**. Native-testable. Called with the exact string `encode_payload()` already produces. Copy/paste keeps using that string unchanged.
2. **Capacity**: one QR, error correction `L` (crate default unless a smaller code fits). Version 40-L holds 2953 bytes of binary data. LAN-only SDP (`iceServers = []`) plus the existing JSON wrapper is expected to fit. If `QrCode::new` fails because the payload is too long, surface a visible error and leave copy/paste available. Do **not** add compression or multi-QR in this milestone unless a measured payload actually exceeds capacity (Constitution IV).
3. **Decode (shell UI, wasm-gated)**: feature-detect `BarcodeDetector` (`"BarcodeDetector" in globalThis`, formats `["qr_code"]`). Camera via `navigator.mediaDevices.getUserMedia({ video: { facingMode: "environment" } })`, falling back to any camera if `environment` is unavailable. `detect()` on the live `<video>` (MDN: `HTMLVideoElement` is a valid `ImageBitmapSource`). On `rawValue`, pass it through existing `decode_payload`.
4. **Capability split** (analyze F2: B): showing a QR requires only the encoder (always). Scanning requires `BarcodeDetector` **and** a camera permission. Completion demonstration: scan the **offer** (one camera is enough). The **answer** may be scanned if the remaining device has a camera, otherwise pasted. If scan is missing, denied, or fails mid-flow, copy/paste remains usable for that step (spec US3.3, FR-013). Scan-only both ways is not required to ship.
5. **No new connection model**: `shell::peer` still uses the same `RTCPeerConnection({ iceServers: [] })`, one DataChannel, full snapshot on open, incremental local updates after. No signaling service, STUN, or TURN.
6. **BarcodeDetector lives in `shell::ui`** (wasm-gated), not in natively tested `pairing.rs`. `qr_svg` stays pure in `pairing.rs`.

**Rationale**: Technical Definition: "Add QR encoding around the same existing pairing payload. Use browser camera/QR decoding only as a convenience layer. Do not change the WebRTC or Loro synchronization model." Encoding QR is not a function this project should hand-roll; `qrcode` 0.14.1 is a focused encoder that can skip the heavy `image` crate via feature flags and is suitable for WASM (`std` + `svg`). Decoding is a browser API when present — adding `jsQR` or a Rust decoder (`rqrr`) would be a second dependency for a path the spec already says is optional. Copy/paste is the contract that always works.

**Alternatives considered**: `jsQR` (or similar) bundled in the HTML file — rejected, extra JS payload and a dependency when `BarcodeDetector` covers Chrome/Android (the demonstration devices) and copy/paste covers the rest. A Rust QR decoder + canvas `ImageData` — rejected, more crate weight for a convenience path. Compress-then-QR always — rejected until a real oversized payload is measured. A signaling or STUN fallback when QR/LAN fails — rejected by the Technical Definition.

## Decision: "Short list of currently connected peers" is a view of the existing single session

**Decision**: Do not add a multi-peer registry. `shell::peer` still holds one active session (Milestone 1/2 contract). The connected-peers list is a short UI list that contains:

- **one row** when `PeerStatus` is `Connected`, `Syncing`, or `Synced`, labeled with the local `device_label`
- **zero rows** when `Disconnected`, `Pairing`, `Connecting`, or `Error`

It updates without reload from the existing `on_status` callback. Historical/disconnected sessions never appear.

**Rationale**: Spec FR-014 asks for currently connected peers identified by the human-readable local names Milestone 2 already stores. Milestone 5, not this one, hardens many simultaneous peers. A contacts map would be speculative generality (III / FA-9). One live session is enough for the laptop↔Android demonstration.

**Alternatives considered**: Persist a list of every device ever paired — rejected, FR-014 says currently connected, not history. Exchange names over the DataChannel — rejected in Milestone 2 (`device_label` stays local) and unchanged here.

## Decision: Taxonomy ops are `SetTopic` / `RemoveTopic` plus existing `SetField`; sync path unchanged

**Decision**: `apply` writes `meta.topics` (insert and delete-key), applies task `SetField`s for rename retargeting, `commit`s, and the existing local-update subscription sends binary bytes — the same path as other mutations. Remote import already re-reads full `TaskState` (including `topics`) and re-projects. Full snapshot on connect already includes `meta.topics`. No change to `contracts/peer-sync.md` beyond "taxonomy ops are lasting mutations."

**Rationale**: Technical Definition: "Do not change the WebRTC or Loro synchronization model." Classification changes "synchronize like any other task mutation" by *being* any other task mutation. `RemoveTopic` is not a user delete command; it is the second half of rename so the old name-key does not linger.

**Alternatives considered**: A side channel for taxonomy — rejected. Re-exchanging full snapshots on every topic create — rejected, incremental updates already cover LoroMap writes. A single `Op::RenameTopic` blob that hides the retarget list — rejected, `decide` already returns `Vec<Op>`; explicit `SetField`s stay inspectable and testable.
