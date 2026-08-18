# Master Task List (Release 0.4)

Local-first, peer-to-peer task portfolio that runs as **one self-contained HTML file**.
Devices on the same LAN sync directly via WebRTC and manual SDP pairing payloads.

Task state is **persisted locally** (IndexedDB when available; pathname-scoped `localStorage` fallback on `file://`) and recovered after a full browser close/reopen. If the latest snapshot is unreadable, the app falls back to the previous generation and shows a recovery notice.

Release 0.3 added an editable topic taxonomy (create/rename topics, reclassify by bucket/year/topic), QR encoding around the same pairing payload when a browser supports it, and a short currently-connected list. **Copy/paste pairing remains the always-available path.**

**Release 0.4** makes the portfolio portable outside browser storage: export a human-readable JSON copy or an exact `.loro` snapshot, import JSON as a **Merge** (adds to the current list) or a confirmed **Replace**, restore a snapshot, and create a portable backup before a risky change. Invalid imports leave the current document unchanged.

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
| Node.js + npm | Scenario G (`file://` durability via Playwright in `e2e/`) |
| Chromium-based browser | Headless target for `barebrowse` and Playwright |
| `python3` | Two loopback static servers (`e2e/serve.sh` → `python3 -m http.server` on `:8801` / `:8802`) |
| `curl` | Readiness check that the packed HTML is being served |
| chrome-devtools MCP (optional) | Agent-driven two-page Scenario C; see [`e2e/mcp-playbook.md`](e2e/mcp-playbook.md) |

`file://` works for **normal desktop use** (Chromium-family and Firefox): open `master-task-list.html` directly and edits persist via IndexedDB or the automatic localStorage fallback. The barebrowse HTTP suite (B–F) still serves over `http://127.0.0.1`; Scenario G (`bash e2e/scenario-g-file-durability.sh`) validates direct-file reload/close durability.

## Quick start

```bash
# Toolchain
rustup target add wasm32-unknown-unknown
cargo install wasm-pack

# Build embedded Loro seed from the portfolio export
cargo xtask build-seed

# Boundary check (core must stay free of loro/web-sys/js-sys/wasm-bindgen/getrandom/qrcode)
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

Edits are saved **immediately after every change** (write-through):

- **IndexedDB** when the probe succeeds (async, serialized writes; status shows Saving/Saved)
- **localStorage** fallback when IndexedDB is blocked — typical under `file://` — keyed by absolute pathname hash (sync, completes before the handler returns)

On reopen:

- Valid `current_snapshot` → load silently
- Corrupt `current_snapshot` but valid `previous_snapshot` → recover with a notice
- Both unreadable → fall back to the embedded portfolio seed with a distinct notice
- No prior save (first run) → embedded seed persisted on first boot, no notice

If storage is unavailable or quota is exceeded, `#storageStatus` states clearly that changes will not survive reload.

Peer sync is unchanged from Milestone 1: full snapshot exchange on connect, incremental updates while connected. A local **device nickname** (never sent over the peer channel) appears next to the connection-state indicator during pairing.

## Classification and pairing (M3)

- **Topics**: create and rename topics; navigation and filters derive from current document data (empty topics included)
- **Reclassify**: move tasks among buckets, years (including newly typed years), and topics
- **QR pairing**: when `BarcodeDetector` and a camera are available, scan offer/answer QR codes; otherwise copy/paste the same JSON payloads
- **Connected list**: one row with your local device nickname while linked

## Import, export, and backup (M4)

- **Export JSON**: a readable `master-task-list/v1` file with each task's text, completion, bucket, year, and topic, plus the topic taxonomy — a projection of the document, not canonical storage
- **Export snapshot**: an exact, lossless `.loro` binary straight from the CRDT document; also the format used for a **backup** before a risky change
- **Import JSON**: choose **Merge** (adds the imported tasks to the current list; same-name topics collapse; syncs to a connected peer like any other edit) or **Replace** (substitutes the whole list after an explicit confirmation, with a one-click backup offered first)
- **Restore snapshot**: rebuilds the exact document from a `.loro` file, gated by the same confirmation as Replace
- **Safe validation**: a missing, malformed, wrong-shape, unsupported-version, or truncated import is rejected as a whole — the active document, its topics, order, and your current filters are left exactly as they were, with a clear message

## Milestone 4 non-goals

- Automatic or scheduled backups, cloud/off-device backup storage
- Importing foreign or third-party task formats, selective/partial per-task import
- Undo/redo history beyond user-saved backups, export encryption
- A second JSON schema version or a migration engine (only `master-task-list/v1` ships)

## Milestone 3 non-goals

- Topic delete, topic merge, bucket create/rename
- A `years` catalog in Loro (years remain task fields)
- Signaling, STUN, TURN, or multi-peer registries

## Layout

- `crates/core` — pure model / command / decide / project
- `crates/shell` — `crdt`, `store`, `peer`, `pairing`, `ui`
- `crates/app` — WASM entry + embedded seed
- `xtask` — `build-seed`, `check-boundary`, `pack-html`
- `web/` — host page + styles
- `e2e/` — browser suite (`run-e2e.sh`, `serve.sh`, scenarios); needs `barebrowse`, `python3`, `curl`
