# Contract: CRDT Document (Milestone 1)

**Module**: `shell::crdt`  
**Owns**: `LoroDoc` (only module that names Loro types)  
**PRD capability name**: TaskStore (docs only; code uses `crdt`)

## API

```text
CrdtDoc::from_embedded_snapshot(bytes) -> CrdtDoc   # or equivalent type name in crdt.rs
apply(&self, ops: &[Op])
read_state(&self) -> TaskState
export_snapshot(&self) -> Vec<u8>
import(&self, bytes: &[u8], origin: Origin) -> Result<(), ImportError>
subscribe_local_updates(&self, sink: impl Fn(Vec<u8>))
```

### Origin

`Local | Remote` — remote imports must not be forwarded by `shell::peer`.

## Document layout

```text
LoroDoc
├── meta: LoroMap
└── tasks: LoroMovableList
      └── task: LoroMap
            id, text, completed, bucket, year, topic,
            created_at, updated_at, metadata
```

## Behaviors

1. Bootstrap from the **canonical embedded snapshot** (built from portfolio JSON) when the app starts (no IndexedDB in M1).
2. `apply` performs Ops including MovableList **move** for reorder; commit so subscribers observe local updates.
3. `read_state` builds immutable `TaskState` for core (full read each time — accepted).
4. PeerID: Loro default **random** per document instance; do not pin to user/device.
5. After channel open, `shell::peer` uses `export_snapshot` both ways; afterward sends **local-update** binary bytes from the subscription.
6. Concurrent same-task **text** edits: scalar last-write-wins via Loro; no character-level merge in M1.

## Non-goals (M1)

- IndexedDB load/save
- UndoManager / history UI
- JSON document interchange UI
