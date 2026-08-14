# Quickstart: Milestone 1 / Release 0.1 Validation

Proves [spec.md](./spec.md) with M1 cuts in [plan.md](./plan.md). No IndexedDB, QR, JSON I/O UI, history, or taxonomy editing.

## Prerequisites

- Rust stable + `wasm32-unknown-unknown`
- Portfolio source: `master-task-portfolio-state-2026-08-13T19-56-50-131Z.json`
- Two browsers on the same LAN
- Built `master-task-list.html`

## Scenario A — Pure core

```bash
cargo test -p core
```

**Expect**: decide/project tests; order invariants; rejects for empty text / bad moves / unknown ids. See [contracts/commands.md](./contracts/commands.md), [data-model.md](./data-model.md).

## Scenario B — Native CRDT convergence

```bash
cargo test -p shell   # dual LoroDoc apply + export/import in shell::crdt
```

**Expect**: Concurrent insert/move/edit/complete converge; remote-origin path does not mark updates local; scalar text LWW. See [contracts/crdt.md](./contracts/crdt.md).

## Scenario C — Single device (no peer)

1. `xtask build-seed` (or documented equivalent) from portfolio JSON, then serve/pack app.
2. Open with network blocked.
3. Confirm full initial portfolio from embedded snapshot.
4. Add, edit, complete, restore, reorder, reclassify among existing destinations, search, filter, navigate.
5. Confirm metrics; refresh returns to **seed** (session-local M1).

## Scenario D — Milestone 1 demonstration

1. Open `master-task-list.html` on laptop and Android (LAN).
2. Exchange **pairing payloads** (offer → answer) via copy/paste.
3. Confirm DataChannel connected; mutually edit; confirm live convergence **without reload** (prompt on LAN; no hard 2s SLA).
4. Confirm filters/search remain as set while remote updates arrive.
5. Disconnect → independent edits → reconnect → converge again.

See [contracts/peer-sync.md](./contracts/peer-sync.md), [contracts/view.md](./contracts/view.md).

## Scenario E — Release artifact

**Expect**: Exactly one `master-task-list.html` (SC-006). Visual character spot-check (SC-007).

## Out of scope (must NOT appear in M1)

- IndexedDB writes
- QR pairing UI
- JSON import/export UI
- History/undo UI
- Create/rename topic UI

## Next

`/speckit-implement` from T001.
