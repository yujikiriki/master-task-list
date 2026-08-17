# Contract: QR Pairing Convenience (Milestone 3)

**Modules**: `shell::pairing`, `shell::ui`  
**Peer transport**: unchanged — `specs/001-replicated-task-list/contracts/peer-sync.md`

QR is a convenience layer around the existing pairing payload. It MUST NOT introduce a second payload schema, a signaling service, STUN, TURN, or a different `RTCPeerConnection` configuration.

## Payload

The QR content is exactly the string produced by `encode_payload(&PairingPayload)` (JSON `{ role, sdp, ice_candidates }`). Scanning MUST feed that string into `decode_payload` and then the existing accept-offer / accept-answer path.

Copy/paste continues to use the same encode/decode functions and MUST remain visible and usable in the pairing panel whether or not a QR is shown.

## Encode

```text
qr_svg(payload: &str) -> Result<String, QrError>
```

- Pure: no DOM, no camera, no wasm gate. Native-testable.
- Uses `qrcode` (`std` + `svg` only) to encode `payload` as UTF-8 bytes.
- On success, returns an SVG string the UI mounts next to the corresponding offer-out / answer-out field.
- On failure (including payload larger than a single QR), returns `QrError`. The UI shows a visible failure and leaves copy/paste available. MUST NOT emit a truncated or partial code that would decode to a different payload.

## Decode (optional capability)

Scanning is offered only when **both** are true:

1. `"BarcodeDetector" in globalThis`, constructed with `formats: ["qr_code"]`
2. `getUserMedia` camera access succeeds (prefer `facingMode: "environment"`, otherwise any video input)

`BarcodeDetector.detect` on the live video element yields `rawValue`, which is passed to `decode_payload`.

If detection is unsupported, permission is denied, the camera fails, or `detect` errors: hide or disable scan, keep copy/paste, do not change `PeerStatus` to a hard `Error` unless the user was already in a pairing attempt that failed for payload reasons. Bindings for `BarcodeDetector` live in wasm-gated `shell::ui`, not in natively tested `pairing.rs`.

## UI contract

- Completion demonstration (analyze F2: B): display offer QR on the laptop → **scan** on the phone (do not paste the offer) → display answer QR on the phone → **scan the answer if the laptop has a camera, otherwise paste the answer**.
- Mixed capability is in-scope for shipping, not only an error path.
- Pairing still uses explicit user action (create offer / accept offer / accept answer). QR does not discover peers on the LAN.

## Persistence

Pairing payloads (text or QR) MUST NOT be written to `LocalStore`. Unchanged from "keep all state local except CRDT task state transferred through peer channels."

## Failure

| Case | Behavior |
|------|----------|
| QR encode fails (too large / invalid) | Visible error; copy/paste still works |
| No `BarcodeDetector` | Scan not offered; copy/paste works |
| Camera denied or absent | Scan fails visibly; copy/paste works |
| Scanned text is not a pairing payload | Existing `PairingError`; local list remains; user may retry |
| Off-LAN after a successful scan | Same as M1: link fails; no Internet fallback |
