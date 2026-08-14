# Contract: LocalStore / IndexedDB (Milestone 2)

**Module**: `shell::store`
**Technical Definition names**: LocalStore / IndexedDB (docs and code use the same names — no capability/type-name mismatch)

## Schema

One IndexedDB database, one object store, one record at a fixed key:

```text
Database:    "master-task-list"
Object store: "local_store"
Record key:  fixed (single-record store; no multi-peer registry this milestone)

Record:
  schema_version:     u32
  current_snapshot:   bytes            # full Loro snapshot (CrdtDoc::export_snapshot)
  previous_snapshot:  bytes | absent   # absent only before the first rotation
  device_label:       string           # local nickname for the paired device
```

## Operations

### `open() -> Result<LocalStore, StoreError>`

Opens (creating on first run) the database and object store. Effectful; wasm32-gated.

### `load() -> Result<Option<LocalStoreRecord>, StoreError>`

Reads the record. Returns `Ok(None)` on first run (no record ever written) — this is not an error and MUST NOT be conflated with a corrupt/unreadable record (see data-model.md `RecoveryOutcome::NoLocalState` vs `Unrecoverable`).

### `save_snapshot(bytes: &[u8], schema_version: u32) -> Result<(), StoreError>`

One atomic `readwrite` transaction:

1. Read the existing record (if any).
2. Write its `current_snapshot` (if present) into `previous_snapshot`.
3. Write `bytes` into `current_snapshot`.
4. Write `schema_version`.

Steps 2–4 commit together or not at all (research.md: "One atomic transaction satisfies 'write previous before current'"). Callers debounce calls to this operation (contracts unaffected by the debounce policy itself, which lives in `app`/`shell::store`'s scheduling wrapper, not in this transaction contract).

### `save_device_label(label: &str) -> Result<(), StoreError>`

Writes `device_label` only, independent of snapshot rotation. Not debounced (small, rare write).

## Pure decision function

### `select_recovery(current: Option<&[u8]>, previous: Option<&[u8]>) -> RecoveryOutcome`

No I/O. Tries `CrdtDoc` import of `current` first, then `previous`. See data-model.md for the four `RecoveryOutcome` variants. This function is the unit under test in `crates/shell/tests/recovery.rs` (native, no wasm/browser required).

## Boot contract (extends `contracts/peer-sync.md`'s M1 boot, does not replace it)

```text
LocalStore.open() → LocalStore.load() → select_recovery(current, previous)
  NoLocalState          → CrdtDoc::from_embedded_snapshot(SEED)         → no notice
  Loaded                → CrdtDoc::from_embedded_snapshot-shaped(current)  → no notice
  RecoveredFromPrevious → CrdtDoc::from_embedded_snapshot-shaped(previous) → recovery notice (FR-011)
  Unrecoverable         → CrdtDoc::from_embedded_snapshot(SEED)         → recovery notice (FR-012)
```

"Load IndexedDB before rendering the canonical seed" (Technical Definition): the embedded seed is only ever rendered after this sequence has run and produced its outcome — never rendered first and then replaced.

## Invariants

- No incremental update/operation log is ever written to `LocalStore` — only whole snapshots (Technical Definition: "Do not add incremental persistence logs").
- `device_label` is never read from, or written to, a pairing payload or DataChannel message. It crosses the `shell::store` ⇄ `shell::ui` boundary only.
- Loading a snapshot from `LocalStore` never calls `LoroDoc::set_peer_id`; it always constructs a fresh `LoroDoc` and imports (research.md).

## Failure

| Case | Behavior |
|------|----------|
| IndexedDB unavailable/blocked (e.g. private browsing restrictions) | `open()` returns `Err`; boot proceeds as `NoLocalState` (embedded seed), matching M1's no-durability behavior rather than failing to load the app |
| `current_snapshot` bytes fail `CrdtDoc` import | `select_recovery` tries `previous_snapshot` next |
| Both generations fail or are absent after a record existed | `Unrecoverable`; embedded seed used; distinct notice shown (FR-012) — never silently presented as real recovered data |
