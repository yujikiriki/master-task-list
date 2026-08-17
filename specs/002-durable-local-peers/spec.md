# Feature Specification: Durable Local-First Peers

**Feature Branch**: `002-durable-local-peers`

**Created**: 2026-08-14

**Status**: Complete

**Closed**: 2026-08-16

**Input**: Milestone 2 / Release 0.2 functional definition — "The task list becomes safe to use every day."

## User Scenarios & Testing *(mandatory)*

### User Story 1 - Close the browser and get everything back (Priority: P1)

A person uses the task list on one device, closes the browser (or the tab, or the whole machine), and comes back later — minutes or days afterward. When they reopen the release, their most recent task state is exactly as they left it, with no peer needing to be online and no manual "restore" step.

**Why this priority**: This is the headline promise of the milestone — "safe to use every day." Without durable local recovery, every other capability in this release is moot.

**Independent Test**: On a single device with no peer ever connected, add/edit/complete/reorder/reclassify tasks, close the browser entirely, reopen the release, and confirm the exact same task state is shown.

**Acceptance Scenarios**:

1. **Given** a device with existing task state, **When** the user closes the browser and reopens the release later, **Then** the task list reflects the state as of the last lasting change, not an older embedded seed.
2. **Given** the user made several changes just before closing, **When** they reopen, **Then** none of those changes are missing.
3. **Given** no other peer has ever been online, **When** the user reopens the release, **Then** recovery still succeeds using only local state.

---

### User Story 2 - Work fully offline, indefinitely, without any peer (Priority: P1)

A person uses the task list entirely on one device, with no other device ever pairing or being online. They can add, edit, complete, restore, reorder, and reclassify tasks across any number of sessions, and nothing in the product ever asks them to bring another device online.

**Why this priority**: "The user does not have to keep any machine running for another machine to remain usable" is an explicit completion condition — single-device use must never be gated on peer presence.

**Independent Test**: Run the full local task-management flow (from User Story 1 of Milestone 1) across multiple close/reopen cycles, on a device that has never paired with another, and confirm nothing degrades or blocks.

**Acceptance Scenarios**:

1. **Given** a device that has never connected to a peer, **When** the user performs any lasting task mutation, **Then** it is saved durably and available after reopening.
2. **Given** a device with no peer currently online, **When** the user opens the release, **Then** the application loads and is fully editable without waiting for, or erroring on, a peer connection.

---

### User Story 3 - Diverge offline across restarts, then reconnect and converge (Priority: P1)

Two people (or one person with two devices) synchronize a laptop and an Android device, then both close their browsers completely. Later, each reopens independently and keeps working offline, making different changes. When they eventually reconnect, both devices converge to one consistent shared task list reflecting everyone's changes — this time proven across full application restarts, not just a same-session disconnect.

**Why this priority**: This is the release's primary completion scenario (steps 1–7 of the Milestone 2 demonstration) and the reason durability matters for a peer product: offline work must survive being closed, not just backgrounded.

**Independent Test**: Run the full Milestone 2 demonstration script: pair and sync two devices, close both, reopen both independently, make different offline edits on each, reconnect, and confirm convergence.

**Acceptance Scenarios**:

1. **Given** two previously synced devices, **When** both are closed and later reopened independently, **Then** each recovers its own last synced-plus-offline-edited state without needing the other device present.
2. **Given** both devices are reopened and have each made different offline changes, **When** they reconnect, **Then** both converge to a single shared task list reflecting both sides' changes.
3. **Given** convergence has completed, **When** the user inspects task texts, completion flags, order, and classification on both devices, **Then** they match.

---

### User Story 4 - See who else is connected (Priority: P2)

While using the task list, a user can see whether a peer link is currently connected, connecting, or disconnected, and can tell one connected peer session apart from another using a human-readable local name rather than a technical identifier.

**Why this priority**: Once state survives restarts and links come and go, users need enough visibility to trust what they're looking at — is this device really talking to the other one right now, and which "other one" is it.

**Independent Test**: Pair two devices, observe the connection state indicator change through connecting → connected, disconnect one device, observe the state change, and confirm each session is shown with a human-readable name rather than a raw connection identifier.

**Acceptance Scenarios**:

1. **Given** a peer link is being established, **When** the user looks at the connection indicator, **Then** it reflects the current state (e.g., connecting, connected, disconnected) rather than staying static.
2. **Given** a connected peer session, **When** the user views it, **Then** it is identified by a human-readable local name rather than only a session/connection ID.
3. **Given** a peer disconnects, **When** the user looks at the indicator, **Then** it reflects the disconnected state without requiring a page reload.

---

### User Story 5 - Recover automatically from a corrupted save (Priority: P2)

The application's latest local save becomes corrupted (for example, through an interrupted write). Rather than losing all local task history or failing to load, the application detects the corruption and falls back to the previous local snapshot, so the user loses at most the most recent unsaved increment of work instead of everything.

**Why this priority**: This is the release's explicit safety-net proof (steps 8–9 of the Milestone 2 demonstration) — durability is only trustworthy if it survives its own failure mode.

**Independent Test**: Deliberately corrupt the latest local save in a test, reopen the release, and confirm the application falls back to the previous local snapshot and loads a usable task list instead of failing or showing an empty state.

**Acceptance Scenarios**:

1. **Given** the latest local save is corrupted, **When** the user reopens the release, **Then** the application detects the corruption and does not crash or silently present an empty list as if it were valid data.
2. **Given** corruption was detected, **When** the application recovers, **Then** it loads the previous local snapshot's task state.
3. **Given** a successful fallback occurred, **When** the user views the application, **Then** they are clearly informed that recovery fell back to an earlier snapshot, so they know very recent changes may be missing.

---

### Edge Cases

- What happens when both the latest **and** the previous local snapshot are corrupted or missing? → The application MUST clearly indicate that no local state could be recovered rather than silently starting from an empty list as if it were the user's real data.
- What happens if a device is closed (or crashes, or loses power) mid-write? → The previous snapshot MUST remain intact and usable as a fallback; a torn write to the latest snapshot MUST NOT damage the previous one.
- What happens when a peer that was previously connected is no longer reachable (network dropped, device closed) without an orderly disconnect? → The connection indicator MUST eventually reflect a disconnected/lost state rather than showing "connected" indefinitely.
- What happens when two previously-diverged devices reconnect and both changed the same task's text while apart? → Both sides converge using the existing scalar last-write-wins merge behavior established in Milestone 1; no new text-merge behavior is introduced in this release.
- What happens when a user closes the browser before a lasting change has finished being durably saved? → The application MUST NOT report success for a mutation that has not yet been safely persisted per Milestone 1's existing correctness expectations for lasting changes.

## Requirements *(mandatory)*

### Functional Requirements

- **FR-001**: The application MUST durably persist local task state after every lasting task mutation, surviving a full browser/application close and later reopen — not only a same-session refresh.
- **FR-002**: On reopening the release, the application MUST recover the most recent durably-saved local task state without requiring a peer to be online or any manual recovery action by the user.
- **FR-003**: Users MUST be able to add, edit, complete, restore, reorder, and reclassify tasks on a device that has never connected to any peer, with all such changes durably retained across close/reopen cycles.
- **FR-004**: A device MUST remain fully usable for local viewing and editing indefinitely while no peer is online or ever has been — no feature in this release MAY require another device to be running.
- **FR-005**: After two devices have synchronized, fully closed, and independently reopened, each device MUST recover its own last state locally, then MUST converge with the other device's independent offline changes into one consistent shared task list upon reconnecting, using the merge behavior already established in Milestone 1.
- **FR-006**: The application MUST display the current connection state (e.g., connecting, connected, disconnected) of each known peer session, updated as that state changes, without requiring a page reload.
- **FR-007**: The application MUST identify each connected (or previously connected) peer session to the local user with a human-readable local name rather than only a technical/session identifier.
- **FR-008**: Peer session names are local to the viewing device: assigning or changing a peer's display name on one device MUST NOT be required to be visible to, or synchronized with, the other peer.
- **FR-009**: The application MUST retain at least two generations of local snapshot (the latest, and the previous one) so that a corrupted or unreadable latest snapshot does not destroy the ability to recover a recent, valid prior state.
- **FR-010**: On startup, the application MUST detect whether the latest local snapshot is corrupted or unreadable and, if so, MUST automatically fall back to loading the previous local snapshot instead of failing to load or presenting an empty list as if it were valid data.
- **FR-011**: When the application has fallen back to a previous snapshot, it MUST clearly inform the user that recovery used an earlier snapshot and that the most recent changes may be missing.
- **FR-012**: If both the latest and previous local snapshots are corrupted, unreadable, or absent, the application MUST clearly indicate that no local state could be recovered, rather than silently presenting an empty list as the user's real data.
- **FR-013**: This release MUST NOT introduce any dependency on a user account, cloud account, sync/signaling server, or Internet participation for any capability described in this specification, consistent with Milestone 1.

### Key Entities

- **Local Snapshot**: A durably persisted, on-device representation of the task document at a point in time. The application retains at least the two most recent generations (latest and previous) to support fallback recovery.
- **Peer Session**: A current or previously-established connection to another device's replica, tracked locally with a connection state (e.g., connecting, connected, disconnected) and a human-readable local name assigned on the viewing device.
- **Task Document**: The complete shared replica of all lasting task state (as defined in Milestone 1); this release adds durable cross-restart persistence and recovery of that document, without changing its merge semantics.

## Success Criteria *(mandatory)*

### Measurable Outcomes

- **SC-001**: After closing and reopening the application on a single device with no peer involved, 100% of the task state present immediately before closing (including edits made moments before) is present after reopening.
- **SC-002**: A user can perform the full local task-management flow (add, edit, complete, restore, reorder, reclassify) on a device that has never paired with a peer, across at least three separate close/reopen cycles, with no loss of prior state and no feature blocked by peer absence.
- **SC-003**: A reviewer can complete the full Milestone 2 demonstration — sync two devices, close both, reopen both independently, make different offline edits, reconnect, and confirm convergence — in one session, with both devices showing identical task texts, completion flags, order, and classifications afterward.
- **SC-004**: A change in peer connection state (connecting, connected, disconnected) is reflected in the UI without a page reload and without the user needing to guess whether the displayed state is current.
- **SC-005**: When one or more peer sessions are visible, a user can correctly identify which physical device or session each one refers to using only the displayed human-readable names, without consulting technical identifiers.
- **SC-006**: When the latest local snapshot is deliberately corrupted in a test, reopening the application successfully recovers a usable task list from the previous snapshot instead of failing to load or showing an empty list, in 100% of test runs.
- **SC-007**: In every fallback-recovery case, the user is shown a clear indication that recovery occurred from an earlier snapshot.

## Assumptions

- This release builds on Milestone 1's existing peer-sync and CRDT convergence behavior (Loro, scalar last-write-wins for concurrent same-field edits); no new merge semantics are introduced. "Converge" in this spec means that same proven behavior, now exercised across full application restarts rather than only same-session disconnects.
- Durable local saves happen automatically after lasting mutations (or at a short interval), with no explicit user-facing "save" action, consistent with the product being "safe to use every day" without extra steps.
- The corruption used in the acceptance test (steps 8–9 of the Milestone 2 demonstration) is deliberately induced by the test itself to exercise the fallback path; how the test induces it is a testing concern, not a product requirement.
- Peer human-readable names are assigned and/or edited locally per device and are not required to be globally unique or synchronized between peers; their sole purpose is to help the local user tell sessions apart.
- The release's completion criteria remain scoped to a two-device (laptop + Android) LAN demonstration, consistent with Milestone 1. Nothing in this spec precludes tracking or naming more than two peer sessions, but supporting an arbitrary number of simultaneous peers is not a completion requirement for this release.
- No account, cloud, or server dependency is introduced by this release; the no-server, no-Internet-sync constraint from Milestone 1 continues to apply.
- Prior architecture/plan artifacts from Milestone 1 remain implementation guidance this release builds durability on top of; this spec defines *what* Release 0.2 must prove, not how it is implemented.
