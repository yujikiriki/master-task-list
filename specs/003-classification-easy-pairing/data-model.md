# Data Model: Classification and Easy Pairing (Milestone 3)

**Feature**: `003-classification-easy-pairing`
**Date**: 2026-08-17

Builds on `specs/001-replicated-task-list/data-model.md` (task document) and `specs/002-durable-local-peers/data-model.md` (LocalStore, PeerStatus). This milestone makes the topic taxonomy editable and synced; it does not add a new persistence record or a new peer-session type.

## Entities

### Topic (`TaskState.topics`)

A named classification destination that exists independently of whether any task currently uses it.

| Field | Type | Notes |
|-------|------|-------|
| id | `TopicId` | The trimmed name. Seed topics already use name strings (e.g. `"Taxes"`). New topics: same string as `TopicName` after `try_new`. Not a UUID. |
| name | `TopicName` | Display string. Smart constructor `try_new`: trim; reject empty. Equals `id` after construction. |

**Invariants**:

- `TaskState.topics` is the source of truth for destinations. Navigation and topic filter/add/reclass lists are derived from it, including empty topics.
- Uniqueness is a **document** invariant: the LoroMap key is the trimmed name, so concurrent creates of the same name collapse to one topic. `decide` also rejects a local create/rename whose trimmed name is already present.
- Rename inserts the new key, removes the old key, and retargets every task that stored the old id (`SetField` Topic). The old name MUST NOT remain as a destination.
- No user-facing delete-topic command. `RemoveTopic` is only emitted as part of rename.

### Commitment bucket

Unchanged closed set of five (`Bucket::ALL`). Done is not a bucket. Users cannot create, rename, or delete buckets.

### Year

Unchanged `Option<Year>` on `Task`. `Year::try_new` still rejects empty and the label `"done"`. Years are **not** a Loro catalog. `View.available_years` is the sorted distinct set of years present on tasks. Assigning a previously unseen year is allowed and makes it appear in that set.

### Task

Unchanged fields. `Reclassify` may set `bucket`, `year`, and `topic` together. `topic: Some(id)` still requires `id` in `state.topics` (`Rejected::UnknownTopic`). Completing/restoring MUST NOT clear classification.

### TaskState

Unchanged shape. `topics` is no longer read-only: `SetTopic` / `RemoveTopic` mutate it. `schema_version` unchanged (no encoding break — `meta.topics` already exists in the snapshot; seed keys are already name strings).

### View / ViewParams (local-only)

| Addition | Synced? | Notes |
|----------|---------|-------|
| `View.available_topics` | n/a (derived) | All `(TopicId, name)` from `TaskState.topics` |
| `View.available_years` | n/a (derived) | Distinct years on tasks |
| `ViewParams.selected_topic` | No | Optional topic filter; preserved across remote import |

Search, selected bucket, and selected year remain local. Hash-anchor navigation (`#bucket-…`, `#topic-…`) remains in-page.

### Pairing payload

Unchanged JSON `{ role, sdp, ice_candidates }` from `shell::pairing`. QR is that JSON string encoded as an SVG QR. It is not a new entity and is not persisted in LocalStore.

### Currently connected peer (UI value, not a new domain type)

A row shown when the single `PeerSession`'s `PeerStatus` is `Connected`, `Syncing`, or `Synced`, labeled with local `device_label`. Absent otherwise.

## CRDT encoding

```text
LoroDoc
├── meta: LoroMap
│     schema_version: i64
│     topics: LoroMap          # key = TopicId, value = TopicName string (LWW per key)
└── tasks: LoroMovableList
      └── [i]: LoroMap         # unchanged task fields; topic field stores TopicId
```

`Op::SetTopic` → `meta.topics.insert(id, name)`. `Op::RemoveTopic` → delete that key. Rename also emits `SetField` Topic on affected tasks. Peer sync unchanged: full snapshot on connect already includes `meta`; incremental local updates already include LoroMap writes.

## Commands (M3 additions)

| Command | Fields | Resulting ops |
|---------|--------|----------------|
| `Reclassify` | `id`, `bucket`, `year`, `topic` | Existing `SetField`s (M1) |
| `CreateTopic` | `id`, `name` | `SetTopic { id, name }`. UI sets `id` from the trimmed name (analyze F3: B). `decide` requires `id` == that name. |
| `RenameTopic` | `id` (old), `name` (new) | `SetTopic` for the new key, `RemoveTopic` for the old key, `SetField` Topic on every task that had the old id |

**Out of scope**: user-facing DeleteTopic, merge-topics UI, create/rename buckets, create empty years as catalog entries, generic tags.

## State transitions

```text
topics[id] absent --CreateTopic--> topics[id] = name   (id == trimmed name)
topics[old] present --RenameTopic--> topics[new] = new name; topics[old] gone; tasks with old id now store new
task --Reclassify--> same task id, new bucket/year/topic (topic must exist)
task --SetCompleted--> completed flag only; classification unchanged
```

Topic names that fail `try_new` never reach `decide`. Duplicate names and unknown topic ids fail in `decide` (`Rejected`), taxonomy unchanged.

## Sync / session lifecycle (M3 additions)

```text
CreateTopic / RenameTopic / Reclassify
  → decide → apply (SetTopic, RemoveTopic, and/or SetField)
  → existing local-update subscription → peer.send (if can_send_update)
  → debounce LocalStore snapshot save (M2, unchanged)
remote import → read_state (topics included) → project → render
               ViewParams including selected_topic preserved
pairing QR    → encode_payload string → qr_svg → show SVG
scan QR       → BarcodeDetector.rawValue → decode_payload → existing accept-offer / accept-answer
```

## Validation summary

| Rule | Where |
|------|-------|
| Non-empty topic name | `TopicName::try_new` |
| Duplicate topic name (local) | `decide` → `Rejected::DuplicateTopicName` |
| CreateTopic id ≠ trimmed name | `decide` → `Rejected` (id must equal name) |
| Concurrent same-name create (two devices) | Same LoroMap key → one topic after merge |
| Rename unknown id | `decide` → `Rejected::UnknownTopic` |
| Reclassify / AddTask to unknown topic | `decide` → `Rejected::UnknownTopic` (existing) |
| Done is not a bucket | `Bucket` type; UI never offers Done as a reclass destination |
| QR payload too large | `qr_svg` → error; copy/paste still works |
| Bad scanned/pasted payload | existing `PairingError`; local list remains |
| `device_label` not on the wire | unchanged from M2 |
