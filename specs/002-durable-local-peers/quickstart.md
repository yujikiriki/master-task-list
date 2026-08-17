# Quickstart: Milestone 2 / Release 0.2 Validation

Proves [spec.md](./spec.md) with the design in [plan.md](./plan.md). Builds on Milestone 1's demonstration (`specs/001-replicated-task-list/quickstart.md`) — pairing, live convergence, and disconnect/reconnect within one session are assumed working and are not re-verified here.

## Prerequisites

- Rust stable + `wasm32-unknown-unknown`
- Two browsers on the same LAN (one desktop, one Android, as in Milestone 1)
- Built `master-task-list.html`
- Browser DevTools access on at least one device (for the deliberate-corruption scenario)

## Scenario A — Pure recovery-selection logic (native)

```bash
cargo test -p shell   # includes crates/shell/tests/recovery.rs
```

**Expect**: `select_recovery` returns `Loaded` for a good `current_snapshot`, `RecoveredFromPrevious` when only `previous_snapshot` imports successfully, `Unrecoverable` when neither does, and `NoLocalState` when both are absent. See [contracts/local-store.md](./contracts/local-store.md), [data-model.md](./data-model.md).

## Scenario B — Close and reopen, no peer involved (spec US1, US2 / SC-001, SC-002)

1. Open `master-task-list.html` on one device with network blocked.
2. Add, edit, complete, restore, reorder, and reclassify a few tasks.
3. Close the browser completely (not just refresh).
4. Reopen the release.
5. Confirm every change from step 2 is present — including the last one made just before closing.
6. Repeat steps 2–5 at least twice more (three cycles total, per SC-002), still with no peer ever connected.

**Expect**: No manual recovery step; no dependency on any peer being online; task state matches step 2 exactly on every cycle.

### Direct `file://` (desktop Chromium / Firefox)

1. Open `master-task-list.html` by double-click or `file://` URL (not via a local HTTP server).
2. Add tasks and create a topic; reload immediately (do not wait).
3. Confirm tasks, topic, and `#storageStatus` show saved state.
4. Close the browser completely and reopen the same file path; repeat at least three cycles.

**Automated**: `bash e2e/scenario-g-file-durability.sh` (Playwright, Chromium + Firefox, includes fallback and pathname-isolation checks).

**Expect**: Same durability as Scenario B without requiring HTTP; separate file copies at different paths do not share storage.

## Scenario C — Full Milestone 2 demonstration (spec US3 / SC-003)

1. Open the release on laptop and Android; pair (offer → answer) as in Milestone 1.
2. Confirm the connection indicator moves `Disconnected → Pairing → Connecting → Connected → Syncing → Synced` (spec US4; [contracts/connection-state.md](./contracts/connection-state.md)).
3. Make a change on either device; confirm it appears on the other without reload.
4. Close both browsers completely.
5. Reopen both independently (no peer online for either at reopen).
6. Confirm each device shows its own last state from step 3.
7. Make different offline edits on each device.
8. Reconnect (pair again).
9. Confirm both devices converge to one identical task list: same texts, completion flags, order, and classifications.

**Expect**: Steps 1–9 match the Milestone 2 completion checklist exactly (spec: "Laptop and Android synchronize... All changes converge").

## Scenario D — Human-readable peer identification (spec US4 / SC-004, SC-005)

1. While two devices are paired (Scenario C, step 2 or later), set a local nickname for the connected peer on one device (e.g. "Android").
2. Confirm the nickname is shown next to the connection indicator on that device.
3. Confirm the *other* device is unaffected — it shows its own independently-set (or default) nickname, not the one just typed (spec FR-008).
4. Disconnect one device; confirm the indicator reflects `Disconnected` without a reload.

## Scenario E — Deliberate corruption and fallback (spec US5 / SC-006, SC-007)

1. With a device that has durable local state (Scenario B or C already run), open browser DevTools → Application/Storage → IndexedDB → `master-task-list` → `local_store`.
2. Edit the `current_snapshot` field's stored bytes so they no longer decode as a valid Loro snapshot (e.g. truncate or overwrite a few bytes), leaving `previous_snapshot` untouched.
3. Reload the release.
4. Confirm the application does not fail to load or show an empty list; confirm it shows the task state from the last valid `previous_snapshot` instead.
5. Confirm a clear notice is shown indicating recovery fell back to an earlier snapshot (FR-011).
6. Repeat steps 1–3, this time also corrupting `previous_snapshot` (or deleting the record entirely after having established it previously so `Unrecoverable` is possible — as opposed to a fresh record that was never written, which is `NoLocalState`).
7. Confirm the application falls back to the embedded seed and shows the distinct "no local state could be recovered" notice (FR-012) — not the same notice as step 5, and not silence.

## Out of scope (must NOT appear in Milestone 2)

- An incremental update/operation log in `LocalStore` (only whole snapshots)
- A persisted or reused Loro `PeerID` across sessions
- `device_label` appearing in a pairing payload or DataChannel message
- Support for more than one active peer session at a time (unchanged from Milestone 1)

## Next

`/speckit-tasks` to generate the dependency-ordered implementation task list from this plan.
