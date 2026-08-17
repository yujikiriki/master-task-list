# Root-level browser E2E suite

Automated end-to-end checks for the packed single-file release
(`../master-task-list.html`), including the **two-peer CRDT sync** that used to be
a manual laptop+Android check.

Two drivers, one goal:

- **barebrowse CLI** — two storage-isolated browser *processes* pairing over
  loopback WebRTC (`scenario-c-sync.sh`). Scriptable / CI-friendly.
- **chrome-devtools MCP** — one browser, two *pages* on two origins
  (`mcp-playbook.md`). Agent-driven; most reliable headless WebRTC.

## Quick start

```bash
# From the repo root:
bash e2e/run-e2e.sh            # A (native) + B, C, D, E (browser)
```

The runner builds `master-task-list.html` if it's missing, runs the native tests,
starts two loopback static servers, runs every scenario, prints a summary, and
exits nonzero on any failure.

```bash
bash e2e/run-e2e.sh --only c       # just the two-peer CRDT sync
bash e2e/run-e2e.sh --only b,e     # a subset
bash e2e/run-e2e.sh --no-native    # skip cargo tests
bash e2e/run-e2e.sh --keep-serving # leave the static servers up afterwards
```

Individual scenarios (need servers up — `bash e2e/serve.sh start` first):

```bash
bash e2e/scenario-c-sync.sh        # two-peer pair / live sync / offline / converge
bash e2e/scenario-g-file-durability.sh  # direct file:// (Chromium + Firefox)
bash e2e/scenario-b-durability.sh
bash e2e/scenario-d-label.sh
bash e2e/scenario-e-corruption.sh
```

## Requirements

- `barebrowse` on PATH (Node ≥ 22), a Chromium-based browser, `python3`, `curl`.
- Rust toolchain + `wasm-pack` (only needed if the HTML artifact must be built).
- For the MCP path: the `chrome-devtools` server registered in the repo
  `../.mcp.json` (restart your MCP client after adding it).

## Coverage

| Quickstart scenario | Driver | Automated here |
|---|---|---|
| **A** — `select_recovery` (native) | `cargo test -p core && -p shell` | Full |
| **B** — close/reopen durability | barebrowse (1 peer) | Full (reload proxy, 3 cycles) |
| **G** — direct `file://` durability | Playwright (Chromium + Firefox) | Full (immediate reload, fallback, isolation) |
| **C** — two-peer diverge/reconnect/converge | barebrowse (2 procs) + MCP (2 pages) | **Full, automated** |
| **D** — peer nickname | barebrowse (1 peer) | Label hidden + persistence; FR-008 (other device) manual |
| **E** — corruption fallback | barebrowse (1 peer) | Full (FR-011 + FR-012 notices) |

## How it works

- **Storage isolation:** IndexedDB is per-origin. The suite serves the same HTML
  on two loopback ports (`8801`, `8802`) so each peer has its own store. The
  two-process barebrowse path additionally gets its own temp `--user-data-dir`
  per session (each `barebrowse` runs from its own `e2e/.peers/<peer>` dir).
- **Pairing:** the app uses manual copy-paste SDP over a WebRTC DataChannel
  (empty ICE servers, host candidates only). The helpers automate the
  offer→answer→accept dance and gate on `#peerStatus` reaching `Synced`.
- **Offline phase:** driven by reload (the spec's "close and reopen"), which also
  proves durability — not by the Disconnect button (see note below).
- **Convergence:** after an offline divergence and reconnect, both peers must end
  with identical task sets including both offline edits.

## Layout

```
e2e/
  run-e2e.sh            orchestrator (A..E, summary, nonzero exit on fail)
  serve.sh             start/stop two loopback static servers
  lib/common.sh        peer-parametrized barebrowse helpers (open/eval/pair/…)
  scenario-c-sync.sh   two-peer CRDT sync (barebrowse, 2 processes)
  scenario-g-file-durability.sh / .mjs  file:// durability (Playwright)
  package.json             Playwright dependency for Scenario G
  scenario-d-label.sh
  scenario-e-corruption.sh
  mcp-playbook.md      Scenario C via chrome-devtools MCP (1 browser, 2 pages)
  .peers/              gitignored scratch (per-peer dirs, server pids/logs)
```

## Notes, risks, findings

- **Direct `file://`**: Scenario G uses Playwright persistent profiles against `file://` URLs. The barebrowse HTTP suite (B–F) still serves over `http://127.0.0.1` because barebrowse cannot open `file://` on all builds. Normal desktop use supports opening `master-task-list.html` directly (IndexedDB or localStorage fallback).
- **Two bugs surfaced while building this suite** (both latency-masked, so they
  never showed up in manual two-device testing over a real network):
  1. **Offerer sync race — fixed.** `accept_answer` (`crates/app/src/lib.rs`)
     `take()`-d the peer out of app state across its `await`; on zero-latency
     loopback the DataChannel opens *during* that await, so `on_channel_open`
     found no peer and the offerer silently never sent its snapshot (stuck at
     `Connected`). Fixed by cloning the (Rc-backed) peer handle and leaving it in
     state. Scenario C depends on this fix.
  2. **Disconnect re-entrancy — reported, not fixed.** Clicking `#disconnect`
     calls `peer.disconnect()` while the `Disconnect` handler holds
     `app.borrow_mut()`; `disconnect()` synchronously fires `on_status`, which
     re-enters `app.borrow_mut()` → RefCell double-borrow panic (fatal under
     `panic = "abort"`). The peer freezes at its last status. The suite avoids the
     Disconnect button (it uses reload for the offline phase, matching the spec),
     so it doesn't gate on this. Worth fixing before relying on the Disconnect
     control / Scenario D's "disconnect without reload" assertion.
- **WebRTC in headless works here** for both two-process and one-browser-two-page
  topologies once bug #1 is fixed. If a future environment blocks cross-process
  loopback candidates, prefer the MCP one-browser path (`mcp-playbook.md`).
```
