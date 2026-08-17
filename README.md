# Master Task List (Release 0.2)

Local-first, peer-to-peer task portfolio that runs as **one self-contained HTML file**.
Devices on the same LAN sync directly via WebRTC and manual SDP pairing payloads.

Task state is **persisted locally in IndexedDB** and recovered after a full browser close/reopen. If the latest snapshot is unreadable, the app falls back to the previous generation and shows a recovery notice.

## Dependencies

**Build and pack** (`cargo xtask pack-html`, unit tests, local preview):

| Tool | Why |
|---|---|
| [Rust](https://rustup.rs/) stable via `rustup` | Pinned in `rust-toolchain.toml` (`rustfmt`, `clippy`, `wasm32-unknown-unknown`) |
| [`wasm-pack`](https://rustwasm.github.io/wasm-pack/) | WASM build used by `cargo xtask pack-html` (`cargo install wasm-pack`) |
| `python3` | Optional local preview: `python3 -m http.server 8080` |

**Browser E2E** (`bash e2e/run-e2e.sh`; see [`e2e/README.md`](e2e/README.md)):

| Tool | Why |
|---|---|
| [`barebrowse`](https://github.com/hamr0/barebrowse) CLI on `PATH` (Node ≥ 22) | Drives isolated Chromium sessions for scenarios B–F (`npm install -g barebrowse`) |
| Chromium-based browser | Headless target for `barebrowse` |
| `python3` | Two loopback static servers (`e2e/serve.sh` → `python3 -m http.server` on `:8801` / `:8802`) |
| `curl` | Readiness check that the packed HTML is being served |
| chrome-devtools MCP (optional) | Agent-driven two-page Scenario C; see [`e2e/mcp-playbook.md`](e2e/mcp-playbook.md) |

`file://` does not work for this suite (barebrowse / IndexedDB). The HTML must be served over `http://127.0.0.1`.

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

Local multi-file preview:

```bash
cargo xtask build-seed
wasm-pack build crates/app --target web --out-dir ../../pkg
python3 -m http.server 8080
# open http://localhost:8080/web/
```

## Local durability (M2)

Edits are saved to **IndexedDB** (`master-task-list` / `local_store`) as full Loro snapshots on a short debounce, with an immediate flush when the tab is hidden or closed. On reopen:

- Valid `current_snapshot` → load silently
- Corrupt `current_snapshot` but valid `previous_snapshot` → recover with a notice
- Both unreadable → fall back to the embedded portfolio seed with a distinct notice
- No prior save (first run) → embedded seed, no notice

Peer sync is unchanged from Milestone 1: full snapshot exchange on connect, incremental updates while connected. A local **device nickname** (never sent over the peer channel) appears next to the connection-state indicator during pairing.

## Milestone 2 non-goals

- QR pairing
- JSON import/export UI
- History / undo UI
- Create / rename topics (reclassify among seed topics only)
- Multi-peer registry or incremental operation log persistence

## Layout

- `crates/core` — pure model / command / decide / project
- `crates/shell` — `crdt`, `store`, `peer`, `pairing`, `ui`
- `crates/app` — WASM entry + embedded seed
- `xtask` — `build-seed`, `check-boundary`, `pack-html`
- `web/` — host page + styles
- `e2e/` — browser suite (`run-e2e.sh`, `serve.sh`, scenarios); needs `barebrowse`, `python3`, `curl`
