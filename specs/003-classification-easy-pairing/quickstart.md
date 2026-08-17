# Quickstart: Milestone 3 / Release 0.3 Validation

Proves [spec.md](./spec.md) with the design in [plan.md](./plan.md). Builds on Milestone 2 durability and connection state (`specs/002-durable-local-peers/quickstart.md`). Copy/paste pairing, live convergence of ordinary task edits, and close/reopen recovery are assumed working and are not the focus except where this release must not regress them.

## Prerequisites

- Rust stable + `wasm32-unknown-unknown`
- Two browsers on the same LAN (one desktop, one Android)
- Built `master-task-list.html`
- For Scenario E: a camera on at least one device and a browser that implements `BarcodeDetector` (Chrome/Chromium on Android is the intended scan side)

## Scenario A — Pure taxonomy logic (native)

```bash
cargo test -p core
```

**Expect**: `CreateTopic` / `RenameTopic` succeed; empty names, duplicate names, and `id` ≠ name are rejected with the taxonomy unchanged; rename retargets every task that used the old name and removes the old destination; `Reclassify` onto a newly created topic succeeds; `Reclassify` onto an unknown topic still fails; `project()` includes empty topics in `available_topics` and newly assigned years in `available_years`. See [contracts/taxonomy.md](./contracts/taxonomy.md), [data-model.md](./data-model.md).

## Scenario B — Taxonomy converges across two documents (native)

```bash
cargo test -p shell
```

**Expect**: Two `LoroDoc`s: create a topic on A, import updates on B, reclassify a task onto that topic on B, import on A; both `read_state().topics` and the task's topic id match. Rename on one side retargets tasks on the other after import. Two docs that create the **same trimmed name** and exchange updates have **one** topic, not two. `qr_svg` encodes a fixture pairing JSON to SVG and returns an error for an oversized payload. See [contracts/qr-pairing.md](./contracts/qr-pairing.md).

## Scenario C — Single device organize (spec US1 / SC-002, SC-003, SC-007)

1. Open `master-task-list.html` on one device (no peer).
2. Create a topic. Confirm it appears in navigation and in add/reclassify destination lists while still unused.
3. Rename a topic. Confirm the new name in nav, filters, and on every task that used it; the old name is gone as a destination.
4. Change one task's bucket, year (including a year not previously listed), and topic (including the new topic). Confirm grouping, filters, and nav update without reload.
5. Complete that task. Confirm it appears in Done and still shows the same bucket/year/topic.

**Expect**: Steps 2–4 completable within 2 minutes of deciding to reorganize (SC-002). Done count still matches a manual count of completed tasks (SC-007).

## Scenario D — Shared taxonomy across peers (spec US2 / SC-001)

1. Open the release on laptop and Android; pair (copy/paste is fine for this scenario).
2. Peer A creates a topic. Confirm Peer B shows it in navigation and as a destination without reload.
3. Peer B moves one or more tasks into that topic. Confirm Peer A shows those tasks under that topic without reload.
4. Confirm navigation and filter values on both include the new topic and the moved tasks' years/buckets.
5. Optional: disconnect, create/rename/reclassify independently, reconnect; confirm convergence.

**Expect**: Steps 2–4 match the Milestone 3 classification demonstration.

## Scenario E — QR pairing with one camera (spec US3 / SC-004)

1. Open the release on two devices; at least one can scan (`BarcodeDetector` + camera). Typical: laptop displays, Android scans.
2. Create an offer on the laptop; confirm a QR appears next to the offer-out field (and the copy/paste text is still there).
3. Scan that QR on Android (**do not paste the offer**). Confirm Android accepts the offer and shows an answer QR.
4. If the laptop can scan, scan the answer QR; **otherwise paste the answer**. Confirm a direct peer link (`Connected` → `Syncing` → `Synced`).
5. Edit a task on one device; confirm it appears on the other without reload.

**Expect**: Offer was scanned. Answer was scanned or pasted as the cameras allow (SC-004). Sync behavior identical to copy/paste pairing.

## Scenario F — Copy/paste pairing still works (spec US4 / SC-005)

1. On the same build that offers QR, complete offer → paste → answer → paste using only the text fields.
2. Confirm a direct link and a live edit.

**Expect**: Copy/paste is not blocked by the presence of QR. A device without camera/BarcodeDetector can still pair this way.

## Scenario G — Currently connected list (spec US5 / SC-006)

1. While linked (Scenario D or E), confirm the connected-peers list shows one row labeled with the local device nickname, not a raw session id.
2. Disconnect. Confirm the list is empty (or clearly "nobody connected") without a reload. Pairing/Connecting states must not look like a live connection.

See [contracts/connected-peers.md](./contracts/connected-peers.md).

## Out of scope (must NOT appear in Milestone 3)

- Topic delete, topic merge, bucket create/rename, a generic tag/ontology store
- A `years` catalog in Loro (years remain task fields)
- A `TaskStore` type or module
- Signaling, STUN, TURN, or a changed WebRTC/Loro sync model
- Multi-peer session registry
- Persisting pairing payloads (text or QR) in IndexedDB
- Import/export UI, undo/history UI (later milestones)

## Next

`$speckit-tasks` to generate the dependency-ordered implementation task list from this plan.
