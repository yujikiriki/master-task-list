# Agent Onboarding

This is the fast path for understanding and changing Master Task List. Read this file first, then load only the symbols involved in the task.

## What this repository is

Master Task List is a local-first, peer-to-peer task portfolio written in Rust and compiled to WebAssembly. The release artifact is one self-contained `master-task-list.html` file.

- State is a Loro CRDT persisted in IndexedDB.
- Peers sync directly through a WebRTC data channel.
- Pairing is manual offer/answer exchange, optionally transported as QR codes.
- There is no server-side application, signaling service, STUN, or TURN.
- The domain layer is deliberately independent of the browser, WASM, and Loro.

The central runtime path is:

```text
DOM event
  -> crates/app::handle_event
  -> core::decide(state, command) -> Vec<Op>
  -> shell::CrdtDoc::apply(ops) -> incremental Loro update
  -> send update to a connected peer
  -> core::project(state, view_params) -> View
  -> shell::Ui::render(view)
  -> debounced IndexedDB snapshot save
```

Remote data follows `peer message -> parse frame -> CrdtDoc::import -> rerender -> save`. Remote imports intentionally preserve local `ViewParams` such as filters.

## Architecture and dependency rule

```text
crates/app  ->  crates/shell  ->  crates/core
    |               |
    |               +-- browser DOM, IndexedDB, WebRTC, Loro, QR
    +-- lifecycle and orchestration

xtask -> build/pack/check utilities
web   -> static host markup and CSS
e2e   -> packed-artifact browser tests
```

Dependencies point inward. `crates/core` must remain pure Rust and may not depend on or import `loro`, `web-sys`, `js-sys`, `wasm-bindgen`, `getrandom`, or `qrcode`. Verify this with:

```bash
cargo xtask check-boundary
```

Choose the change location by responsibility:

| Concern | Start here | Important symbols |
|---|---|---|
| Task/topic types and validation | `crates/core/src/model.rs` | `TaskState`, `Task`, `TaskText`, `Bucket`, `Year`, `TopicId`, `TopicName` |
| User intent and business rules | `crates/core/src/command.rs`, `decide.rs` | `Command`, `Rejected`, `Op`, `decide` |
| Filtering, grouping, metrics, display data | `crates/core/src/project.rs` | `ViewParams`, `View`, `project` |
| CRDT schema and operation translation | `crates/shell/src/crdt.rs` | `CrdtDoc::{apply,read_state,import}`, `write_task_map`, `read_task_map` |
| Local durability and recovery | `crates/shell/src/store.rs` | `LocalStore`, `LocalStoreRecord`, `select_recovery`, `SAVE_DEBOUNCE_MS` |
| Peer frame envelope | `crates/shell/src/frame.rs` | `wrap_snapshot_frame`, `wrap_update_frame`, `parse_frame` |
| WebRTC connection lifecycle | `crates/shell/src/peer.rs` | `PeerSession`, `PeerStatus` |
| Offer/answer JSON and QR | `crates/shell/src/pairing.rs` | `PairingPayload`, `encode_payload`, `decode_payload`, `qr_svg` |
| DOM construction and delegated events | `crates/shell/src/ui.rs` | `Ui`, `UiEvent`, `Ui::render`, `bind_delegated` |
| App boot and cross-layer coordination | `crates/app/src/lib.rs` | `boot`, `handle_event`, `apply_command`, `on_peer_message`, `schedule_save` |
| Seed generation and single-file packing | `xtask/src/main.rs` | `build_seed`, `pack_html`, `portfolio_to_task_state` |
| Host markup/styles | `web/index.html`, `web/styles.css` | DOM IDs must agree with `ui.rs` and E2E helpers |

## Repository map

- `crates/core/`: deterministic domain model. Most behavior should be unit-testable here without WASM.
- `crates/shell/`: platform adapters and browser-facing implementation.
- `crates/app/`: `#[wasm_bindgen(start)]`-style entry, application state, event dispatch, persistence scheduling, and peer wiring.
- `crates/app/seed/portfolio.loro`: embedded initial CRDT snapshot.
- `sample-portfolio.json`: source data consumed by `cargo xtask build-seed`.
- `web/`: unpacked development host page and CSS.
- `xtask/`: repository-specific CLI invoked as `cargo xtask ...`.
- `e2e/`: browser runner, two local servers, shared browser helpers, and scenarios B-F.
- `specs/001-replicated-task-list/`: base command/view/CRDT/peer-sync design.
- `specs/002-durable-local-peers/`: IndexedDB durability, recovery, and connection-state design.
- `specs/003-classification-easy-pairing/`: topics, classification, QR pairing, and connected-peer UI.
- `docs/loro-tech-doc.txt`: local Loro reference; consult it before guessing at Loro semantics.

## Domain and state invariants

- Commands do not mutate state directly. `core::decide` validates a `Command` against a `TaskState` and returns domain `Op`s or `Rejected`.
- The shell is the functional-core/imperative-shell boundary: it supplies timestamps and new task IDs, then translates `Op`s into Loro mutations.
- `TaskState.order` is authoritative task order; task records live in `TaskState.tasks`.
- The Loro document uses a movable list named `tasks` and a metadata map containing `schema_version` and `topics`.
- Topic IDs are derived from topic names. Renaming a topic may create a new ID, remove the old topic, and retarget every affected task.
- Years remain task fields, not a separate catalog. Buckets are a closed enum.
- Projection is read-only. `core::project` derives metrics, visible sections, available topics, and years from current state plus local `ViewParams`.
- Empty topics remain available for filters even when no rendered task uses them. Empty year/topic groups are removed from rendered sections.
- A local command produces update bytes only after `CrdtDoc::apply` commits. Send those bytes only when `PeerStatus::can_send_update()` is true.
- Remote CRDT imports must not be rebroadcast as local updates. Convergence tests cover this boundary.
- On connection, peers exchange a full snapshot; while connected, they exchange incremental updates.
- The device nickname is local IndexedDB data and is never sent over the peer channel.

## Persistence and recovery

IndexedDB uses database `master-task-list` and object store `local_store`. Saves are full Loro snapshots on a short debounce (currently 300 ms), with a flush when the page becomes hidden or closes.

Boot recovery order:

1. Load a valid `current_snapshot`.
2. If current is corrupt, try `previous_snapshot` and show a recovery notice.
3. If neither is usable, load the embedded portfolio seed and show the unrecoverable notice.
4. With no prior local state, load the seed without a recovery notice.

When changing persistence, preserve the current/previous generation rotation and test both parsing and boot-selection behavior. Storage is origin-scoped, which is why E2E uses ports `8801` and `8802` for independent peers.

## Peer and pairing lifecycle

The visible state progression is approximately:

```text
Disconnected -> Pairing -> Connecting -> Connected -> Syncing -> Synced
```

The offerer creates an SDP offer and ICE candidates; the answerer accepts it and returns an answer; the offerer accepts the answer. The same JSON payload is used by copy/paste and QR paths. `RtcConfiguration` intentionally has no ICE servers, so pairing is for directly reachable/LAN peers using host candidates.

Keep these edge cases in mind:

- `accept_answer` must leave the `PeerSession` accessible in app state across its async work. Taking it out can lose the zero-latency data-channel-open callback.
- The Disconnect button has a known re-entrancy bug: `handle_event` holds `app.borrow_mut()`, `peer.disconnect()` synchronously invokes a status callback, and the callback attempts a second mutable borrow. This can abort the WASM app. The current E2E offline phase uses reload and does not cover this control.
- `file://` is unsupported for normal testing; use an HTTP origin for IndexedDB and browser automation.

## Making a fix efficiently

1. Identify the layer from the responsibility table. Avoid starting in `app` when the rule belongs in `core`, or in `ui` when the shape belongs in `project`.
2. Find the exact symbol and its references with Serena or codebase-memory; do not load whole large files such as `ui.rs` unless necessary.
3. Read the nearest contract under `specs/` when changing serialized state, commands, view shape, persistence, or pairing payloads.
4. Add the narrowest test at the same boundary as the fix.
5. Run formatting, the relevant crate test, the boundary check, then widen verification according to risk.
6. Rebuild `master-task-list.html` before browser testing; the checked source and packed artifact can otherwise disagree.

Typical change propagation:

- New domain command: `command.rs` -> `decide.rs` tests -> `crdt.rs::apply` -> `UiEvent`/`handle_event` -> E2E if user-visible.
- New persisted task field: `model.rs` -> commands/ops -> CRDT write/read/apply -> projection -> UI -> convergence/recovery tests; consider schema compatibility.
- New filter/display grouping: `ViewParams`/`project` -> UI controls/rendering -> app event mapping.
- New peer message kind: `frame.rs` -> peer send path -> `on_peer_message` -> convergence tests.
- DOM ID or structure change: `ui.rs` and/or `web/index.html` -> `e2e/lib/common.sh` and `e2e/mcp-playbook.md` selectors.
- Seed input change: `sample-portfolio.json` -> `cargo xtask build-seed` -> commit updated `crates/app/seed/portfolio.loro` if intended.

## Build and verification

The toolchain is pinned to stable Rust with `rustfmt`, `clippy`, and `wasm32-unknown-unknown`. `wasm-pack` is an external prerequisite.
The repository's `.cargo/config.toml` defaults ordinary Cargo commands to the native `x86_64-unknown-linux-gnu` target and defines `cargo xtask` as an alias for `cargo run -p xtask --`.

Fast checks:

```bash
cargo fmt --check
cargo test -p core
cargo test -p shell
cargo xtask check-boundary
```

Broader native checks:

```bash
cargo test --workspace
cargo clippy --workspace --all-targets -- -D warnings
```

Build the embedded seed and packed release:

```bash
cargo xtask build-seed
cargo xtask pack-html
# output: master-task-list.html
```

Unpacked local preview:

```bash
cargo xtask build-seed
wasm-pack build crates/app --target web --out-dir ../../pkg
python3 -m http.server 8080
# open http://localhost:8080/web/
```

Browser E2E requires `barebrowse`, Chromium, Python 3, and `curl`:

```bash
bash e2e/run-e2e.sh
bash e2e/run-e2e.sh --only c
bash e2e/run-e2e.sh --only b,e
bash e2e/run-e2e.sh --no-native
```

For a single scenario, first run `bash e2e/serve.sh start`. Read `e2e/README.md` for coverage and `e2e/mcp-playbook.md` for the two-page browser-MCP sync procedure.

Test ownership:

- `crates/core/src/decide.rs`: command acceptance/rejection and emitted operations.
- `crates/core/src/project.rs`: metrics, ordering, filters, and view grouping.
- `crates/shell/tests/convergence.rs`: CRDT snapshot/update convergence and classification preservation.
- `crates/shell/tests/recovery.rs`: snapshot recovery selection and restored-state convergence.
- `crates/shell/tests/pairing_qr.rs`: QR generation behavior.
- `crates/shell/src/frame.rs` and `pairing.rs`: local wire-format unit tests.
- `e2e/scenario-b-durability.sh`: browser durability.
- `e2e/scenario-c-sync.sh`: live sync, offline divergence, and reconnection convergence.
- `e2e/scenario-d-label.sh`: local device-label behavior.
- `e2e/scenario-e-corruption.sh`: corrupted-snapshot fallback.
- `e2e/scenario-f-validation.sh`: browser-side input validation.

## Fast code discovery with MCP

The codebase-memory project name is `home-yuji-git-master-task-list`. If it is missing or stale after substantial edits, index the repository first:

```text
index_repository(repo_path="/home/yuji/git/master-task-list", mode="moderate")
```

Use graph discovery before text search:

```text
# Architecture, package boundaries, hotspots, and entry points
get_architecture(
  project="home-yuji-git-master-task-list",
  aspects=["overview", "structure", "dependencies", "entry_points", "hotspots", "clusters"]
)

# Natural-language symbol discovery
search_graph(
  project="home-yuji-git-master-task-list",
  query="local snapshot recovery IndexedDB",
  include_connected=true,
  limit=20
)

# Exact symbol discovery
search_graph(
  project="home-yuji-git-master-task-list",
  name_pattern="^(handle_event|apply_command|on_peer_message)$",
  label="Function",
  include_connected=true
)

# Call impact; use inbound before changing a shared symbol
trace_path(
  project="home-yuji-git-master-task-list",
  function_name="decide",
  direction="inbound",
  depth=3,
  mode="calls",
  include_tests=true
)

# Read one body after search_graph returns its qualified_name
get_code_snippet(
  project="home-yuji-git-master-task-list",
  qualified_name="home-yuji-git-master-task-list.crates.core.src.decide.decide",
  include_neighbors=true
)
```

Use Serena for file-local symbol structure, precise references, and edits:

```text
# Required once per session before using the other Serena tools
initial_instructions()
activate_project(project="/home/yuji/git/master-task-list")

# Understand a file without reading it all
get_symbols_overview(relative_path="crates/shell/src/ui.rs", depth=1)

# Read just one class/function/method
find_symbol(
  relative_path="crates/shell/src/crdt.rs",
  name_path_pattern="CrdtDoc/apply",
  include_body=true
)

# Find the callers that must remain compatible
find_referencing_symbols(
  relative_path="crates/core/src/decide.rs",
  name_path="decide"
)
```

Prefer `search_graph`, `trace_path`, and Serena symbol tools for code. Use `rg` for string literals, DOM IDs, error messages, configuration values, shell scripts, and Markdown. After changing code, remember that a codebase-memory index may describe the pre-change tree until it is reindexed.

## High-value searches

```bash
# DOM contracts shared by UI and E2E
rg 'get_element_by_id|querySelector|#[A-Za-z_-]+' crates/shell/src/ui.rs web e2e

# Serialized CRDT keys and IndexedDB fields
rg 'schema_version|current_snapshot|previous_snapshot|device_label|"tasks"|"topics"' crates specs

# User-visible errors/statuses and their tests
rg 'set_error|RecoveryOutcome|PeerStatus|recovery notice' crates e2e specs

# Requirements behind a behavior
rg 'FR-[0-9]+|acceptance|Scenario' specs
```

## Working-tree safety

This repository is often used while a feature branch has in-progress edits. Before modifying anything, run `git status --short`, treat all existing changes as user-owned, and keep unrelated diffs intact. Do not regenerate the seed or packed HTML unless the task requires it, because generated artifacts can create large, intentional diffs.

When handing off a change, report the files changed, tests actually run, tests not run, and any browser/manual validation still needed.
