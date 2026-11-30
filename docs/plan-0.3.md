# Core 0.3 revised plan: types 0.2 and a protected reader reserve

Owner **setup copy A**, 2026-11-29: [ADR 0002, verbatim](adr/0002-setup-copy-a-core-0.3-scope.md).
This supersedes the option-5 implementation scope in historical
[ADR 0001](adr/0001-core-0.3-reader-reserve.md). Core now implements only the
breaking public types migration and **option 2**, a protected reader reserve
with observable per-buffer credits. Per-holder ceilings/accounts/slot registries
and setup headroom S are **future options, not core 0.3 work**. No source,
manifest, default, release-note or publishing-setting change in this docs PR.

## Setup fragmentation: resolved at the tmats boundary

Tmats copies **setup text only** into its own admitted document/ledger storage;
this is a tmats-side amendment to ADR-0036, not permission to copy other payloads.
It consumes/releases each core packet/chunk instead of retaining one 512 KiB
block and slot per setup fragment. The 600-small-fragment counterexample remains
conforming input; it is not hidden behind a fragment cap or called abnormal.

Tmats can use existing explicit chunk delivery or per-frame DATA views; it must
stage/rollback provisional output, bound document/fragment metadata, and respect
its own ledger. Core does not parse/assemble TMATS or claim complete facts from
provisional reports. No tmats code/ADR is edited here; that agent must record the
setup-only override and types 0.2/core 0.3 prerequisite update. Future zero-copy
holder accounting is documented in [the design](proposal-0.3.md), not implemented.

Core B and tmats's **512 MiB owned ledger** are disjoint. Copied setup text is
charged in tmats; temporary core input remains core-owned. Future retained core
buffers are attributed but never added again to tmats-owned bytes. Neither pool
accounting nor the sum is a process-RSS guarantee; runtime/source overhead is extra.

## Approved default budget — keep 320 MiB

Owner 2026-11-29 selects **keep 320 MiB**: [ADR 0003](adr/0003-keep-320-mib.md).
The 256 MiB proposal is **not adopted**. The comparison below remains rationale,
not an open choice. Core 0.3 keeps room for a future maximum-packet zero-copy
transfer and legacy maximum-setup coalescing; the reserve guarantee itself still
comes from admission enforcement. No current constant changes in this docs PR;
the approved default is implemented with the reserve accounting slice. Types
migration is independently authorized once its registry gate passes.

Illustrative **reviewed 0.2 64-bit geometry**, not a hard-coded 0.3 layout:
Q=524,288, charged UNIT=524,320; H=134,217,728 uses 256 blocks, so R=134,225,920.
Let W include all fixed/registered workspace; non-reader credits C must satisfy
W+R+C <= B. Derive actual 0.3 charges per target before selecting defaults.

| B | R only: general allowance B-R-W | One future 128 MiB zero-copy packet q=R retained, plus R and W |
| --- | ---: | --- |
| 256 MiB = 268,435,456 | 134,209,536 minus W | Short by **16,384 + W bytes**: hand-off must refuse without consuming R; reader itself still progresses. |
| 320 MiB = 335,544,320 | 201,318,400 minus W | Fits, leaving **67,092,480 minus W bytes**. Justification for keeping 320: capacity for one future maximum-packet zero-copy hand-off, plus useful general headroom. |

**Existing user-visible default difference (not just a future holder):**

| Existing legacy operation, no protected-session entitlement/other owners | B=256 MiB | B=320 MiB |
| --- | --- | --- |
| Explicit coalesce_until of one maximum 128 MiB setup | Old blocks R + new contiguous 134,217,728 = **268,443,648**, plus copied-owner metadata M and W: exceeds B by **8,192 + M + W bytes**; refuses. | Fits when M+W is bounded, leaving **67,100,672 - M - W bytes**; becomes admissible at defaults. |

M is the coalesced owner's charge, not a second W charge; derive both from the
actual layout. This row describes legacy explicit coalescing, not permission to
borrow R in a protected session. Tmats setup-copy A copies text from spans/chunks
and does **not** require coalescing, so this added behavior does not change the
chosen 320 MiB default; this existing user-visible behavior is part of the
recorded comparison. The former 256 MiB recommendation is rejected.

Under either B, one maximum reader packet plus bounded W fits independently of
holder return. Setup text up to 128 MiB is in the separate tmats ledger, not C.
256 could support the reduced TMATS path, but was not selected; 320 buys extra
**future holder admission**, not a stronger reserve guarantee. A reserve prevents holder-caused
reader stalls; it cannot make arbitrary retention fit or promise every hand-off
succeeds. The selected combined accounted cap is 320+512=**832 MiB**, plus
external overhead; the rejected 256 comparison would be 768 MiB. Neither is one
512 MiB process cap.

### Tmats-side ledger caveat (review-reported, not a core blocker)

The reviewer reports tmats's source +24-byte region-per-item model. With a full
128 MiB source, source/regions alone cost **594,392,792 bytes** for 7-byte average
items (floor count), exceeding its 512 MiB ledger; 8-byte items cost exactly
**536,870,912 bytes**, leaving no room for other ledger charges. At 30 bytes the
same model is about 242 MB. Thus setup-copy A removes core fragment amplification,
not every possible ledger refusal for conforming, pathologically short items.
Tmats must state this in its ADR-0036 setup-copy amendment and qualify its actual
ledger admission. These are attributed review calculations, not results from
inspecting or modifying tmats here. Core's selected 320 MiB budget is unchanged.

## Reserve contract (option 2; API sketch in the design)

- Register the reader's reusable PacketBuf, descriptors, read-ahead/scratch and
  R before general retention. W_reader remains protected; no replacement buffer
  constructor can be required after hand-off. Use caller-prepared empty receiver
  storage for optional lease transfer, not a new core holder-slot service.
- Actual usage is W+A+C+I <= B. Reader entitlement is R; A is its current usage.
  General headroom is B-W-max(R,A)-C, with checked arithmetic. Idle backs R first;
  copying can reclaim only excess general idle. R is virtual entitlement, never
  preallocation from untrusted Packet Length. Preserve fallible receive growth.
- Admission/transfer atomically preserves R under the pool lock. No per-holder
  quotas, holder IDs, account fairness or S reservation. Consumers sum per-buffer
  snapshots for their own limits; snapshots are diagnostic, not allocation grants.
- A successful transfer into a prepared receiver must leave the reader's buffer/
  workspace ready for its next admitted frame. A refused transfer leaves the
  complete reader packet intact; no automatic copy/chunk/drain/drop. The reader
  does not wait for holder credits for frames with charged need <= R.
- Preserve **L2-COA-010 / L3-BUD-008 (#28)** in legacy mode: only block-credit
  waiters gate copying; WouldBlock does not evict idle; queued assembly permits
  do not gate copies. Session-incompatible legacy/second-reader assembly gets a
  typed policy conflict; constructors/coalescing cannot invade R. Deadlines and
  cancellation remain cooperative, not preemption of blocking I/O or OS failure.

## Reviewed slices (one PR per slice; split further if review size requires)

Progress: decision/budget ADRs and slices 2–5 are merged (#36–#40). Slice 6
prepares version 0.3.0 and [the candidate audit](coverage-0.3.md). All planned
implementation/qualification is present; release approval remains separate. The
historical planning rows below do not claim publication or erase scoped limits.

| Slice | Scope | Acceptance evidence |
| --- | --- | --- |
| 1 — this decision/plan PR | Verbatim ADR first, revised scope, budget comparison flagged to owner. | Docs/links/arithmetic checks only; old records preserved, no runtime claims. |
| 2 — types 0.2 migration | **Start after verified crates.io publication**, separate PR. One registry types ^0.2, defaults off; public Rtc/PacketFacts identity and reviewed structural mapping, with no guessed fields or payload semantics. | Served package checksum/version/yank status and sparse-index visibility; MSRV/consumer identity fixtures; intentional 0.2->0.3 semver break; package verification. Independent of reserve implementation; B=320 MiB is settled. |
| 3 — reserve accounting primitives | Per-buffer credits, protected/general aggregate classes, geometry and workspace/idle preflight; no holder accounts. Stage incomplete reader integration privately. | Independent exact-fit/overflow/32-bit checks, returned/cancelled credits, no constructor/coalescing bypass; L2-HOT-008 O(1) extra counter work under existing locks, no unretained allocation/new lock. Implement and test the approved B=320 MiB default. |
| 4 — protected reader integration | Own/reuse reader buffer, prepaid receiver transfer, source/recovery/error semantics, non-waiting reader reserve guarantee. | Full-size reader tests with other credits saturated; successful hand-off/return then next frame without holder returns, negative oversized hand-off leaves source intact; L2-COA-010/L3-BUD-008 legacy/session distinctions. No false all-holder-admission promise. |
| 5 — qualification | Allocation reuse, concurrent holders, cancellation, memory/commit/performance. | Existing zero-warmed-allocation/four-worker tests and read_strategy_bench under L2-HOT-008; informational, no timing gate. Isolated RSS/commit controls, explicit real-size Windows i686 functional oracle, no i686 memory gate. |
| 6 — candidate reconciliation | Requirements/API/migration/full coverage, version/lock/changelog/notes, package and unsigned Trusted Publishing dry run. | Exact-head CI/CodeQL, archived README/source, no path/git dependency, remaining gaps listed. Separate owner release approval. |

Aim for roughly 300–600 lines per PR. Report each head/checks and freeze for
independent review/owner merge. Do not rename CI/CodeQL jobs or bypass required
Analyze/code-scanning rules. Heavy checks run bounded in GitHub CI; light local
checks normally use two build jobs. No force push, merge, tag or publish by this
assignment. The current docs PR is not implementation acceptance.

## Required oracles under the reduced scope

1. A caller-driver copies one 600-fragment setup record (4 KiB text each) into a
   separately limited document and releases each core view before requesting the
   next. Verify independent text/order/record control, bounded core live credits
   independent of fragment count, and subsequent maximum-frame progress. This is
   not core TMATS parsing or a new per-holder API; tmats supplies semantic tests.
2. Default R admits the maximum 128 MiB reader frame while general C fills its
   permitted allowance. No holder return/credit wait, no touched-R preallocation
   at construction; each charge/workspace/idle invariant is asserted.
3. A maximum future held packet plus the next maximum reader frame passes at
   **default B=320 MiB**. At explicitly caller-lowered B=256 the same transfer is
   a typed capacity refusal, reader intact;
   do not label normal setup copy-out input abnormal or promise that transfer fits.
4. Test a one-block future zero-copy transfer at the approved default, receiver
   reuse with zero warmed allocations, source changes, tails, cancel/deadline,
   reserve-stealing/coalescing/constructor mutants and exact lower-limit edges.

Execute the actual 128 MiB held +128 MiB next-frame B=320 case on Windows i686
as a separate --ignored --exact --test-threads=1 invocation with watchdogs, as
well as 64-bit OSes; no reduced-geometry substitution or new i686 RSS gate.
For that separate pair-only process, propose **288 MiB**, justified by the two
128 MiB touched buffers plus actual W/runtime margin; a touched extra 64 MiB copy
must trip it. A separately filled/touched whole-budget stress case can use the
approved B+16 MiB = 336 MiB margin after measurement, never just virtual
entitlements. Keep existing capture 32 MiB/whole small-case 12 MiB gates unchanged.

## Release coordination

**types 0.2 -> core 0.3 -> tmats 0.1** remains the order. Start migration only once
types 0.2.0 is verified on crates.io, including downloadable matching bytes and
index visibility; an announcement is not enough. Implementation may overlap,
but verified release packages resolve published registry dependencies. Tmats
records setup-copy A / its ADR-0036 setup-text-only amendment on its side.
Nothing in this plan authorizes publishing either core 0.2 or core 0.3.
