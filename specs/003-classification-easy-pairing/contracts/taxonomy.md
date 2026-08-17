# Contract: Taxonomy Commands, Projection, and Sync (Milestone 3)

**Modules**: `core::command`, `core::decide`, `core::project`, `shell::crdt`  
**PRD names**: `TaskStore.reclassify_task` / `create_topic` / `rename_topic` (docs only; code uses `Command` / `Op` / `crdt`)

Extends `specs/001-replicated-task-list/contracts/commands.md`, `view.md`, and `crdt.md`. Peer transport remains `specs/001-replicated-task-list/contracts/peer-sync.md`.

Analyze resolutions: F1 = name-as-key uniqueness; F3 = UI constructs `CreateTopic.id` from the trimmed name.

## Commands added

| Variant | Fields | Semantics |
|---------|--------|-----------|
| `CreateTopic` | `id: TopicId`, `name: TopicName` | Insert `topics[id] = name`. UI sets `id` from the trimmed name (same string). Topic exists with zero tasks. |
| `RenameTopic` | `id: TopicId` (old), `name: TopicName` (new) | Insert new key, remove old key, retarget every task that stored the old id. |

`Reclassify` is unchanged from Milestone 1: among **existing** destinations, now including destinations created in this release.

### decide

```text
decide(
  state: &TaskState,
  cmd: Command,
  now: Timestamp,
  new_task_id: TaskId,
) -> Result<Vec<Op>, Rejected>
```

`new_task_id` is unused for taxonomy commands. `CreateTopic.id` is already on the command and MUST equal the trimmed `name`.

### Rejected (additions)

| Variant | When |
|---------|------|
| `EmptyTopicName` | Should not reach `decide` if `TopicName::try_new` is used; retained as a fail-closed belt if a blank name is submitted |
| `DuplicateTopicName` | Trimmed name equals another topic's name |
| `TopicIdNameMismatch` | `CreateTopic.id` is not the trimmed name |
| `UnknownTopic` | `RenameTopic` id not in `state.topics`; also existing reclassify/add case |

On any `Rejected`, the taxonomy and tasks are unchanged.

## Ops added

| Variant | Role |
|---------|------|
| `SetTopic { id, name }` | Write `meta.topics[id] = name` (create, or the insert half of rename) |
| `RemoveTopic { id }` | Delete `meta.topics[id]` (rename only — not a user-facing delete command) |

`RenameTopic` success is `SetTopic` (new) + `RemoveTopic` (old) + `SetField { Topic }` for each affected task.

`shell::crdt::apply` matches these variants, writes the topics map, commits. Existing local-update subscription broadcasts the bytes. `read_state` already rebuilds `TaskState.topics` from that map. Invalid stored names on read: skip the entry (do not panic); do not invent a fallback key that could collide.

## View / filters / navigation

```text
project(state: &TaskState, params: &ViewParams) -> View
```

`View` MUST include:

- `available_topics` — every topic in `state.topics` (empty included), names current
- `available_years` — distinct years on tasks
- existing grouped sections, Done group, metrics

`ViewParams` MUST include `selected_topic: Option<TopicId>` (local). Remote import MUST preserve search/bucket/year. If `selected_topic` is absent from `state.topics` after a remote rename (id changed because id *is* the name), treat that filter as unset rather than showing an empty list. Local rename SHOULD remap `selected_topic` old→new in the app.

UI MUST:

- Rebuild year and topic destination controls from `available_*` on every render
- Show every `available_topics` entry in navigation (not only topics that currently have visible tasks)
- Never offer Done as a bucket destination
- Offer a way to assign a year that is not yet in `available_years`

## Invariants

1. Lasting taxonomy changes only through ops from `decide` (`SetTopic`, `RemoveTopic`, and rename `SetField`s).
2. DOM never authors `meta.topics` directly.
3. `SetCompleted` never clears bucket/year/topic.
4. Buckets remain the five-variant closed set; no bucket catalog ops.
5. No user-facing delete-topic command. `RemoveTopic` is only valid as part of rename.
6. Topic map key == trimmed name, so concurrent same-name creates merge to one topic.

## Sync

A linked peer MUST see create/rename/reclassify without reload, via the existing incremental-update path. After disconnect–diverge–reconnect: same-name creates are one topic; each task's bucket/year/topic field last-write-wins; concurrent *renames* of one topic to two different names may yield two topics.
