# Research: Durable Local-First Peers (Milestone 2)

**Feature**: `002-durable-local-peers`
**Date**: 2026-08-14

The Technical Definition for this milestone was specific enough to leave no open `NEEDS CLARIFICATION` markers in Technical Context. This file records the design decisions made to turn that definition into an implementable, constitution-compliant approach, and the evidence behind each one.

## Decision: IndexedDB accessed directly via `web-sys`, no new crate

**Decision**: Implement `shell::store::LocalStore` using the `web-sys` IndexedDB bindings (`IdbFactory`, `IdbOpenDbRequest`, `IdbDatabase`, `IdbObjectStore`, `IdbTransaction`, `IdbRequest`, `IdbVersionChangeEvent`) already reachable through the existing `web-sys` dependency, adding only the needed Cargo feature flags.

**Rationale**: `shell::peer` already talks to `RTCPeerConnection`/`RTCDataChannel` the same way — raw `web-sys`, no wrapper crate. A new persistence-wrapper crate (e.g. a `gloo`/`idb`-style dependency) would duplicate a pattern the codebase already has and cost a new dependency to justify (Constitution III/VI: no new dependency without a function being unable to do the job). `web-sys` can do the job.

**Alternatives considered**: A third-party IndexedDB wrapper crate — rejected, adds a dependency and an abstraction layer for no capability `web-sys` lacks. `localStorage` (synchronous Web Storage) — rejected, the Technical Definition explicitly names IndexedDB, and `localStorage`'s ~5MB synchronous string-only API is a poor fit for binary Loro snapshots.

## Decision: One atomic transaction satisfies "write `previous_snapshot` before replacing `current_snapshot`"

**Decision**: Every snapshot save opens one IndexedDB `readwrite` transaction that (1) reads the existing record, (2) puts the old `current_snapshot` value into `previous_snapshot`, (3) puts the new bytes into `current_snapshot`, (4) puts the new `schema_version` — all inside that single transaction.

**Rationale**: IndexedDB transactions are atomic: they either fully commit or fully roll back. Doing the rotate-then-replace inside one transaction gives a **stronger** guarantee than two independent sequential writes would: a crash or tab kill mid-save cannot leave `previous_snapshot` "written" but `current_snapshot` "half-written" — the store simply keeps whatever it last fully committed. This directly satisfies spec Edge Case "a torn write to the latest snapshot MUST NOT damage the previous one" for free, without hand-rolled two-phase-commit logic (Constitution III: don't build machinery the platform already gives you; Constitution I: correctness under any interleaving, including a crash mid-write).

**Consequence for the corruption story**: because the transaction is atomic, "the latest snapshot is corrupted" (spec's deliberate test, and FR-010/FR-012) is a **content-level** problem — bad/incompatible bytes, not a torn write — so the fallback path exists to guard against a bad *value* the store faithfully persisted, not against partial writes. The deliberate-corruption test (quickstart.md) reflects this: it edits the stored bytes directly, since inducing a genuine torn IndexedDB write is not practical to trigger on demand.

**Alternatives considered**: Two separate `put()` calls with no shared transaction — rejected, reopens exactly the torn-write risk the spec's edge case calls out. A write-ahead journal / incremental op log — rejected outright by the Technical Definition ("Do not add incremental persistence logs") and by Constitution III (more moving parts than the problem needs).

## Decision: Write-through persistence with IndexedDB serialization and `file://` fallback

**Decision (supersedes debounce-only scheduling)**: Persist immediately after every successful local command and remote import. IndexedDB writes start their transaction promptly and serialize concurrent saves (latest snapshot wins). When IndexedDB probing fails — common under `file://` — fall back to pathname-scoped `localStorage` with base64 snapshot fields in one JSON `setItem` (synchronous before the event handler returns).

**Rationale**: Debounce-plus-`pagehide`/`spawn_local` lost data on fast reload and masked silent `open()` failures. Write-through plus visible `#storageStatus` matches offline-first expectations for a standalone HTML file opened directly. HTTP serving remains a harness option, not a runtime requirement.

**Alternatives considered**: Keep debounce-only IndexedDB — rejected after reload data loss on `file://`. Require HTTP for all use — rejected; desktop Chromium/Firefox normal profiles support durable direct-file open with fallback.

## Decision: Debounce interval — short, fixed, unmeasured default (historical)

**Decision**: Coalesce rapid successive local mutations into one snapshot save after a short fixed idle debounce (on the order of a few hundred milliseconds), implemented with `window.setTimeout`/`clearTimeout` the same way the rest of the shell talks to the DOM/browser APIs. In addition, force an immediate (non-debounced) flush of any pending save on `visibilitychange` (state `hidden`) and `pagehide`, so a user closing the tab shortly after an edit does not have to wait out the full debounce window.

**Status**: Superseded by write-through persistence above. Retained here for traceability of the original M2 design.

**Rationale**: The Technical Definition asks for "a short debounce" without a number, and no measured workload exists yet to justify a specific value (Constitution IV: performance/timing claims need evidence; absent that, pick the simplest defensible default and say so, rather than inventing false precision). A short, fixed value bounds the "changes made moments before closing" risk window called out in spec SC-001 and its edge case, while avoiding an IndexedDB write on every keystroke. `visibilitychange`/`pagehide` flushing is the standard browser pattern for "save before the user might leave," and is additive — it does not change the debounce value, it just shortens the exposure window for the common "user closes right after editing" path.

**Known limitation, recorded rather than engineered around**: no web app can guarantee a write completes before an OS-level force-quit or power loss; `visibilitychange`/`pagehide` cover the ordinary "user closes the browser" path the spec's completion demo exercises, not every conceivable abrupt termination. Building further guarantees (e.g. `sendBeacon`-style tricks) is not justified without a concrete failure this milestone's demo actually hits (Constitution III).

**Alternatives considered**: Save on every mutation (no debounce) — rejected, turns rapid edits (e.g. typing) into an IndexedDB write per keystroke for no correctness benefit given the flush-on-hide safety net. A long debounce (multi-second) — rejected, widens the data-loss window against SC-001 without a corresponding benefit.

## Decision: Never call `LoroDoc::set_peer_id`; always import into a fresh document

**Decision**: Loading a persisted snapshot follows exactly the same shape as Milestone 1's `CrdtDoc::from_embedded_snapshot`: construct a new `LoroDoc` (which Loro assigns a fresh random `PeerID` to automatically) and `import()` the snapshot bytes into it. No code path ever calls `set_peer_id` to force a previously-used identity.

**Rationale — sourced from Loro's own documentation** (fetched via context7, `/loro-dev/loro`): a new `LoroDoc` gets a random `PeerID` by default (`DocState::new_arc` seeds it from `DefaultRandom.next_u64()`), and Loro's own doc comment on `set_peer_id` warns: *"Never reuse the same PeerID across concurrent writers... Prefer the default random PeerID per process/session."* The Technical Definition's "Do not reuse PeerIDs across sessions" is exactly this guidance. Because a snapshot already carries every prior op tagged with whatever `PeerID` produced it, importing it into a fresh doc loses nothing — only *future* local edits in the new session need their own distinct, never-reused `PeerID`, which the default already provides. No new code is needed beyond "don't call the one function that would break this."

**Alternatives considered**: Persist the last-used `PeerID` and restore it via `set_peer_id` on reload, to give "this device" a stable identity — rejected on Loro's own explicit warning: if a prior session's snapshot was ever exchanged with a peer before this device's storage was reloaded (e.g. a torn shutdown right after a sync), reusing that same `PeerID` for new local edits risks colliding OpIDs with ops already seen by the peer, which Loro documents as able to corrupt the document. The default random-per-session behavior has no such risk and needs no extra code.

## Decision: `device_label` is a local nickname for the paired device, never transmitted

**Decision**: `device_label` is a single, user-editable string persisted in `LocalStore`, defaulting to a generic placeholder (e.g. "Paired device") until the user names it. It is shown next to the connection-state indicator whenever a peer session exists (from `Pairing` through `Synced`). It is never included in a pairing payload (offer/answer JSON) and never sent over the DataChannel.

**Rationale**: The Technical Definition's persisted-fields list names one `device_label` (not a per-peer map), and its last constraint is explicit: "Keep all state local except CRDT task state transferred through peer channels." Milestone 1 already scopes `shell::peer` to a single active session at a time ("multi-peer is later"), so one local nickname is exactly enough to answer spec FR-007 ("identify... with a human-readable local name") without building a multi-peer contacts registry this milestone does not need (Constitution III/FA-9: don't build for a requirement — tracking many simultaneously named peers — that isn't in scope yet). Spec FR-008 already requires that naming not be required to sync between peers; keeping it wire-silent satisfies that by construction rather than by convention.

**Alternatives considered**: Exchange `device_label` at pairing time so each side sees the other's self-chosen name — rejected: it would cross the peer channel, contradicting the Technical Definition's "keep all state local" line, and it is not needed for a two-peer scenario where "the peer I'm paired with" is unambiguous without an exchanged identity. A per-peer-ID map of remembered nicknames — rejected as speculative multi-peer generality (Constitution III), not required by this milestone's completion criteria.

## Decision: Recovery selection is a pure, natively-testable function

**Decision**: `shell::store::select_recovery(current: Option<&[u8]>, previous: Option<&[u8]>) -> RecoveryOutcome` tries to construct a `CrdtDoc` from `current` first, then `previous`, and returns which one worked (or that neither did, or that neither existed). This function has no `#[cfg(target_arch = "wasm32")]` gate and no I/O — it is exercised by native `cargo test` with deliberately-corrupted byte slices, exactly like `crates/shell/tests/convergence.rs` already exercises `shell::crdt` natively.

**Rationale**: `shell::crdt::CrdtDoc` is already portable (no wasm gate); only `peer.rs`/`ui.rs` are wasm32-gated because they touch real browser APIs. Splitting "which snapshot is valid" (deterministic, byte-in/outcome-out) from "how bytes get in and out of IndexedDB" (real effectful I/O) follows that exact precedent and satisfies Constitution VIII/FA-2: the decision that matters for correctness is testable without a browser, IndexedDB, or a mock of either.

**Alternatives considered**: Testing recovery only through manual browser DevTools corruption (per quickstart.md) — kept as the end-to-end demo proof for spec SC-006, but not relied on as the only test, since it cannot run in `cargo test` and would leave the actual decision logic unverified by anything faster than a manual walkthrough.
