# Contract: Lossless Snapshot Export / Restore / Backup

**Owner**: `shell::crdt::CrdtDoc` (existing, unchanged API) + `app` orchestration + `shell::ui` file transport. The `.loro` snapshot is the **canonical, lossless** format; JSON is the readable projection.

## Export snapshot — `export_loro_snapshot`

- Implementation: existing `CrdtDoc::export_snapshot() -> Vec<u8>` (= `LoroDoc::export(ExportMode::snapshot())`), downloaded as a binary file (suggested name `snapshot.loro`).
- Read-only: does not mutate or re-save the document (FR-004).
- Lossless by construction: captures the exact document (identity, order, classification, completion, topics, and CRDT history sufficient for peer convergence).

## Backup — a snapshot with intent

- **Backup is not a new format or store.** It is `export_loro_snapshot` performed before a risky change (FR-010).
- The Replace and Restore confirmation dialogs offer/encourage "Back up first" (a one-click `export_loro_snapshot`) so the user holds a restorable pre-change file.
- The backup file lives outside the app, under the user's control (off-device/cloud storage is out of scope).

## Restore snapshot — `replace_from_loro_snapshot(bytes)`

- Implementation: `candidate = CrdtDoc::from_snapshot(&bytes)?`; on `Ok`, require confirmation (discards current document, FR-016); on confirm, swap `AppState.crdt = candidate`; then `write_through_persist`; `rerender`.
- Validate-before-mutate: a truncated/corrupt snapshot returns `shell::crdt::ImportError` at construction, **before** the live doc is touched (FR-011); the user sees "could not be read; nothing changed"; the current document remains fully usable.
- Exact reproduction: restoring a snapshot into a clean replica reproduces the exact document and still converges with a peer holding the original — **zero** round-trip divergence (FR-008/-009, SC-003).

## Backup → restore round-trip (SC-007)

```text
Back up (export_loro_snapshot)  ->  user does a Replace/restore that goes wrong
                                ->  Restore the backup (replace_from_loro_snapshot)
                                ->  document == pre-change state
```

## Peer sync note (plan R4)

Restore/Replace swaps in a fresh Loro document; while connected to a live peer, convergence follows existing snapshot-on-connect rules — hence the backup prompt and the recommendation to restore/replace while disconnected. Merge (see `import-operations.md`) is the path that syncs incrementally in real time.

## Acceptance (native + manual)

- Native (`tests/convergence.rs` extension): `from_snapshot(export_snapshot())` reproduces an equal `read_state()`; a doc restored from A's snapshot converges with A under further updates (no divergence).
- Native: a truncated snapshot yields `ImportError`; a separately constructed `CrdtDoc` used as "current" is unchanged and still usable afterward.
- Manual (quickstart): export a snapshot; restore it in a fresh instance → identical list; back up, do a Replace, restore backup → original list returns.
