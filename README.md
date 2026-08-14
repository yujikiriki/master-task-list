# Master Task List (Release 0.1)

Local-first, replicated task portfolio that runs as **one self-contained HTML file**.
No server. LAN peer sync via WebRTC with empty `iceServers` and manual SDP pairing payloads.

## Quick start

```bash
# Toolchain
rustup target add wasm32-unknown-unknown
cargo install wasm-pack

# Build embedded Loro seed from the portfolio export
cargo xtask build-seed

# Boundary check (core must stay free of loro/web-sys/js-sys/wasm-bindgen/getrandom)
cargo xtask check-boundary

# Unit tests
cargo test -p core
cargo test -p shell

# Pack single-file release artifact
cargo xtask pack-html
# → master-task-list.html
```

Dev host (multi-file):

```bash
cargo xtask build-seed
wasm-pack build crates/app --target web --out-dir ../../pkg
python3 -m http.server 8080
# open http://localhost:8080/web/
```

## Session-local durability (M1)

Refresh reloads the **embedded portfolio seed**. In-memory edits are not persisted to IndexedDB in Milestone 1. Pairing reconnect after disconnect converges again for that session.

## Milestone 1 non-goals

- IndexedDB persistence
- QR pairing
- JSON import/export UI
- History / undo UI
- Create / rename topics (reclassify among seed topics only)

## Layout

- `crates/core` — pure model / command / decide / project
- `crates/shell` — `crdt`, `peer`, `pairing`, `ui`
- `crates/app` — WASM entry + embedded seed
- `xtask` — `build-seed`, `check-boundary`, `pack-html`
- `web/` — host page + styles
