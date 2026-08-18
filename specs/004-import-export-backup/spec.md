# Feature Specification: Import, Export, and Backup

**Feature Branch**: `004-import-export-backup`

**Created**: 2026-08-17

**Status**: Draft

**Input**: User description: "Milestone 4 / Release 0.4: Import, Export, and Backup — The task list becomes portable outside browser storage. Users can export human-readable JSON, import supported JSON, merge imported tasks, replace the current document after explicit confirmation, export a lossless `.loro` snapshot, restore from a `.loro` snapshot, create a portable backup before risky changes, and receive clear validation errors without damaging current state. The release is complete when: (1) JSON export reproduces visible task state; (2) JSON import into a clean replica reconstructs the portfolio; (3) Loro snapshot export/import reproduces the exact CRDT document; (4) invalid imports leave the active document unchanged; (5) Merge and Replace behave differently and predictably; (6) imported state synchronizes normally to connected peers."

## User Scenarios & Testing *(mandatory)*

### User Story 1 - Take a portable, human-readable copy of the portfolio (Priority: P1)

A person using the task list wants a copy of their work that lives outside the browser's private storage — a file they can read, keep, move to another machine, or archive. They export the current portfolio as a human-readable document. Opening that file, they can recognize each task by its text and see its completion state, commitment bucket, year, and topic, and the topics themselves. Exporting changes nothing about the live list.

**Why this priority**: Portability out of browser storage is the entire premise of this release, and export is the prerequisite for every other capability here (import, restore, and backup all start from an exported artifact). A readable export is also the first completion condition.

**Independent Test**: On a single device with a populated list, export the portfolio to a file, then read the file and confirm it contains every visible task with its text, completion, bucket, year, and topic, and the topic list — matching what is on screen. Confirm the live list and its stored state are unchanged after export.

**Acceptance Scenarios**:

1. **Given** a populated list, **When** the user exports human-readable JSON, **Then** they receive a file (saved outside browser storage) whose contents reproduce the visible task state: each task's text, completion, bucket, year, and topic, the topic taxonomy, and the order tasks appear in.
2. **Given** an export file, **When** a person opens it in an ordinary text/JSON viewer, **Then** they can read each task and understand its classification and completion without special tooling.
3. **Given** the user exports, **When** they return to the app, **Then** the current list, its topics, order, and stored state are exactly as they were before the export — export never mutates the document.
4. **Given** an empty list, **When** the user exports, **Then** they receive a valid, importable document that represents an empty portfolio rather than an error.

---

### User Story 2 - Import supported JSON, choosing Merge or Replace (Priority: P1)

A person has a supported JSON export (from this app, possibly on another device or from an archive). They import it and choose how it should land: **Merge** to add the imported tasks alongside what they already have, or **Replace** to swap their current list for the imported one. Merge keeps existing tasks and adds the imported ones; Replace discards the current tasks and only proceeds after the user explicitly confirms. Importing into a fresh, empty instance rebuilds the whole portfolio.

**Why this priority**: Import is what makes an export useful, and the Merge/Replace distinction is an explicit completion condition. Reconstructing a portfolio in a clean replica is the second completion condition.

**Independent Test**: Import a known-good JSON export into an empty instance and confirm the full portfolio is reconstructed. Then, with a non-empty list, import the same file once as Merge (existing tasks remain, imported tasks added) and once as Replace-with-confirmation (only imported tasks remain), and confirm the two outcomes differ as described.

**Acceptance Scenarios**:

1. **Given** a clean, empty instance and a supported JSON export, **When** the user imports it, **Then** the portfolio is reconstructed with every task's text, completion, bucket, year, topic, and order matching the source.
2. **Given** a non-empty list, **When** the user imports supported JSON as Merge, **Then** the existing tasks remain and the imported tasks are added; imported topics that share a trimmed name with existing topics collapse to one topic rather than creating duplicates.
3. **Given** a non-empty list, **When** the user chooses Replace, **Then** they are asked to explicitly confirm before their current tasks are discarded, and on confirmation the list becomes exactly the imported portfolio.
4. **Given** a Replace prompt, **When** the user cancels instead of confirming, **Then** nothing changes — the current list, topics, and order are untouched.
5. **Given** the same import file, **When** the user performs Merge on one occasion and Replace on another, **Then** the results are observably different and predictable: Merge preserves-and-adds; Replace substitutes.
6. **Given** a successful import (Merge or Replace), **When** the user reopens the app later, **Then** the imported result is still there — the import is a lasting change, not a temporary on-screen view.

---

### User Story 3 - Lossless snapshot export, restore, and pre-change backup (Priority: P1)

A person wants an exact, guaranteed-faithful copy of their document — not just the visible fields but the complete underlying state that keeps peers in sync. They export a lossless snapshot. Before doing something risky (a Replace, or restoring a different snapshot), they first save such a snapshot as a backup. If a change goes wrong, they restore the backup and are exactly where they were, including the ability to keep syncing with peers as before.

**Why this priority**: The lossless round-trip is the third completion condition, and a pre-change backup is the safety net that makes destructive operations (Replace, restore) acceptable to offer at all.

**Independent Test**: Export a lossless snapshot, restore it into a clean instance, and confirm the restored document reproduces the exact prior state — identical tasks, classifications, order, completion, and topics — and that a replica restored from it converges identically with a peer holding the original. Separately, take a backup, perform a Replace, then restore the backup and confirm the original state returns.

**Acceptance Scenarios**:

1. **Given** any document, **When** the user exports a lossless snapshot, **Then** they receive a portable snapshot file that captures the exact document, saved outside browser storage.
2. **Given** a lossless snapshot and a clean instance, **When** the user restores it, **Then** the restored document reproduces the exact original — same tasks, identities, classifications, order, completion, and topics.
3. **Given** a document that was in sync with a peer, **When** a replica is restored from that document's snapshot, **Then** it converges with the peer identically to the original, with no divergence introduced by the export/restore round-trip.
4. **Given** the user is about to Replace or restore, **When** they first create a portable backup, **Then** they hold a saved snapshot they can later restore to return to the pre-change state.
5. **Given** a saved backup, **When** the user restores it after an unwanted change, **Then** the document returns to exactly the backed-up state.
6. **Given** a restore would discard the current document, **When** the user initiates it, **Then** they are asked to explicitly confirm before the current state is replaced.

---

### User Story 4 - Invalid imports never damage the current document (Priority: P1)

A person tries to import something that is not usable — a missing or wrong file, corrupted data, a document of the wrong shape, or a snapshot from an unsupported version. Instead of a half-applied or corrupted list, they see a clear message that the import did not apply, and their current work is exactly as it was.

**Why this priority**: "Invalid imports leave the active document unchanged" is a completion condition and a correctness guarantee. Import is the one place external, untrusted data enters the system; getting failure behavior right is what makes the whole feature safe to use.

**Independent Test**: Attempt a range of bad imports (empty/missing input, malformed data, valid-JSON-but-wrong-shape, a value the model forbids such as an unknown bucket or empty task text, an unsupported format version, and a truncated snapshot). After each, confirm the task list, topics, order, and any active local filters/navigation are unchanged and that a clear validation message was shown.

**Acceptance Scenarios**:

1. **Given** any active document, **When** the user attempts to import malformed, empty, wrong-shape, or unsupported-version content, **Then** the import is rejected, the active document (tasks, topics, order) is left exactly unchanged, and the user sees a clear message that the import did not apply and why.
2. **Given** a partially valid import (some records acceptable, at least one invalid), **When** the user imports it, **Then** the import is rejected as a whole rather than applied in part — the operation is all-or-nothing.
3. **Given** a truncated or corrupted lossless snapshot, **When** the user attempts to restore it, **Then** the restore fails cleanly, the current document is unchanged, and the user is told the snapshot could not be read.
4. **Given** a rejected import, **When** the user looks at the app afterward, **Then** their place in the list — active search, filter, and navigation — is preserved, not reset or emptied.

---

### User Story 5 - Imported changes reach connected peers (Priority: P2)

A person who is linked to another device imports (Merge or Replace) or restores a snapshot. The resulting task state is not a local-only screen change: it becomes part of the shared document and appears on the connected peer, the same way ordinary edits do.

**Why this priority**: "Imported state synchronizes normally to connected peers" is a completion condition. It rides on the existing sync behavior once import produces lasting mutations, so it is sequenced after the core import/export slices.

**Independent Test**: With two linked devices, import a supported JSON file on one device and confirm the imported tasks appear on the other without a page reload; repeat for a restore.

**Acceptance Scenarios**:

1. **Given** two devices with a live peer link, **When** one device successfully imports supported JSON (Merge), **Then** the imported tasks appear on the other device without a page reload, consistent with normal task sync.
2. **Given** a live peer link, **When** one device restores a snapshot or performs a confirmed Replace, **Then** the resulting state becomes a lasting change to the shared document rather than a local-only view.
3. **Given** a rejected (invalid) import, **When** the user is linked to a peer, **Then** nothing is sent to the peer — a failed import produces no shared change.

---

### Edge Cases

- What happens when the user exports an empty list? → A valid, importable document representing an empty portfolio; not an error.
- What happens when the imported file is valid JSON but not a supported task document (wrong shape or missing required fields)? → Rejected; current document unchanged; clear message.
- What happens when an imported document declares an unsupported or unrecognized format/version? → Rejected with a clear message rather than partially or wrongly applied.
- What happens when a hand-edited export contains a value the model forbids (unknown bucket, empty task text, duplicate topic name)? → The import is rejected as a whole (atomic); nothing changes.
- What happens when a lossless snapshot is truncated or corrupted? → Restore fails cleanly; current document unchanged; clear message.
- What happens when the user cancels a Replace or restore confirmation? → Nothing changes.
- What happens on Merge when an imported topic name matches an existing topic's trimmed name? → They collapse to one topic (topic identity is the trimmed name), not two destinations with the same label.
- What happens on Merge when imported tasks resemble existing tasks? → Imported tasks are added as new items; Merge does not attempt to detect or de-duplicate look-alike tasks. It never deletes existing tasks.
- What happens when the user performs Replace while connected to a live peer? → The imported document becomes the local device's lasting state and syncs like any other change; because the peer still holds the shared document, convergence with a live peer follows the existing CRDT rules. This is exactly why creating a backup (or disconnecting) before a Replace is recommended.
- What happens when export is attempted while a Merge/import is not the current concern (routine use)? → Export is read-only and can be taken at any time without altering or re-saving the document.
- What happens if the same snapshot is restored twice? → The document reproduces the same exact state each time; restoring is not order- or count-sensitive.

## Requirements *(mandatory)*

### Functional Requirements

- **FR-001**: Users MUST be able to export the current portfolio as a human-readable document that reproduces the visible task state — each task's text, completion state, commitment bucket, year, and topic; the topic taxonomy; and the order tasks appear in. The export MUST cover the full document, regardless of any active local filter, and MUST be delivered as a file that leaves browser storage and is under the user's control.
- **FR-002**: The exported human-readable document MUST be re-importable by this application such that importing it into a clean, empty instance reconstructs the same portfolio (tasks, classifications, topics, order, and completion).
- **FR-003**: The human-readable export MUST be legible to a person: opening the file in an ordinary viewer, a reader can identify each task and understand its classification and completion without special tooling.
- **FR-004**: Export MUST be read-only: it MUST NOT modify, reorder, or re-save the current document or its stored state.
- **FR-005**: Users MUST be able to import a supported document and, at import time, choose between **Merge** and **Replace**. The two modes MUST behave differently and predictably.
- **FR-006**: Merge MUST add the imported tasks to the current document without discarding existing tasks. Imported topics that share a trimmed name with existing topics MUST collapse to one topic (consistent with established topic identity), not create duplicates.
- **FR-007**: Replace MUST substitute the current document with the imported one and MUST require an explicit user confirmation before the current tasks are discarded. Cancelling the confirmation MUST leave the current document unchanged.
- **FR-008**: Users MUST be able to export a lossless snapshot that captures the exact underlying document, and to restore from such a snapshot so that the restored document reproduces the exact prior state, including whatever is needed to continue normal peer synchronization without divergence.
- **FR-009**: Restoring a lossless snapshot MUST reproduce the exact document such that a replica restored from it converges identically with a peer holding the original — the export/restore round-trip MUST NOT introduce divergence.
- **FR-010**: Users MUST be able to create a portable backup — a saved lossless snapshot — before a risky change (Replace or restore), and to restore that backup later to return to the pre-change state.
- **FR-011**: An import or restore whose input is missing, malformed, of the wrong shape, of an unsupported or unrecognized format/version, truncated, or otherwise invalid MUST be rejected without altering the active document, and the user MUST see a clear message that the import did not apply.
- **FR-012**: Imports MUST be atomic: an import either applies completely or not at all. A partially valid input MUST be rejected as a whole rather than applied in part.
- **FR-013**: A rejected import MUST leave observable state unchanged — the task list, topic taxonomy, task order, and the user's active local search, filter, and navigation.
- **FR-014**: A successful import or restore MUST be a lasting change to the task document (persisted like any other lasting change), not a temporary on-screen view.
- **FR-015**: After a successful **Merge**, the added tasks MUST synchronize to connected peers like any other lasting task mutation, without a page reload. **Replace and snapshot restore** replace the local document as a whole and converge with connected peers on reconnect (and are safest performed while disconnected); they are not required to stream over a live channel. A rejected import MUST NOT send anything to a peer.
- **FR-016**: A restore that would discard the current document MUST require an explicit user confirmation, the same safety gate as Replace.
- **FR-017**: Import, export, backup, and restore MUST NOT require a user account, cloud account, server, signaling or relay service, automatic device discovery, or an Internet connection. They are local, explicit, user-initiated file operations.
- **FR-018**: This release MUST NOT require automatic or scheduled backups, off-device/cloud backup storage, importing foreign or third-party task formats, selective or partial import of individual tasks, an undo/version history beyond user-saved backups, or encryption of exported files.

### Key Entities

- **Human-readable export**: A portable, self-describing document of the visible portfolio — tasks with text, completion, bucket, year, topic; the topic taxonomy; task order; and a format/version marker. Intended for reading, archiving, and reconstructing the portfolio in this application.
- **Lossless snapshot**: A portable capture of the exact underlying document. Restoring it reproduces the identical state and preserves the ability to converge with peers. This is the format used for a pre-change backup.
- **Backup**: A user-saved lossless snapshot created before a risky change and kept outside the app (a file the user controls), used to return to the pre-change state.
- **Import operation**: The act of bringing an external document into the app under a chosen mode (Merge or Replace) after validation; either applies completely or not at all.
- **Merge / Replace mode**: The two import behaviors — Merge preserves existing tasks and adds imported ones; Replace substitutes the whole document after explicit confirmation.
- **Validation outcome**: The result of checking an import/restore input — accept (apply) or reject (leave the document unchanged and show a clear message).

## Success Criteria *(mandatory)*

### Measurable Outcomes

- **SC-001**: A user can export the current portfolio to a saved file in a few clicks, and a reviewer reading that file can confirm it matches the tasks and classifications visible on screen — 100% of visible tasks present with correct text, completion, bucket, year, topic, and order.
- **SC-002**: Importing a human-readable export into a fresh, empty instance reproduces 100% of the exported tasks with their text, completion, bucket, year, topic, and order, and the same topic taxonomy.
- **SC-003**: Exporting a lossless snapshot and restoring it into a clean instance yields a document that behaves identically to the original — identical tasks and classifications and identical convergence with a peer holding the original, with zero divergence attributable to the round-trip.
- **SC-004**: Across a suite of invalid imports (missing input, malformed data, wrong shape, forbidden field value, unsupported version, truncated snapshot), the active document is unchanged in every case — same task count and contents before and after — and a clear "did not apply" message is shown; 0 cases of partial application or silent corruption.
- **SC-005**: From the same input file, Merge and Replace produce observably different, predictable results: after Merge the prior tasks remain plus the imported ones; after a confirmed Replace only the imported tasks remain; and Replace never proceeds without an explicit confirmation.
- **SC-006**: After a successful **Merge** while linked to a peer, the peer reflects the imported tasks without a page reload, consistent with normal task sync; a rejected import produces no peer-visible change. (Replace/restore converge on reconnect, per FR-015.)
- **SC-007**: A user who creates a backup before a Replace or restore can, if unhappy with the result, restore that backup and return to exactly the pre-change state.

## Assumptions

- This release builds on Milestone 1 (shared document and direct peer sync), Milestone 2 (durable local storage and recovery), and Milestone 3 (topics, classification, and the editable taxonomy). The human-readable export represents the task fields those milestones established (text, completion, bucket, year, topic) plus the topic taxonomy and the global task order.
- There are two export formats with different jobs: a **human-readable** document (portable, readable, editable, for reconstructing the portfolio in this app) and a **lossless snapshot** (an exact capture of the underlying document, used for faithful restore and for the pre-change backup). The lossless snapshot is the format meant by "portable backup before risky changes."
- Merge adds imported tasks as new items and never deletes existing tasks; it does not attempt to detect or de-duplicate look-alike tasks. Imported topics collapse with existing topics of the same trimmed name, consistent with Milestone 3 topic identity.
- Replace and snapshot restore both discard the current document and therefore both require an explicit user confirmation before proceeding.
- Imports are atomic: a file that fails validation applies nothing. Validation happens before any change is applied, so a rejected import leaves the task list, topics, order, and active local filters/navigation unchanged.
- The human-readable format carries a format/version marker; imports of an unrecognized or unsupported format/version are rejected with a clear message rather than partially or incorrectly applied. Hand-editing an export and re-importing it is supported only insofar as the edited file still validates.
- Replace/restore is safest performed while not connected to a live peer. When connected, a successful import/restore becomes a lasting change that syncs; convergence with a live peer follows the existing CRDT rules — which is why creating a backup (or disconnecting) before a Replace is recommended.
- File selection and saving (browser download, file picker, or equivalent) are shell/UI details; the requirement is only that the artifact leaves browser storage as a file the user controls, and that a chosen file can be brought back in.
- Out of scope for this release: automatic or scheduled backups, cloud/off-device backup storage, importing foreign/third-party task formats, selective or partial import of individual tasks, undo/redo history beyond user-saved backups, and encryption of exported files. These remain possible future work.
