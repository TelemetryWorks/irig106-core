# Core 0.3 proposal: held credits, reader progress and types 0.2

Owner direction accepted 2026-11-29: **option 5 / memory A**, including the
0.3 default B = **320 MiB** and public types 0.2 migration. See the [verbatim ADR](adr/0001-core-0.3-reader-reserve.md)
and [reviewed-slice plan / mandatory default-admission oracle](plan-0.3.md).
This remains unimplemented design; core 0.2 defaults/manifests are unchanged by
this docs PR. Baseline design review: main 054d625 / #33.

**Open completeness blocker:** a setup record may span many packets (§11.2.7.2).
The one-packet sizing argument does not bound record-held blocks/fragment slots.
[The plan](plan-0.3.md#blocking-record-fragmentation-decision) records a conforming
600-fragment counterexample, the missing default count/charge bounds and the
explicit owner choice needed. No fragmented record is silently called abnormal,
and no copy permission or fragment cap is inferred from the accepted decision.

## Memory options and recommendation

| Option | Benefit | Limitation / decision impact |
| --- | --- | --- |
| 1 — Snapshots + caller watermark only | Small API; tmats sums held capacity. | Racy headroom; no enforced reader reserve. |
| 2 — Reserve-only + per-buffer credits(), no holder accounts | Smaller core change; enforced R gives reader progress; tmats sums snapshots/limits its own ownership. | No core per-holder enforcement; tmats must maintain its own inventory correctly. Viable simpler alternative. |
| 3 — No core memory change: existing 0.2 setup chunk transfer | Fixed 4 KiB scratch, no retained pool blocks or credit waits; copy DATA into a tmats-ledger-admitted document, commit only on End. | One extra DATA copy into document storage; overrides tmats ADR-0036's zero-extra-copy coordinator decision. Does not itself solve the shared-types migration. |
| 4 — Separate pools / explicit copy | Strong isolation and simpler credit attribution. | Retaining a reader-pool buffer still pins it; independence requires an explicit copy, old+new memory and the same ADR-0036 override. |
| 5 — One pool, holder accounts + protected reader reserve (selected) | Zero-extra-copy hand-off, exact per-holder limits and reader progress. | Larger API/admission change, including pre-registered descriptor storage. |

**Option 5 is owner-approved**, preserving Q22's core-enforced holder ceilings
and ADR-0036's zero-extra-copy direction. Other options remain rationale, not
selected fallbacks. Copying still needs an explicit owner/ADR override. Core
supplies capabilities; tmats owns retention/eviction, setup closure and queues.

## API sketch and protected storage (Q22)

Illustrative names, not existing APIs; policies/stats use constructors/builders
and non-exhaustive evidence:

```text
PacketBuf::credits() / CoalescedPacket::credits() -> CreditInventory
pool.progress_session(ProgressLimits, HolderLimits) -> Result<ProgressSession, PoolError>
session.try_reader() -> Result<ReaderBudget, PoolError>    // one registered reader/buffer
session.holder(HolderLimits::new(byte_cap, packet_slots).with_blocks_per_slot(...)) -> Result<HolderBudget, PoolError>
holder.try_retain_from(&mut PacketBuf) -> Result<HeldPacket, RetainError>
holder.try_coalesce(&HeldPacket, deadline) -> Result<HeldCoalesced, PoolError>
HeldPacket::data_spans() -> borrows of this owned packet
holder.stats() -> HolderStats                            // own held/ceiling
session.stats() -> ProgressStats                         // reserve/usage/idle
```

**Do not consume the reader's PacketBuf.** Session setup constructs and charges
its reader buffer/descriptors/read-ahead/scratch before retention starts. Holder
registration fallibly pre-charges bounded packet slots and block-descriptor
capacity, without allocating payload blocks. try_retain_from moves only leases
and complete metadata into a free holder slot, leaving the original empty reader
PacketBuf, capacity and workspace in place. No replacement PacketBuf::new or cold
per-packet descriptor allocation is needed. Missing slot/capacity/credits returns
a typed refusal with the original reader packet unchanged; no slot growth from
untrusted P. Held Drop releases leases and recycles the precharged slot.

A DATA reference pins whole block capacity plus lease overhead, not DATA length.
Inventory separates valid bytes, retained capacity/lease charges and workspace;
shared control is not counted per packet. Retention caps count retained block/
coalesced charges C; all registered control/descriptors are separately W. Reader
workspace W_reader is a protected part of W, not available to holders. Wrappers
expose borrows, never an uncharged owning buffer; cloning a handle shares its
account. Borrow rules prevent move/release while spans live. Attribution and
handoff feasibility are atomic under the pool lock, not based on snapshots or
thread-ownership inference.

## Idle accounting, fairness and guarantee

All quantities are charged bytes, including lease/copy overhead:

```text
B = total budget; W = committed workspace/control (including protected W_reader)
R = reader payload/lease entitlement; A = actual reader payload/lease usage
C = all non-reader live block/copy credits; I = charged reusable idle capacity
actual_used = W + A + C + I <= B
free_for_C = B - W - max(R, A) - C     // checked subtraction; never wrap
idle_backing_R = min(I, max(R - A, 0)); other idle is reclaimable general capacity
```

Idle backs R **first**; it is not added to R again as an independent entitlement.
For hand-off of charge q, test post-state A'=A-q, C'=C+q against the formula and
holder ceiling before moving leases. For a coalesced copy q, A is unchanged and
C'=C+q (source remains charged). General operations may use only free_for_C; the default setup profile in the
plan further protects S, so this snapshot alone is not allocation authority;
preflight the full request before eviction. Reuse reader-backed idle first for
reader growth. A general copy may reclaim only excess general idle, never
reader-backed idle or the R entitlement. Physical actual_used also stays <= B.
Reserve and workspace cannot shrink silently. Growth remains fallible and
receive-driven with the bounded provisional block, not preallocation from P.

The selected default R covers H's rounded block/lease cost. Guarantee capacity for the
**next admitted frame after successful hand-off or return of the previous frame**;
reader descriptors/workspace survive hand-off. Before then the complete packet
still occupies A. A smaller explicit progress bound also limits whole admission;
one block cannot promise arbitrary H-sized packets. Unsupported frames get typed
positioned refusal, never automatic drain/chunks. No retention-credit waiting
while holding reader input: consume/release, explicitly copy if authorized, or stop.

Preserve **L2-COA-010 / L3-BUD-008 and #28**: in legacy non-session use, only
block-credit waiters have priority; waiting_for_credits > 0 makes coalescing return
WouldBlock **without eviction**. Queued begin_until readers do not block copies.
In a session the sole reader draws from R and never becomes a credit waiter for
admitted frames whose charged need <= R. Holders/coalescing never wait and draw
only from B-W-R; the #28 gate remains for legacy use. A second/queued begin_until
reader is a typed policy conflict, not a competing waiter. Session entry excludes
incompatible active/queued assemblies; constructors/unclassified legacy handles
cannot bypass R or take its assembly permit.

**Holder byte_cap is a ceiling, not a reservation.** Caps may be overcommitted;
admission is first-come under the lock and aggregate free_for_C. A general holder
can receive WouldBlock below its own cap and may starve on retries. No inter-holder
fairness guarantee for general holders: tmats schedules their demand. The new
owner condition additionally requires the default one-setup path not to refuse:
[the plan](plan-0.3.md) proposes setup headroom S and bounded other retention,
precharged **fragment** slots and a sufficient **record-charge** ceiling. Those
default bounds remain unresolved; one maximum packet is not the record bound.
General first-come traffic may not invalidate that path. The reader reserve stays guaranteed.
Slot/workspace registration is real, bounded,
charged W; it never grants an uncharged future constructor. Adding holders/W
requires feasibility against R and the default setup envelope before changing state.

At the old 0.2 B=256 MiB, a held maximum setup plus the next maximum frame
exceeds the budget with W/leases. Owner **memory A raises the 0.3 default to
B=335,544,320 (320 MiB)**, H remaining 128 MiB. The default one-held-record path
must admit both maximum single packets and conforming fragmented records, not
refuse; the plan now distinguishes the necessary pair test from the unresolved
record-fragment bounds and additional positive oracle. Abnormal input or explicitly
caller-lowered limits retain refusal paths. Arbitrary extra copies/history are
not the selected standard-retention profile.

Core pool B and tmats's **512 MiB ledger remain separate domains**: HeldPacket
backing/leases are charged once in core. Tmats records external-core attribution
but excludes those bytes from its ledger-owned total. Combined reporting adds
core actual_used and tmats-owned charges, never C again. With the new B, combined
accounted capacity can reach **832 MiB**, plus external overhead; it is not one
512 MiB process cap. No tmats ledger implementation is changed here.

## L2-HOT-008 cost and qualification

Unretained packets add O(1) counter work under existing per-block lock operations,
with **no new lock acquisition or allocation**. Hand-off adds one lock acquisition
and bounded descriptor moves, no payload copy; held-block Drop updates the holder
account under the same existing return lock. Precharged slots/descriptors are
reused. Verify this proposed cost contract with the existing zero-warmed-allocation
and four-worker burst tests plus read_strategy_bench, informational **no timing
gate**. It is not a measured claim about unimplemented APIs.

Test stalled holders while the reader completes its maximum frame, full-slot
reuse without replacement buffers, exact-fit/one-byte-short limits, transfer/
refusal/Drop/cancel conservation, idle backing/eviction and all constructor/legacy/
coalescing bypasses. Assert both formulas and holder ceilings at handshakes; use
watchdogs, checked 32-bit arithmetic and RSS/commit mutants without raising gates.
Deadlines/cancellation remain cooperative: capacity progress does not promise
progress through blocking I/O/callbacks, allocation failure or OS/CPU starvation.

## Types migration and semver

Rtc is a public re-export and header-accessor return type. Treat types ^0.1 ->
^0.2 as a **public API break**: separately defined Rtc types from different crate
versions are distinct even if their bytes match. Confirm upstream identities in
migration tests. Use **core 0.3**, not a 0.2 patch; keep defaults disabled and one
registry dependency. Add the PacketInfo-to-PacketFacts adapter/re-export only once
the reviewed types 0.2 schema is frozen; do not guess fields, fabricate missing
facts or promote provisional chunk/drain reports into complete packet facts.

Options: keep types 0.1 with a downstream facts bridge; temporarily carry both
versions (two Rtc identities/conversions); or move core wholly to **types ^0.2**.
The owner selects the last so tmats/validator share its Rtc/PacketFacts identity. Preserve
raw uncertainty/ranges/integrity coverage where the final schema supports them;
unsupported/lossy mapping needs an explicit outcome. Exact adapter shape is a
review prerequisite; no payload interpretation moves into core.

## Sequence and qualification

Release order: **types 0.2 -> core 0.3 -> tmats 0.1**. Freeze/review/publish types
first; core implementation can overlap, but core's verified package/dry run must
resolve published registry types 0.2, without path/git substitutes. Then qualify/
publish core 0.3 before tmats 0.1 package verification. Validator aligns to the
same family; its release is separate. Every publication needs owner authorization.

Adoption also needs a **tmats-side ADR-0036 prerequisite update** from "types 0.2
and core 0.2" to "types 0.2 and core 0.3" (as identified by this review), retaining
the zero-extra-copy decision unless the owner explicitly overrides it. No tmats
repository changes are made here. After approval, slice precharged inventory/
handoff, reserve enforcement, then types/facts integration; semver-check 0.2 ->
0.3 and compile consumer identity/facts fixtures on MSRV. See [the slice plan](plan-0.3.md) for sequencing. No source, manifest,
current release notes or implemented policy changes in this docs PR.
