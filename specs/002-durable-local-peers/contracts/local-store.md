# Contract: LocalStore / durable browser storage (Milestone 2+)

**Module**: `shell::store`
**Technical Definition names**: LocalStore (docs and code use the same names — no capability/type-name mismatch)

## Backends

`LocalStore::open()` probes **IndexedDB** first with a write/read/delete cycle. If the probe fails (common under `file://` or privacy-hardened profiles), it falls back automatically to **pathname-scoped `localStorage`**:

| Backend | When selected | Write semantics |
|---------|---------------|-----------------|
| IndexedDB | Probe succeeds | Async `readwrite` transaction; writes serialized (latest snapshot wins) |
| localStorage | IndexedDB probe fails | Synchronous `setItem` of one JSON envelope (atomic from the page's perspective) |

The fallback key is `master-task-list:v1:{fnv1a_hash(pathname)}` so two copies of the HTML at different absolute paths do not share storage. Reopening the **same** path restores the same record.

Supported desktop targets for direct `file://` open: **Chromium-family** and **Firefox** normal (non-private) profiles. HTTP serving remains valid for harnesses but is not an application requirement.

## Schema

### IndexedDB (primary)

One database, one object store, one record at a fixed key:

```text
Database:     "master-task-list"
Object store: "local_store"
Record key:   "local"

Record:
  schema_version:     u32
  current_snapshot:   bytes            # full Loro snapshot (CrdtDoc::export_snapshot)
  previous_snapshot:  bytes | absent   # absent only before the first rotation
  device_label:       string           # local nickname for the paired device
```

### localStorage fallback

One JSON value at the pathname-scoped key. Snapshot fields are base64-encoded; rotation semantics match IndexedDB:

```text
{
  "schema_version": u32,
  "current_snapshot": "<base64>",
  "previous_snapshot": "<base64> | null",
  "device_label": string
}
```

Pure helpers `encode_fallback_record` / `decode_fallback_record` and `rotate_record` are native-testable (see `crates/shell/tests/recovery.rs`).

## Operations

### `open() -> Result<LocalStore, StoreError>`

Opens (creating on first run) the selected backend after probing. Effectful; wasm32-gated.

### `load() -> Result<Option<LocalStoreRecord>, StoreError>`

Reads the record. Returns `Ok(None)` on first run (no record ever written) — this is not an error and MUST NOT be conflated with a corrupt/unreadable record (see data-model.md `RecoveryOutcome::NoLocalState` vs `Unrecoverable`).

### `save_snapshot(bytes: &[u8], schema_version: u32) -> Result<(), StoreError>`

Write-through from the app layer after every lasting local mutation and remote import.

**IndexedDB**: one atomic `readwrite` transaction rotates `current_snapshot` → `previous_snapshot`, installs `bytes` as the new current, and updates `schema_version`. Concurrent calls queue; only the latest snapshot is written when a write is already in flight.

**localStorage**: load existing record (if any), rotate via `rotate_record`, encode to JSON, `setItem` — completes synchronously before the caller's event handler returns.

### `save_device_label(label: &str) -> Result<(), StoreError>`

Writes `device_label` only, independent of snapshot rotation. Not debounced.

### `persist_snapshot_sync` / `persist_device_label_sync`

localStorage-backend-only synchronous variants used by the app for immediate durability on `file://`.

## Pure decision function

### `select_recovery(current: Option<&[u8]>, previous: Option<&[u8]>) -> RecoveryOutcome`

No I/O. Tries `CrdtDoc` import of `current` first, then `previous`. See data-model.md for the four `RecoveryOutcome` variants. This function is the unit under test in `crates/shell/tests/recovery.rs` (native, no wasm/browser required).

## Boot contract (extends `contracts/peer-sync.md`'s M1 boot, does not replace it)

```text
LocalStore.open() → LocalStore.load() → select_recovery(current, previous)
  NoLocalState          → CrdtDoc::from_embedded_snapshot(SEED)         → persist seed; no notice
  Loaded                → CrdtDoc::from_embedded_snapshot-shaped(current)  → no notice
  RecoveredFromPrevious → CrdtDoc::from_embedded_snapshot-shaped(previous) → recovery notice (FR-011)
  Unrecoverable         → CrdtDoc::from_embedded_snapshot(SEED)         → persist seed; recovery notice (FR-012)
```

"Load durable storage before rendering the canonical seed": the embedded seed is only ever rendered after this sequence has run and produced its outcome — never rendered first and then replaced. On first boot the embedded seed is written immediately so the store never contains only an empty device-label row.

## Storage status (UI contract)

The shell exposes `#storageStatus` with three visible states:

| State | Meaning |
|-------|---------|
| `Saved locally` | Last write-through completed |
| `Saving…` | IndexedDB write in flight |
| `Changes are not saved — …` | Quota, probe, decode, or backend failure; edits are in-memory only |

`beforeunload` warns only while an IndexedDB write is still pending. The app does not rely on `pagehide`/`visibilitychange` to initiate the first write.

## Invariants

- No incremental update/operation log is ever written to `LocalStore` — only whole snapshots (Technical Definition: "Do not add incremental persistence logs").
- `device_label` is never read from, or written to, a pairing payload or DataChannel message. It crosses the `shell::store` ⇄ `shell::ui` boundary only.
- Loading a snapshot from `LocalStore` never calls `LoroDoc::set_peer_id`; it always constructs a fresh `LoroDoc` and imports (research.md).

## Failure

| Case | Behavior |
|------|----------|
| Both backends unavailable (probe/open failure) | Boot proceeds from embedded seed; `#storageStatus` shows changes will not survive reload; saves are no-ops |
| IndexedDB unavailable but localStorage works | Automatic fallback; synchronous durability on `file://` |
| Quota exceeded on either backend | `StoreError::QuotaExceeded`; visible unavailable status; no silent success |
| Corrupt fallback JSON | `StoreError::DecodeFailed` on load; treated as absent record unless bytes partially parse |
| `current_snapshot` bytes fail `CrdtDoc` import | `select_recovery` tries `previous_snapshot` next |
| Both generations fail or are absent after a record existed | `Unrecoverable`; embedded seed used; distinct notice shown (FR-012) — never silently presented as real recovered data |

Peer sessions still require fresh manual pairing after reload; WebRTC reconnection is out of scope for this contract.
