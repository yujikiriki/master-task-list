# Quickstart: Validate Import, Export, and Backup

A run/validation guide proving Release 0.4 end-to-end. Implementation detail lives in `data-model.md` and `contracts/`; this file is how you exercise it. Contracts referenced: [json-interchange-v1](./contracts/json-interchange-v1.md), [import-operations](./contracts/import-operations.md), [snapshot-backup](./contracts/snapshot-backup.md).

## Prerequisites

- Rust stable with `wasm32-unknown-unknown`, `wasm-pack`, Python 3 (per ONBOARDING "Build and verification").
- For the peer-sync check: two browser origins (E2E uses `8801` / `8802`) or two devices on a LAN.

## Fast native checks (run first)

```bash
cargo fmt --check
cargo test -p core          # interchange: export/validate round-trip, rejects, merge_ops
cargo test -p shell         # convergence: snapshot export→from_snapshot reproduces & converges
cargo xtask check-boundary  # core still free of loro/web-sys/…; serde_json is allowed
```

Expected: interchange round-trip property passes; every invalid-input case returns its specific `ImportError` with no partial value; snapshot round-trip reproduces an equal `read_state()` and converges with a peer; boundary check passes (`serde_json` in `core` is not a violation).

## Build the app for browser validation

```bash
cargo xtask build-seed
wasm-pack build crates/app --target web --out-dir ../../pkg
python3 -m http.server 8080
# open http://localhost:8080/web/
```

(For the packed single-file artifact and two-origin sync, use `cargo xtask pack-html` and `bash e2e/serve.sh start` as in ONBOARDING.)

## Scenario 1 — JSON export reproduces visible state (SC-001, FR-001/-003/-004)

1. Open the app with the seed portfolio.
2. Click **Export JSON**; save the file.
3. Open the file in a text editor. Confirm `"schema": "master-task-list/v1"`, that every visible task appears with its `text`, `completed`, `bucket`, `year`, `topic`, in the on-screen order, and that `topics` lists the taxonomy.
4. Return to the app: the list is unchanged (export is read-only).

## Scenario 2 — JSON import reconstructs a portfolio in a clean replica (SC-002, FR-005)

1. Open a **fresh** origin/profile (empty list) — e.g. `http://localhost:8802/web/`.
2. Click **Import** → choose the file from Scenario 1 → choose **Replace** → confirm.
3. Confirm the full portfolio is reconstructed: all tasks, classifications, topics, and order match the source.

## Scenario 3 — Loro snapshot export/import reproduces the exact document (SC-003, FR-008/-009)

1. In a populated instance, click **Export Snapshot** (`.loro`); save it.
2. In a fresh instance, **Restore** that snapshot → confirm.
3. Confirm the restored list is identical. Then pair this instance with the original and make an edit on one side: it converges normally (no divergence introduced by the round-trip).

## Scenario 4 — Invalid imports leave the active document unchanged (SC-004, FR-011/-012/-013)

With a populated instance, attempt each and confirm a clear "did not apply" message **and** the list/topics/order/active filter are unchanged after each:

- an empty file / non-JSON text → `NotJson`;
- valid JSON missing `schema` or with a different `schema` → `UnsupportedSchema`;
- valid JSON of the wrong shape (missing `tasks`, wrong types, unknown key) → `Malformed`;
- a hand-edited export with a forbidden value (empty `text`, unknown `bucket`, duplicate topic, `topic` not in `topics`) → `InvalidField`;
- a truncated `.loro` snapshot on **Restore** → "could not be read; nothing changed".

No peer receives anything for a rejected import.

## Scenario 5 — Merge and Replace differ predictably (SC-005, FR-006/-007)

1. Start from a non-empty list. Note its task count `C`.
2. **Import → Merge** the Scenario 1 file: existing `C` tasks remain **plus** the imported ones; an overlapping topic name shows as one topic, not two.
3. Reload / reset to the same starting list. **Import → Replace** the same file → confirm: only the imported tasks remain.
4. Repeat Replace but **cancel** the confirmation: nothing changes.

## Scenario 6 — Imported state synchronizes to a connected peer (SC-006, FR-015)

1. Pair two instances (copy/paste or QR, per Milestone 3).
2. On Peer A, **Import → Merge** a JSON file.
3. On Peer B, the imported tasks appear without a page reload, consistent with normal task sync.

## Scenario 7 — Backup before a risky change, then restore (SC-007, FR-010)

1. In a populated instance, click **Export Snapshot** and keep it as a backup.
2. Perform a **Replace** with a different file (confirm).
3. Unhappy with the result, **Restore** the backup → the document returns to exactly the pre-change state.

## Traceability

| Scenario | Success Criteria | Key FRs |
|----------|------------------|---------|
| 1 | SC-001 | FR-001, FR-003, FR-004 |
| 2 | SC-002 | FR-005 |
| 3 | SC-003 | FR-008, FR-009 |
| 4 | SC-004 | FR-011, FR-012, FR-013 |
| 5 | SC-005 | FR-006, FR-007 |
| 6 | SC-006 | FR-014-adjacent, FR-015 |
| 7 | SC-007 | FR-010, FR-016 |
