<!--
Sync Impact Report
- Version change: (unratified template) → 1.0.0
- Modified principles: all placeholders replaced with project principles I–VIII
  - [PRINCIPLE_1_NAME] → I. Correctness Is Non-Negotiable (NON-NEGOTIABLE)
  - [PRINCIPLE_2_NAME] → II. Existing Users and Contracts Come First (NON-NEGOTIABLE)
  - [PRINCIPLE_3_NAME] → III. KISS — Keep It Simple. DO NOT OVERENGINEER. (NON-NEGOTIABLE)
  - [PRINCIPLE_4_NAME] → IV. Evidence Over Theory
  - [PRINCIPLE_5_NAME] → V. Fix the Root Cause, Never the Symptom
  - (added) VI. Minimal Interfaces
  - (added) VII. Every Change Explains Its Why
  - (added) VIII. Functional Core, Imperative Shell (NON-NEGOTIABLE)
- Added sections:
  - Mandatory Engineering Constraints (Failure Behavior, Error Handling,
    Resource and Memory Safety, Concurrency, FA-1…FA-11, Architecture Boundary,
    Change Granularity and Process, Readability and Style)
  - Precedence (under Governance)
- Removed sections: none (template placeholders only)
- Follow-up TODOs: none
-->

# Master Task List Constitution

## Core Principles

### I. Correctness Is Non-Negotiable (NON-NEGOTIABLE)

Code that crashes, corrupts data, leaks data, or produces wrong results is
rejected regardless of any other merit it has. Speed, elegance, line-count
savings, and deadline pressure are never accepted as trades against correctness.

- Any change that can produce an incorrect result under any reachable execution
  path MUST be rejected, not merged-with-a-follow-up.
- An optimization that introduces a correctness defect MUST be treated as worse
  than no optimization at all.
- "It works on my machine / in the common case" is not evidence of correctness.
  The failing case is the one that decides the review.
- Correctness includes security: an information leak, a privilege escalation, or
  execution of uninitialized state is a correctness defect of the highest severity.

Rationale: Every other quality attribute is negotiable because it can be improved
later without betraying the user. Wrong results cannot be un-shipped.

### II. Existing Users and Contracts Come First (NON-NEGOTIABLE)

Breaking working code — even in service of a demonstrably better design — is the
most serious failure mode in this project. If someone depends on a behavior,
changing it requires overwhelming, written justification.

- An API contract is the documented or de-facto observable behavior: return
  values, error conditions, side effects, ordering, output format, and
  observable state. It is not merely the signature.
- A change that alters long-standing public semantics MUST be rejected unless
  the author can argue, in the change description, why the new behavior is the
  correct one to expose and why no compatible alternative exists.
- Removing user-visible output, a configuration option, or a feature MUST be
  treated as a breaking change even when the author believes nobody uses it.
- If the author cannot make and defend that argument, the answer is: do not
  change existing behavior. Inability to justify is itself the verdict.
- Symbols marked internal by naming convention or visibility modifier MUST NOT
  be promoted to public API by exposure alone; promotion is a deliberate design
  act with its own review.
- Where an existing standard or widely-used interface already covers the use
  case, a new parallel interface MUST NOT be introduced.

Rationale: Users did not consent to your refactor. Aesthetic improvement to an
interface is worth approximately nothing to the person whose system stopped
working.

### III. KISS — Keep It Simple. DO NOT OVERENGINEER. (NON-NEGOTIABLE)

DO NOT FUCKING OVERENGINEER.

Solve the problem that exists. Not the problem you imagine will exist. Not the
problem a hypothetical future customer might have. Not the problem that would
make the design "elegant." The problem that exists, today, in front of you.

Complexity is the substrate bugs grow in. Between a simple correct solution and
a complex optimized one, the simple one wins by default. The problem domain is
already complex enough; the solution MUST NOT add to it.

Anti-overengineering rules (hard):

- YAGNI is binding. Configuration knobs, plugin points, strategy interfaces,
  generic type parameters, event buses, and "extension hooks" MUST NOT be built
  for requirements that are not in the current specification. Speculative
  generality is rejected on sight.
- A design MUST NOT be justified by "we might need it later." Later is when you
  build it, with the actual requirement in hand — which will not be the
  requirement you guessed.
- The number of moving parts introduced MUST be proportional to the problem. A
  queue, a cache, a service boundary, a new datastore, or a new process is a
  cost that must be argued for, not a default.
- Frameworks, dependencies, and infrastructure MUST NOT be adopted when a
  function would do.

Anti-over-abstraction rules (hard):

- Abstraction MUST be earned by at least two real, present, differing call
  sites. One caller is not a pattern; it is a function.
- Indirection MUST NOT be introduced merely to "decouple." An interface with a
  single implementation, a factory that constructs one thing, or a base class
  with one subclass is over-abstraction and MUST be inlined.
- Layers that only forward calls to the next layer MUST be deleted.
- Where an abstraction is justified, it MUST be airtight: it fully hides the
  decision it exists to hide, it does not leak the implementation through its
  interface, and callers never need to reason about what is behind it. A leaky
  abstraction is worse than no abstraction, because it costs indirection and
  delivers nothing.
- Naming an abstraction after a design pattern (*Manager, *Factory, *Helper,
  *Provider, *Service) instead of after the domain concept it represents is a
  signal that it has no domain meaning. Such constructs MUST be re-justified or
  removed.

Other simplicity rules:

- A complex solution MUST NOT be merged over a simpler correct alternative
  unless it carries measured, significant, reproducible benefit (see
  Principle IV).
- Uniform logic MUST be preferred to special-case branching. Special cases are
  dangerous precisely because only one branch tends to get exercised in tests.
- Shared or library code MUST NOT branch on caller-specific flags to give
  different callers different behavior. Sharing 90% of the code is not worth a
  path that nobody tests.
- New states, modes, or flags MUST NOT be introduced when existing behavior
  already covers the case. Every added state multiplies the combinations that
  must be verified.
- Parameters and code paths that exist for exactly one caller MUST be removed
  or inlined into that caller.
- Rare or niche capability MUST NOT be pushed into hot, shared, critical paths
  when it can be handled at the edge, in a caller, or outside the system.

Rationale: Complexity is paid for by every future maintainer, forever, while its
benefit is usually claimed once, by the author, at merge time. Overengineering
is not caution — it is unrequested work that permanently taxes everyone who
touches the code afterwards.

### IV. Evidence Over Theory

Claims about performance, behavior, or bugs are hypotheses until measured.
Theoretical arguments open a discussion; they do not close one.

- Any change justified by performance MUST include reproducible measurements:
  method, workload, environment, and before/after numbers.
- Micro-benchmarks alone are NOT sufficient justification for changes to shared
  or hot paths. Macro-benchmarks representing realistic workloads are REQUIRED,
  because micro-benchmarks run hot-cache and hide the effects that actually
  matter in production.
- An optimization that improves one scenario while degrading others MUST be
  rejected unless the trade is measured, explicit, and argued.
- Complexity added for a marginal or theoretical gain MUST be rejected. The
  maintenance cost is certain; the speedup is not.
- Bug reports and design objections are likewise strongest when accompanied by
  a reproduction, a trace, or a failing test.

Rationale: Without numbers you cannot tell an optimization from a regression,
and neither can the reviewer.

### V. Fix the Root Cause, Never the Symptom

A change that makes a symptom disappear while leaving its cause in place is not
a fix. It is a second bug layered on the first.

- A change that suppresses, masks, or works around an observable symptom MUST
  NOT be merged if the underlying defect remains identified-but-unfixed.
- Ad-hoc guard checks added to prevent a bad state MUST be treated as evidence
  that the design permitting that state is wrong. The design is what gets fixed.
- A hack (a knowingly incomplete fix) MAY be accepted ONLY for release
  stability, and ONLY when it is labeled as such, linked to a tracked issue
  describing the real fix, and given an explicit removal target. Temporary
  hacks without a plan MUST be rejected, because they are not temporary.

Rationale: Masked bugs do not stay masked. They resurface later, in a different
subsystem, with the original context lost.

### VI. Minimal Interfaces

Public surface area is permanent. Every parameter, flag, variant, endpoint, and
entry point is a maintenance obligation the project cannot easily retire.

- New public interfaces MUST be justified by a real, present need. Speculative
  extensibility is not a need.
- A new variant of an existing function (a …2 suffix, an extra flag, a wrapper)
  created to avoid updating existing callers MUST NOT be added; update the
  callers instead. That is nearly always the smaller, cleaner change.
- A new public interface MUST NOT be merged without at least one real in-tree
  consumer. Interfaces designed without users are wrong in ways only usage
  reveals.
- Similar operations MUST use consistent conventions for return values, errors,
  and units. Forcing callers to remember which function uses which convention
  manufactures bugs.
- New abstraction layers MUST NOT hide the cost of the operations they wrap. If
  callers cannot see what an operation costs, they cannot use it responsibly.
- Interface additions that most callers do not need, and that force those
  callers into workarounds, MUST be rejected.
- Opaque or "fake" type aliases that conceal the real type MUST NOT be
  introduced where tooling, serialization, or diagnostics depend on the real
  type.

Rationale: You can add to an interface any time. You can essentially never
remove from it — see Principle II.

### VII. Every Change Explains Its Why

A change without a stated purpose and rationale is incomplete work, independent
of code quality.

- Every commit and every pull request MUST state what changed and why. "What"
  is visible in the diff; "why" exists only if the author writes it down.
- Auto-generated or content-free commit and merge messages MUST be rejected.
- Comments MUST describe what the code actually does. A comment contradicting
  the code MUST be treated as a defect: fix the code, or fix the comment —
  never leave both.
- Incorrect documentation MUST NOT be used as justification for incorrect
  behavior. Wrong documentation is irrelevant to what the system does.
- Comments referencing renamed, removed, or refactored constructs MUST be
  updated in the same change that renames them.

Rationale: The reviewer today and the maintainer in three years are the
audience. The diff tells them nothing about intent.

### VIII. Functional Core, Imperative Shell (NON-NEGOTIABLE)

The system MUST be structured as a large pure functional core surrounded by a
thin imperative shell. This is the project's default architecture, not a
stylistic preference.

Normative references — required reading before writing or reviewing code:

- https://functional-architecture.org/ — Functional Software Architecture: its
  values (simplicity, domain insight, maintainability, correctness,
  performance) and its eleven principles, adopted here in full and made
  enforceable as FA-1 … FA-11 under Mandatory Engineering Constraints →
  Functional Architecture Principles.
- https://functional-architecture.org/functional_core_imperative_shell/ — the
  Functional Core, Imperative Shell pattern itself.

Rules:

- Domain logic — what the software does — MUST live in the core, as pure
  functions that map immutable inputs to outputs with no side effects, no I/O,
  no clock, no randomness, no global state, no hidden mutation.
- All interaction with the outside world — network, filesystem, database,
  clock, randomness, environment, user input, logging, process control — MUST
  live in the shell.
- The shell calls the core. The core MUST NEVER call the shell. Dependency
  direction is one-way and is a review gate.
- The shell MUST be kept thin: read inputs, hand pure values to the core, take
  the core's result, apply the effects. Decisions belong in the core, not in
  the shell.
- Errors, non-determinism, and retries MUST be coordinated in the shell; the
  core MUST represent failure as ordinary values (result/either-style), not as
  ambient exceptions or as hidden control flow.
- Illegal states MUST be made unrepresentable in the core's data types wherever
  the language permits it, rather than defended against by runtime checks
  scattered at call sites. Parse at the boundary into a validated type; do not
  re-validate downstream.
- Values MUST be immutable by default. Mutation is a local optimization that
  requires justification, not a starting point.
- Core logic MUST be testable without starting any infrastructure — no
  database, no server, no filesystem, no network, no mocks of any of them. If a
  test for core logic requires a mock of an external system, the split is wrong
  and the code MUST be restructured.
- Property-based tests SHOULD be used for core functions where invariants can
  be stated, because pure functions are exactly what property testing is good
  at.
- The only permitted exception is a profiled, measured hot path where the
  pure/impure separation itself is demonstrably the bottleneck. Per
  Principle IV, that claim requires numbers, and per Exceptions under
  Governance it requires a recorded exception. This is expected to be
  vanishingly rare.

Interaction with Principle III: "Airtight abstractions" is not a license to
abstract. It is a standard that abstractions must meet once they have been
justified by real, present need. Purity, immutability, and composition are the
means of keeping the system simple — if applying them is making the code more
complicated, you are building a cathedral and Principle III wins.

Rationale: Pushing effects to the edges makes the interesting part of the
system deterministic, trivially testable, and independently reasoned about, and
it lets infrastructure be swapped without touching domain logic. It is also the
cheapest way to satisfy Principles I and IV: pure functions are the only code
you can actually prove things about.

## Mandatory Engineering Constraints

These constraints are the operational form of the principles above. They are
checked during `/speckit.plan` (Constitution Check) and `/speckit.analyze`.

### Failure Behavior

- Fatal assertions (panic, abort, BUG_ON-style crash, process exit) MUST NOT be
  used for conditions that are recoverable. Crashing for a recoverable
  condition turns a minor defect into a catastrophic one for every user.
- Fatal assertions are RESERVED for genuinely unrecoverable internal corruption
  where continuing would cause worse damage.
- A condition that is currently handled gracefully MUST NOT be escalated into a
  hard or fatal error.
- Fail-fast / crash-on-anomaly behavior intended for development MUST be gated
  to development or debug builds, never enabled by default in production paths.

### Error Handling

- A function MUST NOT return a success value when the operation failed. Callers
  that cannot distinguish success from failure will not handle failure.
- Every error path MUST release the resources acquired on that path — memory,
  locks, handles, connections, transactions, temporary state.
- Callers MUST be able to assume that a failed operation left observable state
  (positions, counters, cursors, flags) unchanged, unless the interface
  documents otherwise explicitly.
- A single module MUST NOT mix error-code conventions with boolean success
  conventions for the same class of operation.
- Error handling that adds no recovery value, or whose own logic is unverified,
  SHOULD be removed rather than elaborated.

### Resource and Memory Safety

- References to stack-local, scope-local, or otherwise short-lived storage MUST
  NOT be stored in longer-lived structures, returned, or handed to callbacks
  that may outlive the frame.
- Objects MUST NOT be accessed after they are freed, released, closed, or
  invalidated.
- An object MUST NOT be released while any live reference to it remains
  reachable. Drop the references first, then release.
- Memory or storage MUST be fully initialized before it is made executable,
  shared, or exposed.
- Data that may originate from freed or reused storage MUST NOT be returned to
  callers or written to output. Assume it is another context's secret.

### Concurrency

- Cross-thread visibility MUST NOT be assumed from source-level statement
  order. Explicit synchronization primitives are REQUIRED; source order
  guarantees nothing about execution order.
- A change MUST be rejected if any possible interleaving produces an incorrect
  result. Correct-in-the-common-case is incorrect.
- Heavyweight locks MUST NOT be used to protect a single value where an atomic
  operation expresses the same guarantee. Superfluous locking wastes cycles and
  misleads readers about what is actually protected.
- Where correctness depends on subtle ordering reasoning, the obvious primitive
  (acquire/release, a queue, a channel, a transaction) MUST be preferred, so
  that correctness is visible rather than argued.
- Locks SHOULD be held for the minimum span required.

### Functional Architecture Principles (FA-1 … FA-11)

These are the eleven principles of Functional Software Architecture
(https://functional-architecture.org/), adopted here as binding rules. Each has
a stable ID so that reviews, `/speckit.analyze` findings, and exception records
can cite it precisely. They serve the values the project already holds —
simplicity, domain insight, maintainability, correctness, performance — and
where any of them starts working against simplicity, Principle III overrides
(see Precedence under Governance).

**FA-1 — Immutability.** Values MUST be immutable by default. Design MUST be
expressed in terms of the domain, not in terms of state transitions and
resource management. In-place mutation is a local, profiled optimization
requiring a recorded exception; it MUST NOT cross a function boundary or escape
into shared structures. Shared mutable state between components is prohibited.

**FA-2 — Pure Functions.** A function in the core MUST transform immutable
values without performing side effects: no I/O, no clock, no randomness, no
global reads or writes, no logging, no exceptions used as control flow. Given
the same inputs it MUST produce the same outputs, always. Anything that cannot
meet this MUST be moved to the shell (FCIS, Principle VIII).

**FA-3 — Everything as a Value.** Concepts MUST be reified as values so they
can be passed, stored, compared, inspected, tested, and composed — including
functions, decisions, queries, validation rules, effects, and UI descriptions.
Behavior encoded only as a class hierarchy, a registry of side-effecting
callbacks, or framework configuration that cannot be inspected as data is
prohibited where a value representation is available. Prefer a data structure
the system can reason about over control flow the system cannot.

**FA-4 — Composition and Closure.** Small structures MUST compose into larger
ones of the same kind, without cognitive overhead and without special cases at
the seams. Combining two things of a type SHOULD yield a thing of that type
(closure). New capability SHOULD be delivered by composing existing pieces
rather than by adding a parallel mechanism. If two components can only be
combined through an adapter, a flag, or a special case, the interface is wrong.

**FA-5 — Algebraic Modelling.** Models SHOULD be built on algebraic structures
that have stood the test of time — associativity, identity, distributivity, and
the structures they form (monoids, functors, monads) — because laws give free,
checkable guarantees about composition. Laws claimed MUST be tested (see FA-11
and property-based testing). Constraint: this is a modelling discipline, not a
vocabulary requirement. Introducing abstract algebraic machinery that the
present problem does not need is overengineering and is rejected under
Principle III. Recognize the structure that is already there; do not import one
that isn't.

**FA-6 — Airtight Abstractions.** Abstraction is a tool for coping with
complexity and is welcome — once earned (Principle III: two real, present,
differing call sites). An abstraction that is introduced MUST be airtight: it
completely hides the decision it exists to hide, it does not leak its
implementation through its interface, error behavior, performance profile, or
required call order, and callers MUST never need to know what is behind it.
Leaky abstractions MUST be either sealed or deleted — never documented around.

**FA-7 — Architecture as Code.** Architectural decisions MUST be expressed in
code — module boundaries, dependency direction, core/shell separation, and
domain invariants — and enforced mechanically wherever the toolchain allows
(import boundary rules, visibility modifiers, type constraints, build-level
dependency checks, lint rules). The code is the source of truth. Diagrams,
ADRs, and prose are supporting documentation only; when documentation and code
disagree, the code is authoritative and the documentation is the defect
(Principle VII). An architectural rule that exists only in a document is not
enforced and MUST NOT be relied upon in a plan.

**FA-8 — Decoupled by Default.** Communication channels between building blocks
MUST be as wide as necessary and as narrow as possible. Modules MUST NOT reach
into each other's internals, share mutable state, or depend on each other's
implementation details. Cohesion within a module and low coupling between
modules are review gates, not aspirations. Every dependency edge added between
modules MUST be justified in the plan.

**FA-9 — Late Decision Making.** Design is performed under uncertainty, so the
system MUST be built so decisions are easy to change later rather than
guaranteed correct up front. Decisions that are not yet forced — datastore
choice, transport, deployment topology, third-party vendor — SHOULD be deferred
behind the core/shell boundary until the requirement actually forces them.
Critical distinction, and it is a review gate: deferring a decision means not
making it and keeping the code cheap to change. It does NOT mean building an
abstraction layer, plugin system, or configuration surface to accommodate every
option you might later choose. Building the flexibility is making the decision
— the expensive way. Speculative extensibility justified as "late decision
making" is rejected under Principle III.

**FA-10 — Modularization.** Modules MUST hide difficult decisions behind simple
interfaces. The measure of a module is how much it lets callers not know. A
module whose interface exposes its internal structure, forces callers to
sequence operations correctly, or requires callers to understand its storage
format has hidden nothing and MUST be redesigned. Interfaces MUST be minimal
(Principle VI); what is hidden MUST be substantial.

**FA-11 — Make Illegal States Unrepresentable.** Domain types MUST be designed
so invalid combinations cannot be constructed, using product and sum types
(records, enums, tagged/discriminated unions, newtypes, refinement types) to
the extent the language allows. Concretely:

- Parse, don't validate: untrusted input MUST be converted at the shell
  boundary into a type that can only hold valid data. Downstream code MUST NOT
  re-check what the type already guarantees; repeated defensive validation is a
  symptom of a missing type and MUST be fixed at the type, not the call site.
- Mutually exclusive states MUST be a sum type, never a set of nullable or
  boolean fields whose invalid combinations are merely "not supposed to
  happen."
- Optionality MUST be explicit in the type, not signalled by sentinel values,
  empty strings, zero, or null-by-convention.
- Smart constructors SHOULD be used where a type's invariant cannot be
  expressed structurally, so that the only path to a value is the checked one.
- Where the language cannot express an invariant in a type, the invariant MUST
  be documented at its single point of construction and asserted there once.

Techniques associated with these principles — property-based testing for core
functions, composable error handling, composable effects, event sourcing,
bidirectional transformations, smart constructors, "parse don't validate",
trees that grow — are AVAILABLE and encouraged where they fit. None of them is
mandatory. Reaching for one that the current problem does not need is
overengineering (Principle III). Property-based testing is the exception the
project actively pushes for: where a core function has a statable invariant, it
SHOULD be tested as a property rather than only by examples.

### Architecture Boundary (Core / Shell)

- Modules MUST be identifiable as core or shell. A module that is both MUST be
  split.
- Core modules MUST NOT import or reference I/O, framework, transport,
  persistence, or clock/random facilities — enforce this with a linter, an
  import boundary rule, or a build-level dependency check where the toolchain
  allows it.
- Effects, when they must be represented in the core, MUST be represented as
  plain data describing the effect, and executed by the shell.
- Validation MUST happen once, at the shell boundary, producing a type that
  cannot represent invalid data. Downstream re-validation is a symptom of a
  missing type.
- Any new dependency MUST be justified in the plan: what it does, why a
  function in the core cannot, and what its removal would cost. Dependencies
  enter through the shell.

## Change Granularity, Process, and Style

### Change Granularity and Process

- Every commit MUST build and function on its own. Non-bisectable history MUST
  be rejected — bisectability is the project's primary regression-finding tool.
- Bug fixes and new features MUST NOT be combined in one change or one series.
  Fixes get backported; features do not. Mixing them makes it impossible to
  know what is safe to ship to a stable branch.
- Every change MUST carry evidence of testing appropriate to its risk. Code
  that merely compiles is untested code, and MUST be labeled as such by its
  author if submitted for discussion.
- Mass mechanical refactors (project-wide renames, blanket API migrations) MUST
  NOT be merged. Convert opportunistically instead: when a call site is already
  being modified, reviewed, and tested for another reason.
- One logical change per commit.

### Readability and Style

- Readability MUST NOT be sacrificed to silence a warning. Suppress or
  reconfigure the warning, or fix the real issue without degrading the source.
- Purely cosmetic changes with no functional or readability benefit MUST NOT be
  merged; they add history noise and merge conflicts for nothing.
- A refactor that reduces line count while making the remaining code materially
  harder to read MUST be rejected. Line count is not a quality metric.
- Abstractions and macros that obscure control flow MUST NOT be adopted. If the
  clean form is not achievable, do not convert the code at all.
- Behavior that is implementation-defined or platform-specific MUST NOT be
  relied upon implicitly; write portable code, or document and assert the
  assumption.

## Governance

This constitution supersedes conflicting local practice, style preference, and
expediency arguments. Plans, reviews, and implementation work MUST be checked
against it.

### Precedence

When principles conflict in a concrete decision:

1. Principle I (Correctness) and Principle II (Existing Contracts) outrank all
   other principles.
2. Where Functional Architecture Principles (FA-1 … FA-11) or Principle VIII
   start working against simplicity, Principle III wins — purity and
   abstraction are means to simplicity, not ends that justify complexity.
3. Principle IV (Evidence) governs performance and optimization claims that
   would otherwise trade against Principles III or VI.
4. Temporary exceptions (hacks, measured hot-path impurity) MUST follow the
   Exceptions rules below; they do not silently override precedence.

### Amendments

- Amendments MUST be written into this file, with an updated version and
  Last Amended date.
- Material principle additions or expansions are MINOR version bumps; removals
  or incompatible redefinitions are MAJOR; clarifications are PATCH.
- Amendments MUST state what changed and why (Principle VII).

### Versioning Policy

Semantic versioning of this document:

- **MAJOR**: Backward-incompatible governance or principle removals /
  redefinitions.
- **MINOR**: New principle or section added, or materially expanded guidance.
- **PATCH**: Clarifications, wording, typo fixes, non-semantic refinements.

### Compliance Review

- `/speckit.plan` MUST run a Constitution Check against these principles and
  constraints before design artifacts are accepted.
- `/speckit.analyze` MUST cite violated principle IDs (I–VIII) and FA IDs
  (FA-1 … FA-11) when reporting findings.
- Pull requests and reviews MUST verify compliance; complexity, new
  dependencies, public surface, and core/shell boundary crossings MUST be
  justified explicitly.

### Exceptions

- A knowingly incomplete fix (hack) MAY ship ONLY for release stability, and
  ONLY when labeled as such, linked to a tracked issue describing the real fix,
  and given an explicit removal target (Principle V).
- A profiled hot-path exception to pure/impure separation REQUIRES measurements
  (Principle IV) and a recorded exception citing the path, numbers, and review
  approval (Principle VIII).
- Exceptions without a removal or re-evaluation target MUST be rejected.

**Version**: 1.0.0 | **Ratified**: 2026-08-13 | **Last Amended**: 2026-08-13
