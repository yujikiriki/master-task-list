# Contract: Import Operations (Merge / Replace)

**Owner**: pure planning in `core::interchange`; orchestration in `app` (`import_json`); DOM file read in `shell::ui`. Reuses the existing `Op`/`apply`/persist pipeline. No second state model.

## Merge — `import_json(text, Merge)`

**Behavior**: add the imported tasks and topics to the current document without discarding existing tasks (FR-006). Imported tasks become **new items with new identity**; same-name topics collapse to one.

**Sequence** (app handler):

1. `portfolio = core::interchange::validate_json(text)?` — on `Err`, surface the message, **stop**: no mutation, no peer send, no persist (FR-011/-013).
2. Mint `N` fresh `TaskId`s (`N = portfolio.tasks.len()`) and one `Timestamp` — shell responsibility (as `AddTask` does today).
3. `ops = core::interchange::merge_ops(&current_state, &portfolio, &fresh_ids, now)` — pure, total. `SetTopic` ops precede `InsertTask` ops.
4. `update = state.crdt.apply(&ops)` — **one** commit (atomic; FR-012).
5. If a peer is connected and `peer.status().can_send_update()`, send `update` (SC-006). A rejected import (step 1) sends nothing.
6. `write_through_persist(app)` — reuse Milestone 2 IndexedDB path (FR-014).
7. `rerender`.

**Guarantees**:
- Existing tasks remain; imported tasks appended in file order (FR-006, SC-005).
- Overlapping topic name → single topic (Milestone 3 identity).
- Merged tasks replicate to a connected peer as ordinary updates, no reload (SC-006).
- Local search/filter/navigation state preserved across the rerender (existing `ViewParams` behavior).

## Replace — `import_json(text, Replace)`

**Behavior**: substitute the whole document with the imported one, only after explicit confirmation (FR-007).

**Sequence** (app handler):

1. `portfolio = validate_json(text)?` — on `Err`, surface message, **stop** (document unchanged).
2. `state = portfolio.to_task_state(now)`; `candidate = CrdtDoc::from_task_state(&state)` — built into a temporary; live `AppState.crdt` still untouched.
3. **User confirmation** required (discarding current tasks). Cancel → drop `candidate`, nothing changes (FR-007).
4. On confirm: swap `AppState.crdt = candidate`.
5. `write_through_persist(app)`; `rerender`.

**Guarantees**:
- Validate-before-mutate: an invalid file returns at step 1, before any candidate/swap (FR-011).
- After confirm, the list is exactly the imported portfolio (SC-005).
- Cancel is a no-op.

## Merge vs Replace (observable difference — SC-005)

| | Merge | Replace |
|---|---|---|
| Existing tasks | kept | discarded (after confirm) |
| Imported tasks | added (fresh ids) | become the whole list (file ids) |
| Confirmation | not required | **required** |
| Peer sync | incremental updates (native) | local swap; converges on reconnect (see plan R4) |
| Atomicity | one `apply` commit | build-candidate-then-swap |

## Error surface

All `ImportError` variants (data-model.md) map to a clear, non-destructive message via the existing `set_error` path. In every rejection case the task list, topics, order, and active local filters/navigation are unchanged (FR-013), and nothing is sent to a peer (FR-015).

## Acceptance

- **Merge**: into a non-empty list, existing tasks remain and imported tasks are added; an overlapping topic collapses. With a peer connected, imported tasks appear on the peer without reload.
- **Replace**: confirmation appears; cancel changes nothing; confirm yields exactly the imported list; a fresh/empty replica reconstructs the full portfolio (SC-002).
- **Invalid (both modes)**: each bad input (malformed, wrong shape, unsupported version, forbidden value) leaves the document byte-for-byte unchanged and shows a message (SC-004); partial-valid input is rejected whole (FR-012).
