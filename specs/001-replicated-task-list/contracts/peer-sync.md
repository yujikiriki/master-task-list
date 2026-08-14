# Contract: Peer Sync & Pairing (Milestone 1)

**Modules**: `shell::peer`, `shell::pairing`  
**PRD capability names**: PeerManager / Pairing (docs only; code uses `peer` / `pairing`)

## Pairing

1. Create `RTCPeerConnection` with `iceServers: []`.
2. Create **one** reliable ordered `RTCDataChannel`.
3. Manual **copy/paste pairing payloads** (SDP offer/answer; no QR in M1).
4. User transfers payloads out-of-band.

## On DataChannel open

1. Each peer exports a **full Loro snapshot** via `shell::crdt`.
2. Each peer sends its snapshot and imports the other’s with `Origin::Remote`.
3. Both `read_state` → `project` → render (convergence).
4. Local `ViewParams` MUST be preserved across this re-project.

## After initial convergence

```text
shell::crdt local-update subscription → shell::peer.send(binary bytes)
on_message → crdt.import(bytes, Remote) → project → render
             // do not send again
             // preserve ViewParams
```

## Invariants

- No server, no STUN, no TURN, no signaling service.
- Remote updates never rebroadcast.
- Disconnect leaves in-memory local doc usable until tab close/refresh (M1: refresh reloads seed).

## Multi-peer

Not required for M1 demo (two devices). `shell::peer` may hold a single active session; multi-peer is later.

## Failure

| Case | Behavior |
|------|----------|
| Bad/incomplete pairing payload | Visible failure; local list remains |
| Off-LAN | Link fails; no Internet fallback |
| Import error | Surface error; keep prior doc |
