# Contract: Commands and Operations (Milestone 1)

**Modules**: `core::command`, `core::decide`  
**Consumers**: shell UI → `Command`; `shell::crdt` applies `Op`

## Command (M1)

| Variant | Fields | Semantics |
|---------|--------|-----------|
| `AddTask` | `text`, `bucket`, optional `year`, optional `topic` | Insert; id/timestamps from decide args |
| `EditText` | `id`, `text` | Rename/edit text |
| `SetCompleted` | `id`, `completed` | Complete or restore; keep classification |
| `MoveTask` | `id`, `to_index` | Reorder via MovableList move |
| `Reclassify` | `id`, `bucket`, `year`, `topic` | Move among **existing** destinations only |

**Not in M1**: CreateTopic, RenameTopic, import/export, undo.

### decide

```text
decide(
  state: &TaskState,
  cmd: Command,
  now: Timestamp,
  new_task_id: TaskId,
) -> Result<Vec<Op>, Rejected>
```

Pure. Time and ids from shell.

### Rejected

Unknown id; empty text never reaches decide; `to_index` not in `0..order.len()`; topic not in `state.topics` when `Some`.

## Op

| Variant | Role |
|---------|------|
| `InsertTask { at, task }` | New list entry + fields (incl. metadata default empty) |
| `SetField { id, field, value }` | text, completed, bucket, year, topic, updated_at, metadata |
| `Move { id, to_index }` | MovableList move |

## Invariants

1. Lasting task state changes only through Ops from `decide`.
2. DOM never authors lasting state directly.
3. `SetCompleted` never clears bucket/year/topic.
