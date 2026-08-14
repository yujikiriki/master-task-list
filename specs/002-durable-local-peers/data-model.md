# Data Model: Durable Local-First Peers (Milestone 2)

**Feature**: `002-durable-local-peers`
**Date**: 2026-08-14

This milestone does not change `core::model` or `TaskState` (see `specs/001-replicated-task-list/data-model.md` for those, unchanged). It adds one new shell-owned persistence record and extends one existing shell-owned enum. Both live in `shell`, not `core` — neither is domain task state; both are local-device/session concerns, matching how `ViewParams`/`PeerStatus` were already split in Milestone 1.

## New entities

### LocalStoreRecord (`shell::store`)

The single record IndexedDB holds for this device.

| Field | Type | Notes |
|-------|------|-------|
| `schema_version` | `u32` | Mirrors `TaskState.schema_version` at the time `current_snapshot` was written; checked before/alongside import so a future incompatible format is distinguishable from byte-level corruption without decoding Loro bytes first |
| `current_snapshot` | `Vec<u8>` | Full Loro snapshot (`CrdtDoc::export_snapshot`) of the most recently saved task state |
| `previous_snapshot` | `Option<Vec<u8>>` | The prior generation's `current_snapshot`, kept as a fallback; absent only before the first rotation has ever happened |
| `device_label` | `String` | Local nickname for the paired device; defaults to a placeholder until the user sets it; never transmitted over any peer channel (research.md) |

**Invariants**:
- Exactly one record exists per device (fixed key) — this milestone does not need a multi-record registry (research.md).
- A save operation always rotates `previous_snapshot ← current_snapshot` (old value) before installing the new `current_snapshot`, inside one atomic IndexedDB transaction (research.md).
- No incremental update/operation log is ever stored — only whole snapshots.

### RecoveryOutcome (`shell::store`, pure value)

The result of `select_recovery(current: Option<&[u8]>, previous: Option<&[u8]>) -> RecoveryOutcome`.

| Variant | Meaning | UI consequence |
|---------|---------|-----------------|
| `NoLocalState` | Neither snapshot exists (first run, or storage never populated) | Silent fallback to the embedded seed, exactly like Milestone 1 — no notice |
| `Loaded` | `current_snapshot` imported successfully | Use it; no notice |
| `RecoveredFromPrevious` | `current_snapshot` failed to import but `previous_snapshot` succeeded | Use `previous_snapshot`; show the recovery notice (FR-011) |
| `Unrecoverable` | A `current_snapshot` and/or `previous_snapshot` existed but neither imported | Fall back to the embedded seed; show the distinct "no local state could be recovered" notice (FR-012) — never conflated with `NoLocalState` |

This is a plain enum value returned by a pure function (FA-11: the outcome that matters for correctness — which generation to use, and whether to warn the user — is unrepresentable as anything other than one of these four cases; there is no boolean-flag combination that could produce, say, "recovered from previous" while also silently claiming "no local state").

### PeerStatus (`shell::peer`, extended)

Replaces Milestone 1's five-state enum (`Idle | Connecting | Connected | Disconnected | Failed`) with the seven states named in the Technical Definition:

| Variant | Entered when |
|---------|--------------|
| `Disconnected` | No session, or a prior session ended (initial state; replaces M1's `Idle`) |
| `Pairing` | An offer/answer pairing payload is being created or is waiting to be pasted in |
| `Connecting` | A local/remote SDP description is set and the `RTCPeerConnection`/`RTCDataChannel` is negotiating |
| `Connected` | The `RTCDataChannel` `open` event has fired |
| `Syncing` | The initial full-snapshot exchange (contracts/peer-sync.md) is in flight |
| `Synced` | Both sides have imported each other's initial snapshot; steady state for ongoing incremental updates |
| `Error` | Any hard failure (replaces M1's `Failed`) |

See `contracts/connection-state.md` for the full transition table.

### `device_label` display (`shell::ui`)

Not a new domain type — a plain `String` read from/written to `LocalStoreRecord.device_label` through a small `shell::ui` input/display pair, shown alongside the `PeerStatus` indicator whenever a peer session exists (`Pairing` through `Synced`).

## Unchanged from Milestone 1

- `core::model::{Task, TaskId, TaskText, Bucket, Year, TopicId, TopicName, Timestamp, Metadata, TaskState}` — no fields added, no invariants changed.
- `core::project::{ViewParams, View, ...}` — unchanged; `device_label` and connection state are not part of the pure `View`, the same way M1's peer status never was (`shell::ui::set_peer_status` writes directly to the DOM, outside `project()`).
- CRDT encoding (`LoroDoc` → `meta` map + `tasks` MovableList) — unchanged. `LocalStoreRecord.current_snapshot`/`previous_snapshot` are exactly the same byte format Milestone 1 already exports via `CrdtDoc::export_snapshot`.

## Sync / session lifecycle (Milestone 2 additions)

```text
boot → LocalStore.open() → LocalStore.load()
     → select_recovery(current, previous)
         NoLocalState          → import embedded seed (M1 path, unchanged) → read → project → render
         Loaded                → CrdtDoc::from(current) → read → project → render
         RecoveredFromPrevious → CrdtDoc::from(previous) → read → project → render + recovery notice (FR-011)
         Unrecoverable         → import embedded seed → read → project → render + recovery notice (FR-012)
local mutation → crdt.apply → (existing M1 peer-update send, unchanged)
              → debounce timer (re)armed
remote import (Origin::Remote, on_peer_message success) → debounce timer (re)armed
              (armed explicitly from the import call site, NOT from crdt's local-update
               subscription — that subscription is deliberately broadcast-suppressed for
               Origin::Remote so peers aren't echoed back their own update; reusing it for
               save-scheduling would silently skip persisting remote-merged changes)
debounce fires, or visibilitychange=hidden / pagehide → export_snapshot → LocalStore.save_snapshot
                 (one transaction: previous ← old current; current ← new bytes; schema_version ← new)
channel open (M1, unchanged) → PeerStatus: Connected → Syncing → exchange full snapshots → Synced
user edits device_label → LocalStore.save_device_label (immediate, no debounce — rare, small write)
```

## Validation summary (additions)

| Rule | Where |
|------|-------|
| A snapshot that fails `CrdtDoc` import is never treated as the active document | `select_recovery` |
| `Unrecoverable` is never displayed as if it were `NoLocalState` (no silent empty-list-as-real-data) | `select_recovery` return type; `shell::ui` recovery notice |
| `previous_snapshot` is only overwritten as part of the same transaction that overwrites `current_snapshot` | `shell::store::save_snapshot` |
| `device_label` is read/written locally only; no pairing-payload or DataChannel field carries it | `shell::pairing`, `shell::peer` (no new field added to either) |
| Loro `PeerID` is never explicitly set | `shell::store` / `shell::crdt` loading path (absence of any `set_peer_id` call) |
| A debounced save is armed on both local mutation and remote-origin import, not only local mutation | `crates/app/src/lib.rs`: `apply_command` and `on_peer_message` both call the save-scheduling function |
