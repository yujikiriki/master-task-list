# Feature Specification: Classification and Easy Pairing

**Feature Branch**: `003-classification-easy-pairing`

**Created**: 2026-08-17

**Status**: Complete

**Closed**: 2026-08-17

**Input**: User description: "Milestone 3 / Release 0.3 functional definition — The product becomes easier to organize and easier to connect. Users can change a task's bucket, year, and topic; create and rename topics; see navigation and filters update from current data; pair devices through QR when browser capabilities permit; fall back to copy/paste pairing at all times; and see a short list of currently connected peers. Classification changes synchronize like any other task mutation. Done remains a derived view."

## User Scenarios & Testing *(mandatory)*

### User Story 1 - Organize the list with a living taxonomy (Priority: P1)

A person using the task list on one device can put work where it belongs. They change a task's commitment bucket, year, or topic; create a new topic as a named destination; and rename an existing topic. Navigation and filter choices update from the list as it actually is now — a newly created topic appears as a place to go and a value to filter by, and a renamed topic shows the new name everywhere it is used. Completing a task still does not strip its classification; Done remains a view of completed work, not a bucket.

**Why this priority**: "Easier to organize" is half of this release's promise. Milestone 1 already lets people move tasks among destinations that already exist. This story is what makes the taxonomy itself editable, so the list can grow with the person's work instead of being stuck on the seed's topics.

**Independent Test**: On a single device with no peer involved, create a topic, rename a topic, move tasks among buckets/years/topics (including the new topic), and confirm navigation and filter values reflect the current list. Confirm Done still shows completed tasks without changing their bucket/year/topic.

**Acceptance Scenarios**:

1. **Given** the list is open, **When** the user creates a new topic, **Then** that topic exists as a named destination even before any task is assigned to it, and it appears in navigation and filter values.
2. **Given** an existing topic, **When** the user renames it, **Then** the new name is shown in navigation, filters, and on every task that uses that topic.
3. **Given** an existing task, **When** the user changes its bucket, year, or topic, **Then** the task appears under the new classification and keeps its identity, text, completion state, and order among peers of the global list.
4. **Given** a newly created topic, **When** the user moves a task into it, **Then** the task is classified under that topic and grouping/navigation show it there.
5. **Given** classification or topic changes, **When** the user inspects navigation and filter choices, **Then** those choices match the current document (including new topics and years now present on tasks) rather than a stale built-in list.
6. **Given** a task that is completed, **When** the user views Done, **Then** the task appears there because it is completed, while retaining its bucket, year, and topic.

---

### User Story 2 - Share new topics and moves with a connected peer (Priority: P1)

Two people (or one person with two devices) already share a list. One device creates a topic; the other receives it, moves tasks into it, and the first device receives those moves. Navigation and filter values update on both. Creating a topic, renaming a topic, and changing a task's bucket, year, or topic behave like any other lasting task change: they become part of the shared list, not a local-only screen trick.

**Why this priority**: This is the release's primary completion demonstration (steps 1–5). Organization is only useful in a peer product if both replicas see the same taxonomy and the same moves.

**Independent Test**: With two linked devices, create a topic on Peer A, confirm Peer B receives it, move tasks into that topic on Peer B, confirm Peer A receives the moves, and confirm navigation and filter values match on both.

**Acceptance Scenarios**:

1. **Given** two devices with a live peer link, **When** Peer A creates a topic, **Then** Peer B shows that topic in navigation and as a classification destination without a page reload.
2. **Given** Peer B has received the new topic, **When** Peer B moves one or more tasks into it, **Then** Peer A shows those tasks under that topic without a page reload.
3. **Given** either peer renames a topic or changes a task's bucket, year, or topic, **When** the other peer is linked, **Then** it shows the same classification outcome.
4. **Given** those shared changes, **When** a user inspects navigation and filter values on both devices, **Then** both show the same current destinations (topics present in the shared list, years present on tasks, and the established commitment buckets).
5. **Given** the devices later disconnect, work apart (including topic and classification changes), and reconnect, **When** they link again, **Then** both converge to one shared list: same-name topic creates are one topic; each task's classification converges last-write-wins per field.

---

### User Story 3 - Pair two compatible devices by scanning a code (Priority: P1)

A person wants to connect two devices with less typing. When at least one device can read a scannable code (typically a phone camera) and the other can display one (typically a laptop), they scan the offer. If the remaining device cannot scan the answer, they paste that one step. The link that results is the same kind of direct peer link already used in earlier releases: once connected, lasting changes still flow both ways.

**Why this priority**: "Easier to connect" is the other half of this release's promise. One camera is enough for the completion demonstration; copy/paste remains the fallback for any step that cannot be scanned.

**Independent Test**: Laptop displays an offer QR; phone scans it (no paste). Phone shows an answer QR. If the laptop can scan, scan the answer; otherwise paste the answer. Confirm a direct peer link and a lasting edit on one device appears on the other.

**Acceptance Scenarios**:

1. **Given** two devices on a local network, one of which can display a pairing code and one of which can read it, **When** they complete pairing by scanning the offer and scanning or pasting the answer as the cameras allow, **Then** a direct peer link is established.
2. **Given** that QR-established link (scan and/or paste of the same pairing codes), **When** either device makes a lasting task or classification change, **Then** the other device shows it without reload — the same shared-list behavior as copy/paste pairing.
3. **Given** a device that can display a pairing code but whose camera is unavailable, denied, or unable to read a code, **When** the user needs to finish pairing, **Then** they can complete the remaining step with copy/paste instead of being stuck.

---

### User Story 4 - Copy/paste pairing still works every time (Priority: P1)

A person can still connect devices by copying and pasting pairing codes, exactly as in earlier releases. This path is always available: it is not removed, hidden behind QR, or disabled when QR is present. People whose browsers cannot show or read a scannable code, or who prefer not to use a camera, can still pair.

**Why this priority**: Copy/paste pairing is an existing contract and an explicit completion condition. QR is a convenience around the same pairing exchange, not a replacement.

**Independent Test**: With QR available or not, complete the existing offer → transfer → answer → transfer flow using only copy/paste, and confirm a direct peer link and live shared changes.

**Acceptance Scenarios**:

1. **Given** the release open on two local-network devices, **When** they exchange pairing codes by copy/paste only, **Then** they establish a direct peer link as in earlier releases.
2. **Given** QR pairing is also offered on those devices, **When** the user chooses copy/paste instead, **Then** pairing still completes and is not blocked by the presence of QR.
3. **Given** a device that cannot display or read a scannable code, **When** the user opens pairing, **Then** copy/paste pairing is available without requiring camera permission.

---

### User Story 5 - See who is connected right now (Priority: P2)

While using the list, a person can see a short list of peers that are currently connected — enough to tell that a link is live and which session it is, using the human-readable local names already established in the prior release. The list is about *now*, not a history of every device that ever paired.

**Why this priority**: Easy pairing is easier to trust when the user can see that the other device is actually connected. Connection state and local names already exist; this story requires a short, currently-connected list as part of the easier-to-connect experience.

**Independent Test**: Pair two devices, confirm the other appears in the currently-connected list under its local name; disconnect, confirm it leaves that list.

**Acceptance Scenarios**:

1. **Given** a live peer link, **When** the user looks at the connected-peers list, **Then** the other session appears there, identified by its human-readable local name rather than only a technical identifier.
2. **Given** that peer disconnects, **When** the user looks at the list, **Then** that peer is no longer shown as currently connected, without a page reload.
3. **Given** no peers are connected, **When** the user looks at the list, **Then** it is empty or clearly shows that nobody is connected — it does not list disconnected or historical sessions as if they were live.

---

### Edge Cases

- What happens when the user tries to create a topic with an empty or whitespace-only name? → The create is rejected; the taxonomy is unchanged.
- What happens when the user creates a topic whose name already exists (same name as another topic, ignoring surrounding whitespace)? → The create is rejected with a clear indication that the name is already in use; the existing topic is unchanged.
- What happens when a rename would collide with another topic's name? → The rename is rejected; tasks and navigation keep the previous name.
- What happens when a topic is renamed while tasks already use it? → Those tasks follow the rename; they are not left pointing at a vanished name.
- What happens when Peer A and Peer B each create a topic with the same trimmed name while apart? → After reconnect, those creates are one topic, not two destinations with the same label.
- What happens when Peer A and Peer B rename the same topic to different names while apart? → After reconnect, both new names may exist as separate topics; each task's topic field converges last-write-wins. The old name is gone. Neither replica stays on a permanently unmerged document.
- What happens when a year that was not previously present is assigned to a task? → That year becomes part of the current filter values derived from the document. Creating empty year destinations with no tasks is not required.
- What happens when QR display or camera reading is unavailable, denied, or fails mid-flow? → The user can finish pairing with copy/paste using the same pairing codes; local lists remain usable; no partial "ghost" sync.
- What happens when a scanned or pasted pairing code is incomplete, expired, or from a different pairing attempt? → Pairing fails visibly; local lists remain usable; the user can start a fresh pairing.
- What happens when filter or navigation focus is on a topic that a peer has just renamed? → The user's current place in the list remains coherent (they are not dumped into an empty or unrelated view); labels update to the new name.
- What happens when a new topic arrives from a peer while local search/filter/navigation is active? → Local search/filter/navigation focus is preserved; the new topic becomes available as a destination; visible results stay consistent with the current filters.
- What happens if someone tries to treat Done as a bucket when reclassifying? → Done remains a derived view of completed tasks; users cannot move a task "into Done" as a classification destination, and completing a task does not clear its bucket, year, or topic.

## Requirements *(mandatory)*

### Functional Requirements

- **FR-001**: Users MUST be able to change a task's commitment bucket among the established portfolio buckets (Immediate Financial, Active Projects, Committed Next, Experiments, Someday / Maybe).
- **FR-002**: Users MUST be able to change a task's year. Assigning a year that was not previously present on any task MUST cause that year to appear in filter values derived from the current document.
- **FR-003**: Users MUST be able to change a task's topic, including moving a task into a topic created in this release.
- **FR-004**: Users MUST be able to create a named topic as a classification destination without first assigning a task to it.
- **FR-005**: Users MUST be able to rename an existing topic. After a successful rename, navigation, filters, and every task that uses that topic MUST show the new name.
- **FR-006**: Topic names MUST be unique among topics in the document, including after peers merge. Creating or renaming a topic to an empty name, or to a name already used by another topic on that device, MUST be rejected without changing the taxonomy. Two devices that create the same trimmed name while apart MUST converge to one topic, not two.
- **FR-007**: Navigation destinations MUST be derived from current document data (established buckets, topics now present in the taxonomy, and grouping that reflects current classifications), not from a stale copy of the seed's topics alone.
- **FR-008**: Filter values MUST be derived from current document data (buckets, years now present on tasks, and topics now present in the taxonomy).
- **FR-009**: Creating a topic, renaming a topic, and changing a task's bucket, year, or topic MUST be lasting mutations of the shared task document, and MUST synchronize to a linked peer like any other lasting task mutation (without a page reload).
- **FR-010**: Done MUST remain a derived view of tasks whose completion flag is true. Done MUST NOT be a commitment bucket. Completing or restoring a task MUST NOT destroy its bucket, year, or topic.
- **FR-011**: Users MUST be able to pair two devices by scanning a pairing code when at least one device can display a code and another can read it (typically laptop display + phone camera for the offer). Any step the remaining device cannot scan MUST still be completable by copy/paste of the same pairing code.
- **FR-012**: QR pairing MUST establish the same kind of direct peer link as copy/paste pairing: once linked, lasting mutations continue to appear on the other device without reload. QR MUST encode the same pairing exchange already used for copy/paste; it MUST NOT introduce a different connection model.
- **FR-013**: Copy/paste pairing MUST remain available at all times, including on devices where scannable-code display or camera reading is missing, denied, or unsuccessful, and including when QR pairing is also offered.
- **FR-014**: The application MUST show a short list of currently connected peers, identified by the human-readable local names already used for peer sessions. Disconnected or historical sessions MUST NOT appear in that list as if they were connected. The list MUST update as connections appear and disappear, without a page reload.
- **FR-015**: This release MUST NOT require a user account, cloud account, sync or signaling service, Internet relay, or automatic device discovery for any capability described here. Pairing remains an explicit user action.
- **FR-016**: Users MUST NOT need to create, rename, or delete commitment buckets in this release. The five established buckets remain the complete bucket set.
- **FR-017**: This release MUST NOT require deleting topics, creating a general-purpose tag system, or building a free-form ontology beyond buckets, years, and topics.

### Key Entities

- **Topic**: A named classification destination the user can create and rename. Topics exist independently of whether any task currently uses them. The trimmed name is the topic's identity: names are unique in the document, including after merge.
- **Commitment bucket**: One of the five fixed portfolio categories. Users assign tasks to these buckets; they do not create or rename buckets in this release. Done is not a bucket.
- **Year**: A classification value on a task. Years that appear on tasks become filter values derived from the current document.
- **Task**: An item with text, completion flag, bucket, optional year, optional topic, and a place in the global order. Classification fields are editable in this release and remain intact when the task is completed.
- **Task document**: The complete shared replica of lasting task state, including the editable topic taxonomy and each task's classification. Peers converge this document when linked.
- **Pairing code**: The offer or answer payload used to establish a direct peer link. Users may transfer it by copy/paste or, when capable, by showing and scanning a code that carries the same payload.
- **Currently connected peer**: A peer session whose link is live right now, shown in a short list under a human-readable local name.

## Success Criteria *(mandatory)*

### Measurable Outcomes

- **SC-001**: A reviewer can complete the classification demonstration in one session: Peer A creates a topic; Peer B receives it; Peer B moves tasks into that topic; Peer A receives the moves; navigation and filter values on both devices include the new topic and the moved tasks' classifications.
- **SC-002**: On a single device, a user can create a topic, rename a topic, and reclassify at least one task by bucket, year, and topic within 2 minutes of deciding to reorganize, with navigation and filters reflecting those changes without a reload.
- **SC-003**: After a successful topic rename, 100% of tasks that used that topic show the new name, and the old name no longer appears as a navigation or filter destination.
- **SC-004**: In one sitting, two devices complete pairing using a scanned offer (no paste of the offer) and an answer that is scanned if a camera is available or pasted if it is not, then confirm a lasting edit on one device appears on the other.
- **SC-005**: On any pair of devices that can already complete copy/paste pairing from earlier releases, that same copy/paste flow still establishes a direct link in this release, whether or not QR pairing is offered.
- **SC-006**: While at least one peer is linked, a user can correctly tell who is currently connected from the short connected-peers list using only displayed local names, and after disconnect the list no longer shows that peer as connected, without a reload.
- **SC-007**: Completing a task never causes its bucket, year, or topic to be lost; Done continues to match a manual count of completed tasks after classification and topic changes.

## Assumptions

- This release builds on Milestone 1's direct peer pairing and shared-document convergence, and on Milestone 2's durable local recovery, connection-state visibility, and human-readable local peer names. Concurrent edits to a task's bucket, year, or topic still converge last-write-wins per field. Topic identity is the trimmed name: concurrent creates of that name collapse to one topic; concurrent *renames* of one topic to two different names may yield two topics, with each task's topic field last-write-wins.
- QR pairing is complete with **one camera**. Typical demonstration: laptop displays the offer QR, phone scans it; the answer may be scanned if the laptop has a camera, otherwise pasted. Devices that cannot scan still pair with copy/paste for every step. Scan-only both ways is not required to ship this release.
- QR pairing is a convenience layer around the existing offer/answer pairing exchange. It does not add a meeting service, automatic discovery, or an Internet path for signaling or relaying.
- Local UI search/filter/navigation focus remains local to the device and is not required to sync between peers, consistent with Milestone 1. What *does* sync is the document data from which navigation destinations and filter *values* are derived.
- Years are classification values on tasks, not a separately created catalog like topics. Users are not required to create empty years. Filter values for years come from years actually present on tasks.
- Deleting a topic, merging two topics, creating or renaming buckets, and a generic tagging/ontology system are out of scope. Import/export, undo/history, and hardening for many simultaneous peers remain later milestones.
- The five commitment buckets remain those established in Milestone 1. This release does not add or remove buckets.
- "Short list" means the currently connected set for a personal-scale demonstration (two devices is sufficient to complete the release; showing more than two live connections is allowed but not required).
- Prior architecture and plan artifacts from earlier feature folders remain implementation guidance. This spec defines what Release 0.3 must prove, not how it is implemented.
- Analyze resolutions (2026-08-17): F1 = unique names as document identity (trimmed name is the topic key; rename retargets tasks); F2 = one camera is enough (scan offer, paste answer if needed); F3 = UI constructs `CreateTopic.id` from the trimmed name.
