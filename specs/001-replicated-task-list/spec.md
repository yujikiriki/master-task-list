# Feature Specification: Direct Replicated Task List

**Feature Branch**: `001-replicated-task-list`

**Created**: 2026-08-13

**Status**: Draft

**Input**: PRD §§1–3 (Product Summary, Intent, Principles) and Milestone 1 / Release 0.1 functional definition

## User Scenarios & Testing *(mandatory)*

### User Story 1 - Work the list alone on one device (Priority: P1)

A person opens the Master Task List on a single device and uses it as a personal portfolio and task system: they see the full initial list, add and edit tasks, complete and restore tasks, reorder them, move them among existing commitment buckets / years / topics, search and filter, navigate by bucket and topic, and see total, done, outstanding, and completion metrics. Completing a task does not strip its classification; “done” is simply completed work.

**Why this priority**: Proves local usefulness. Sync is worthless if the list is not usable alone.

**Independent Test**: Open the release on one device with no other device involved; perform add, edit, complete, restore, reorder, reclassify, search, filter, and navigate; confirm metrics and groupings match the list.

**Acceptance Scenarios**:

1. **Given** the release is opened, **When** the user views the list, **Then** the full initial Master Task List portfolio is visible with its established sections and navigation.
2. **Given** the list is visible, **When** the user adds a task into an existing bucket (and optional year/topic), **Then** the task appears in the correct place in order and metrics update.
3. **Given** an existing task, **When** the user edits its text, **Then** the new text is shown and the task keeps its identity and classification.
4. **Given** an incomplete task, **When** the user marks it complete, **Then** it counts as done while retaining bucket/year/topic; **When** they restore it, **Then** it is outstanding again with the same classification.
5. **Given** several tasks, **When** the user reorders one or moves it between existing bucket/year/topic destinations, **Then** both peers’ mental model of order and classification is reflected on screen (single device: the one view updates accordingly).
6. **Given** a populated list, **When** the user searches or filters by bucket or year, or navigates by bucket/topic, **Then** the visible set matches the filter/navigation without destroying stored tasks.

---

### User Story 2 - Pair two LAN devices and share live changes (Priority: P1)

The same person (or two people helping) opens the same release on a laptop and on another device on the local network (e.g. Android). They exchange manual pairing payloads (offer, then answer — SDP under the hood), confirm a direct link, and then edit on either side. Changes appear on the other device without reload. No Internet service and no application server take part.

**Why this priority**: This is the product thesis for Release 0.1 — direct device-to-device convergence.

**Independent Test**: Run the Milestone 1 demonstration script end-to-end on laptop + LAN device with network services disabled for the app (no server, no cloud).

**Acceptance Scenarios**:

1. **Given** the release open on laptop and on a second LAN device, **When** they complete offer → transfer → answer → transfer, **Then** both confirm a direct peer link.
2. **Given** a live link, **When** one device renames a task, completes another, adds a task, reorders, or reclassifies, **Then** the other device shows the same outcomes without a page reload.
3. **Given** both devices connected, **When** either peer performs any lasting task mutation listed for this release, **Then** that mutation becomes part of the shared document both hold — not something that exists only in one device’s screen.

---

### User Story 3 - Disconnect, diverge, reconnect, and converge again (Priority: P1)

After pairing and syncing, the users disconnect. Each device continues to work offline on its local replica. They reconnect with pairing again and both replicas converge to one consistent list reflecting both sides’ changes.

**Why this priority**: Required completion criterion for Release 0.1; proves no device is master and offline work is first-class.

**Independent Test**: Steps 14–17 of the Milestone 1 demonstration (disconnect, independent edits, reconnect, confirm convergence).

**Acceptance Scenarios**:

1. **Given** two previously synced peers, **When** they disconnect, **Then** each remains fully usable for viewing and editing the local list.
2. **Given** disconnected peers, **When** each makes different lasting changes, **Then** each local view reflects only its own new changes until reconnect.
3. **Given** divergent local changes, **When** they pair and link again, **Then** both replicas converge to one shared result without requiring a server or Internet path.

---

### User Story 4 - Session-local offline use and one-file release (Priority: P2)

Opening the app does not depend on network connectivity. The user can work alone offline for the current session. Cross-refresh / cross-restart durability is **out of scope for Milestone 1** (no local durable store yet; refresh reloads the embedded seed). The experience preserves the established Master Task List visual character (editorial/academic restraint, typography contrast, quiet chrome, print-friendly layout, minimal motion) without requiring the old markup. The release is something they can carry as one self-contained file.

**Why this priority**: Product intent for offline-first and distributable personal tooling; full durable local persistence is a later milestone.

**Independent Test**: Open the file with network blocked; confirm list use; visual review against the stated character; confirm distribution is a single openable file; confirm refresh restores seed (M1 accepted limitation).

**Acceptance Scenarios**:

1. **Given** no network, **When** the user opens the release, **Then** they can view and edit the local list without errors that demand connectivity.
2. **Given** the running UI, **When** reviewed against the visual principles, **Then** it matches restrained editorial character (serif primary type, sans utility labels, light ground, thin borders, square controls, sticky toolbar, responsive nav, strong print behavior, minimal motion) without decorative gradients or icon clutter.
3. **Given** a built release, **When** the user receives the artifact, **Then** it is one self-contained HTML file they can open in a browser on each device.
4. **Given** in-session edits, **When** the user refreshes the page in Milestone 1, **Then** the list returns to the embedded seed (session-local only; durable store deferred).

---

### Edge Cases

- Pairing codes transferred incorrectly or incompletely → clear failure to link; local lists remain usable; no partial “ghost” sync.
- Off-LAN or networks that cannot form a direct link → pairing fails visibly; no fallback through Internet relays or servers.
- Concurrent edits on different tasks while connected → both sides converge.
- Concurrent edits on the same task text while connected → both sides converge via Loro scalar last-write-wins; no character-level text merge in M1.
- Empty or whitespace-only new task text → rejected; list unchanged.
- Filter/search active while peer updates arrive → local search/filter/navigation focus (`ViewParams`) MUST be preserved; visible set stays consistent with those filters; underlying list still converges.
- Completing then restoring → classification unchanged throughout.
- Reclassify only among **existing** bucket/year/topic destinations in this release (creating new topics may be out of Milestone 1 scope unless already present in the initial list).

## Requirements *(mandatory)*

### Functional Requirements

- **FR-001**: Users MUST be able to open the Release 0.1 artifact in a standard browser on a laptop and on another local-network device without installing a separate native app store package.
- **FR-002**: The release MUST be distributable as a single self-contained HTML file.
- **FR-003**: Users MUST be able to view the full initial Master Task List portfolio when the release opens.
- **FR-004**: Users MUST be able to add tasks, edit task text, complete tasks, restore completed tasks, and reorder tasks.
- **FR-005**: Users MUST be able to move tasks among existing commitment buckets, years, and topics present in the product taxonomy/initial list.
- **FR-006**: Commitment buckets MUST include: Immediate Financial, Active Projects, Committed Next, Experiments, Someday / Maybe. Done MUST NOT be a bucket; done MUST mean completed equals true.
- **FR-007**: Completing a task MUST NOT destroy its bucket, year, or topic classification.
- **FR-008**: Users MUST be able to search tasks, filter by bucket, filter by year, and navigate by bucket/topic.
- **FR-009**: Users MUST see summary metrics for total, done, outstanding, and completion.
- **FR-010**: Users MUST establish a direct peer link using manually exchanged pairing payloads (offer and answer) with no application server and no Internet sync service participating.
- **FR-011**: While linked, a lasting task change on one peer MUST appear on the other without reload.
- **FR-012**: Every lasting task mutation (create, text change, complete, restore, reorder, classification change) MUST become part of the shared document both replicas hold — the screen MUST display that document, not a separate lasting list invented only in the page layout.
- **FR-013**: After disconnect, each device MUST remain fully usable offline for local viewing and editing.
- **FR-014**: After independent offline edits, reconnecting peers MUST converge again to one consistent shared document.
- **FR-015**: Opening and using the list on one device MUST NOT require network connectivity. Milestone 1 MUST treat task state as session-local: refresh MAY reload the embedded seed (durable local persistence is out of scope for M1).
- **FR-016**: The UI MUST preserve the established Master Task List visual character described in Product Principles (editorial restraint, typography, color, borders, controls, spacing, sticky toolbar, responsive navigation, print behavior, minimal motion).
- **FR-017**: The product MUST NOT require user accounts, cloud accounts, a sync/signaling server, or Internet participation for Milestone 1 success.

### Key Entities

- **Task**: An item with text, completion flag, commitment bucket, optional year, optional topic, opaque **metadata** (preserved, not user-edited in M1), and a place in a single global order.
- **Commitment bucket**: One of the five fixed portfolio categories; not used for Done.
- **Topic / year**: Classification dimensions used for grouping and navigation; Milestone 1 moves among existing destinations.
- **Task document**: The complete local replica of all lasting task state; peers converge this document when linked.
- **Pairing payload**: Manually transferred offer and answer text that establishes the direct link (SDP encoded; users need not know the encoding).
- **Local UI preferences**: Search text, active filters, and navigation focus that affect what is shown without becoming shared document state; MUST survive remote updates in M1.

## Success Criteria *(mandatory)*

### Measurable Outcomes

- **SC-001**: A reviewer can complete the full Milestone 1 demonstration (open on laptop and Android, pair with manual codes, mutually edit, confirm live convergence, disconnect, diverge, reconnect, confirm convergence again) in one session without any Internet or server participation.
- **SC-002**: On a single device with network disabled, a user can add, complete, restore, reorder, reclassify (among existing destinations), search, and filter within 3 minutes of opening the release.
- **SC-003**: While two peers are linked on a LAN, a lasting edit on one device becomes visible on the other promptly and without reload under normal local-network conditions (no hard latency SLA in M1).
- **SC-004**: After disconnect–diverge–reconnect, both devices show the same task texts, completion flags, order, and classifications for the demo workload (no permanent split brain).
- **SC-005**: Completion metrics (total, done, outstanding, completion) match a manual count of the visible document after each demo step.
- **SC-006**: Release distribution is exactly one HTML file that opens the working application on both demo devices.
- **SC-007**: Visual review confirms the listed character traits (restrained editorial look, serif/sans roles, light ground, thin borders, square controls, sticky toolbar, responsive nav, print-friendly, minimal motion) without relying on the legacy DOM.

## Assumptions

- Milestone 1 / Release 0.1 is the scope of this specification; later milestones (IndexedDB durability, JSON backup, history/undo, multi-peer hardening, QR pairing) are out of scope except where Product Principles already constrain this release (offline-first session use, no server, visual character, one artifact).
- The “full initial Master Task List” is built from the checked-in portfolio export `master-task-portfolio-state-2026-08-13T19-56-50-131Z.json`, converted into one canonical embedded Loro snapshot for the release. Export “Done” grouping maps to `completed = true` while preserving classification (Done is not a bucket in the product model).
- “Existing bucket/year/topic destinations” means destinations present in that seed/taxonomy; creating brand-new topics may wait for a later milestone unless the seed already contains them.
- Pairing payloads are copied by the user through any out-of-band channel they choose (message, QR later, etc.); Milestone 1 requires manual transfer to work even if QR is absent.
- LAN means devices that can form a direct browser-to-browser link without relay servers; failure off-LAN is expected and acceptable.
- Local UI filter/search/navigation focus is not required to sync between peers in this release.
- Prior architecture/plan artifacts in this feature folder remain implementation guidance; this spec is the stakeholder source of truth for *what* Release 0.1 must prove.
