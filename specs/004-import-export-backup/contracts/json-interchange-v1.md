# Contract: `master-task-list/v1` JSON Interchange

**Owner**: `core::interchange` (pure). This is the human-readable, portable projection of the document. It is a **stable public contract**, deliberately decoupled from internal `TaskState` storage (research R1). It is **not** the canonical format — the `.loro` snapshot is (see `snapshot-backup.md`).

## Document shape

```json
{
  "schema": "master-task-list/v1",
  "topics": ["Home", "Finance", "Health"],
  "tasks": [
    {
      "id": "t-8f3a",
      "text": "Renew passport",
      "completed": false,
      "bucket": "financial",
      "year": "2026",
      "topic": "Finance"
    },
    {
      "id": "t-19c2",
      "text": "Book dentist",
      "completed": true,
      "bucket": "someday_maybe",
      "year": null,
      "topic": null
    }
  ]
}
```

- `schema` (string, required): MUST be exactly `"master-task-list/v1"`. Any other value or absence → rejected `UnsupportedSchema`.
- `topics` (array of string, required; may be empty): topic **names**, trimmed, unique. Topic id is the trimmed name (Milestone 3 identity), so names alone are sufficient. Empty topics (no task references them) are still listed — they are valid destinations.
- `tasks` (array, required; may be empty): the array order **is** the document order. Each element:
  - `id` (string, required): unique within the file. Used for referential integrity and Replace fidelity. **Merge mints a fresh id** and does not adopt this value.
  - `text` (string, required): non-empty after trim.
  - `completed` (bool, required).
  - `bucket` (string, required): one of the five bucket keys emitted by `Bucket::as_key` — `financial`, `active`, `next`, `experiment`, `someday`. Import MUST go through `Bucket::parse` (which also accepts the long labels), so an unknown value → rejected `InvalidField`.
  - `year` (string or null, optional): when non-null, must satisfy `Year::try_new`.
  - `topic` (string or null, optional): when non-null, must be a trimmed name present in `topics`.

**Not emitted / not accepted** in `v1` (research R7): `created_at`, `updated_at`, `metadata`, numeric `schema_version`. Unknown top-level or per-task keys → rejected `Malformed` (single-version, fail-closed — research R8). "Done" is never a bucket; completion is the `completed` flag only.

## Functions

### `export_json(&TaskState) -> String`

- Pure, read-only. Emits the object above with `tasks` in `TaskState.order` and `topics` from `TaskState.topics` (names).
- Round-trip law: `validate_json(export_json(s))` yields a `Portfolio` whose `to_task_state` equals `s` in visible fields (id, text, completed, bucket, year, topic, order, topics). Timestamps/metadata are not part of the visible-field equality (they are re-supplied on import).
- Deterministic: stable key order, stable task order; no clock, no randomness.

### `validate_json(&str) -> Result<Portfolio, ImportError>`

Order of checks (first failure wins; **no partial value** on error):

1. Parse JSON → else `NotJson`.
2. `schema == "master-task-list/v1"` → else `UnsupportedSchema { found }`.
3. Deserialize into the `PortfolioV1` DTO (shape/types, no unknown keys) → else `Malformed { detail }`.
4. Construct validated model values and check invariants → else `InvalidField { detail }`:
   - each `text` → `TaskText::try_new`;
   - each `bucket` → `Bucket::parse`;
   - each non-null `year` → `Year::try_new`;
   - each topic name → `TopicName::try_new`; names unique after trim;
   - each non-null task `topic` resolves to a listed topic;
   - task `id`s unique.

On success returns a `Portfolio` (see data-model.md) that cannot represent invalid data.

## Acceptance (tested natively in `core`)

- `export_json` of a known `TaskState` equals a fixture string (visible fields, stable order); document unchanged after export.
- Round-trip property: for arbitrary valid `TaskState`, `validate_json(export_json(s)).unwrap().to_task_state(now) == s` on visible fields.
- Rejects, each returning the specific `ImportError` and **no** `Portfolio`: non-JSON text; `schema` absent/other; missing required key; wrong type; unknown key; empty `text`; unknown `bucket`; malformed `year`; duplicate topic name; task `topic` not in `topics`; duplicate task `id`.
- Empty portfolio (`"tasks": []`, `"topics": []`) validates and round-trips.
