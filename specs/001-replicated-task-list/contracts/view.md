# Contract: View Projection (Milestone 1)

**Module**: `core::project` + shell UI render  
**PRD name**: UI projection

## Signature

```text
project(state: &TaskState, params: &ViewParams) -> View
```

## ViewParams (local-only)

| Field | Synced? |
|-------|---------|
| search_text | No |
| selected_bucket | No |
| selected_year | No |

In-page navigation uses hash anchors (`#bucket-…`, `#topic-…`) that scroll to section IDs in the rendered list; navigation focus is not stored in `ViewParams`.

## View must provide

- Grouped/ordered task rows for current navigation
- Search and bucket/year filters applied to visibility only
- Metrics: **total**, **done**, **outstanding**, **completion** (derived every call)
- Done = `completed == true` (not a bucket)
- Order within groups follows global `TaskState.order`
- Topic/bucket labels resolved from state for display

## Non-goals (M1)

- Diffing engine
- Encoding View for the network
- Taxonomy admin UI

## Remote update rule

When `shell::crdt` imports remote bytes and the app re-projects, **ViewParams MUST be preserved** (search and filters unchanged unless the user changes them).