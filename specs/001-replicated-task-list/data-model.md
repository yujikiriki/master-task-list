# Data Model: Direct Replicated Task List (Milestone 1)

**Feature**: `001-replicated-task-list`  
**Date**: 2026-08-13

Domain types in `core::model`. `shell::crdt` maps Loro ↔ `TaskState`. Invalid values unrepresentable after boundary parse (FA-11).

## Entities

### TaskId

- Newtype over UUID string/bytes
- Minted in shell; passed into `decide` for `AddTask`

### TaskText

- Smart constructor: trim; reject empty
- No re-validation downstream

### Bucket

Closed set only:

1. Immediate Financial  
2. Active Projects  
3. Committed Next  
4. Experiments  
5. Someday / Maybe  

**Invariant**: Done is **not** a bucket. Done ⇔ `completed == true` at projection.

### Year / TopicId

- `year`: optional; smart-constructed plausible range when present
- `topic`: optional id referencing a topic that **already exists in seed meta** (M1: no create/rename taxonomy commands)

### Timestamp

- Plain value (e.g. ms since epoch)
- Supplied by shell into `decide`; core never reads the clock

### Metadata

- Opaque per-task bag present on the CRDT map
- Round-tripped by `shell::crdt`; M1 UI does not edit freely
- Spec Key Entity: opaque metadata on Task

### Task

| Field | Type | Notes |
|-------|------|-------|
| id | TaskId | Stable |
| text | TaskText | Required |
| completed | bool | Complete / restore |
| bucket | Bucket | Required |
| year | Option\<Year\> | Optional |
| topic | Option\<TopicId\> | Optional; must exist in seed topics when set |
| created_at | Timestamp | Set on insert |
| updated_at | Timestamp | Bumped on mutating ops |
| metadata | Metadata | Opaque; preserve |

### TaskState

| Field | Type | Notes |
|-------|------|-------|
| order | Vec\<TaskId\> | From MovableList order |
| tasks | BTreeMap\<TaskId, Task\> | |
| topics | BTreeMap\<TopicId, TopicName\> | Read-only in M1 (from seed meta) |
| schema_version | u32 | From meta when present |

**Property invariants**:
- `order` is a permutation of `tasks.keys()`
- No duplicate ids
- Metrics / Done groups are **not** stored

### ViewParams (local-only, not in LoroDoc)

- search text, selected bucket, selected year, current section/nav focus
- Never sent on the wire in M1

## CRDT encoding (shell)

```text
LoroDoc
├── meta: LoroMap          # schema_version, topics, …
└── tasks: LoroMovableList
      └── [i]: LoroMap     # task fields listed above
```

## Commands (M1)

In scope: AddTask, EditText, SetCompleted (complete + restore), MoveTask, Reclassify (among **existing** bucket/year/topic only).

**Out of scope M1**: CreateTopic, RenameTopic, JSON import/export commands, undo/history commands.

## State transitions

```text
absent --AddTask--> active (completed=false)
active --SetCompleted(true)--> completed (classification unchanged)
completed --SetCompleted(false)--> active
* --EditText|Reclassify|MoveTask--> same id, updated fields/order
```

## Sync / session lifecycle (M1)

```text
load → import embedded snapshot (from portfolio JSON build) → read TaskState → project → render
UI event → Command → decide(now, new_task_id from shell) → Ops → crdt.apply → read → project → render
         → if channel open and local origin: peer.send(update bytes)
channel open → exchange full snapshots both ways → import remote → read → project → render
               (preserve ViewParams)
remote message → import (remote origin) → read → project → render
               (no rebroadcast; preserve ViewParams)
refresh → lose session doc → reload embedded seed
```

## Validation summary

| Rule | Where |
|------|-------|
| Non-empty text | TaskText constructor |
| Unknown task id | decide → Rejected |
| Reclassify to unknown topic | decide → Rejected |
| Move index out of range | decide → Rejected |
| Taxonomy edit | Not exposed in M1 |
