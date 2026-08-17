# Contract: Currently Connected Peers (Milestone 3)

**Modules**: `shell::ui`, reading `shell::peer::PeerStatus` and local `device_label`  
**Depends on**: `specs/002-durable-local-peers/contracts/connection-state.md`

This release does **not** add a multi-peer session registry. `shell::peer` still holds one active session. The "short list of currently connected peers" is a filtered view of that session.

## List contents

| `PeerStatus` | List rows |
|--------------|-----------|
| `Connected`, `Syncing`, `Synced` | Exactly one row: the local `device_label` (human-readable name, never a raw session id) |
| `Disconnected`, `Pairing`, `Connecting`, `Error` | Zero rows (empty list / "nobody connected") |

Disconnected and historical sessions MUST NOT appear as if they were connected.

## Updates

The list MUST update without a page reload when `PeerStatus` changes (same `on_status` path Milestone 2 already uses for the connection indicator).

`device_label` remains local-only: it is not added to the pairing payload or DataChannel (unchanged from `contracts/local-store.md` / connection-state.md).

## Non-goals (M3)

- More than one simultaneous live session
- A remembered contacts book
- Exchanging names between devices
