# Contract: Connection State (Milestone 2)

**Module**: `shell::peer` (`PeerStatus`), rendered by `shell::ui`

Replaces Milestone 1's `Idle | Connecting | Connected | Disconnected | Failed` with the seven states named in the Technical Definition. `Idle` is folded into `Disconnected` (no session is exactly "disconnected"); `Failed` is renamed `Error`. `contracts/peer-sync.md` (Milestone 1) still governs *what* is exchanged on connect (full snapshots); this contract governs only the *status* shown while that happens.

## States

```text
Disconnected — no session, or a previous session ended
Pairing      — creating/waiting on an offer or answer pairing payload
Connecting   — SDP set, RTCPeerConnection/RTCDataChannel negotiating
Connected    — RTCDataChannel "open" event fired
Syncing      — initial full-snapshot exchange in flight (contracts/peer-sync.md)
Synced       — both sides imported each other's initial snapshot; steady state
Error        — a hard failure occurred (bad/incomplete payload, off-LAN, import error, etc.)
```

## Transitions

```text
Disconnected --create_offer / accept_offer--> Pairing
Pairing      --local+remote SDP set, ICE negotiating--> Connecting
Connecting   --DataChannel "open"--> Connected
Connected    --begin full-snapshot exchange (on_channel_open)--> Syncing
Syncing      --both snapshots imported--> Synced
Synced       --ongoing incremental updates--> Synced   (no state change per update)
(any state)  --disconnect() / channel or pc "close"--> Disconnected
(any state)  --hard failure--> Error
Error        --user disconnects/resets--> Disconnected
```

`Synced` does not regress to `Syncing` for later incremental updates — `Syncing` names only the one-time initial handshake in `contracts/peer-sync.md`; the "keep full-snapshot synchronization on peer connection" requirement is about *what* happens on connect, not a repeating state on every update.

## UI contract

- The connection-state indicator MUST update without a page reload as `PeerStatus` changes (spec FR-006, US4).
- Whenever a peer session exists (any state from `Pairing` through `Synced`), the indicator MUST also show the local `device_label` (spec FR-007) — never only a raw session/connection identifier.
- `device_label` is edited locally and is never part of any pairing payload or DataChannel message (spec FR-008; contracts/local-store.md).

## Failure

Unchanged from Milestone 1's `contracts/peer-sync.md` failure table (bad/incomplete payload, off-LAN, import error) — those cases now surface as `PeerStatus::Error` specifically, instead of the M1 `Failed` variant, with the same visible-failure/local-list-remains-usable behavior.
