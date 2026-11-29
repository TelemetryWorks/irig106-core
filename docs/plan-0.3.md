# Core 0.3 reviewed-slice plan

Owner decision: [ADR 0001, verbatim](adr/0001-core-0.3-reader-reserve.md), accepted
2026-11-29. Direction: option 5, memory A, types 0.2. This plan proposes the
engineering detail/tests for review; no implementation, current defaults,
manifest or publishing settings change in this PR. The [design](proposal-0.3.md)
retains the zero-copy hand-off, precharged descriptors and credit invariants.

**Completeness blocker — owner decision required:** this plan's single-packet
proof does not cover multi-packet setup records. The section below records the
counterexample and choices; no default fragment/slot limit or copy permission is
silently added. ADR 0001 is unchanged. Do not expose a default no-refusal session
API until this is resolved and both single-packet and fragmented oracles pass.

## Binding acceptance boundary

Core 0.3 defaults B to **335,544,320 bytes (320 MiB)**, H to 134,217,728 (128 MiB).
One maximum held setup **record, possibly spanning multiple packets**, and the
next maximum packet must be admitted at defaults,
without a holder byte/slot refusal, replacement-buffer allocation, eviction/copy
of the held setup, reserve theft or waiting on holders. Smaller ordinary setups
must work too. Refusal is not an acceptable default workaround for this case;
abnormal input and explicitly caller-lowered limits retain typed refusal paths.
The owner has not authorized changing payload meaning or publishing anything.

The standard-profile promise bounds retained setup storage to **one setup record
at a time**, not one packet; another frame may be in flight. Replacing setup
returns the old held setup before handing off the new one. Recording conformance alone cannot
bound arbitrary caller-retained histories/copies; do not mislabel conforming
input as abnormal to excuse a broken default profile. Operational source errors,
cancellation and allocation/OS failures are separate from capacity refusals.

## Blocking record-fragmentation decision

106-24R1 Chapter 11 §11.2.7.2 states: "A single setup record may span multiple
consecutive packets" ([Chapter 11](https://www.trmc.osd.mil/wiki/download/attachments/335389015/chapter11.pdf?api=v2)).
The review identifies tmats ADR-0025 record assembly and ADR-0036 zero-extra-copy
retention. A record's DATA bytes do not determine the number of pinned blocks or
fragment slots. With the selected per-packet 512 KiB storage, its charge is:

```text
F = packet fragments retained for one record
K = sum_i ceil(PacketLength_i / BLOCK_BYTES) * charged_block_unit
    // plus any retained-fragment charges not already in W
W includes all F precharged fragment slots/descriptors and record control
S must cover K, not just record DATA bytes or one packet's charge
```

On the reviewed 64-bit 0.2 layout, UNIT=524,320. For 4 KiB of setup text per
fragment (framing/control overhead still leaves each packet below one block):

| Record | Setup text bytes | Charged retained blocks | Plus maximum reader R (before W) |
| --- | ---: | ---: | ---: |
| 256 fragments | 1,048,576 | 134,225,920 | 268,451,840 (fits 320 MiB before W) |
| 600 fragments | 2,457,600 | 314,592,000 | 448,817,920 (**exceeds 335,544,320**) |

These are conforming-fragmentation counterexamples identified in review, not
abnormal input or caller-lowered limits. At least 256/600 slots respectively
would be needed by the proposed per-fragment hand-off. Changing one slot to 600
alone does not fix the charged-capacity failure. Larger packets can occupy
multiple blocks, so a fragment-count limit alone is also not a byte-charge proof.
No sufficient default F_max/K_max for the owner's entire conforming-record scope
has been established. Raising B alone does not derive those bounds from DATA.

An explicit owner choice is needed before claiming completeness:

| Choice | Required decision and consequence |
| --- | --- |
| A — bounded retention profile | Approve explicit default F_max, K_max and prepaid metadata/slot bounds with W+R+K_max <= B (plus promised other retention). This **narrows** the original no-refusal condition: conforming records beyond the profile may refuse and must be labelled outside-profile, never abnormal input. Keep zero-copy; a new owner decision/ADR is required. |
| B — explicit setup copy-out | Authorize copying/assembling DATA into a separately budgeted document, e.g. existing chunk delivery, with metadata bounded independently of fragment count. This overrides ADR-0036's zero-extra-copy choice. It can remove per-packet retained-block amplification; full admission/ledger proof and tests are still required. No automatic fallback is authorized. |
| C — different zero-copy retention layout | Authorize a separate packing/direct-final-storage design. Prove block and metadata bounds for fragmented records, one-piece/hot-path interactions and reserve accounting. A slab/size-class label alone is not a proof; no mechanism is selected or implemented here. |

The required default profile is therefore **unresolved**, specifically its fragment
slot count, descriptor capacity and aggregate charged-capacity bound. Do not
invent F_max/K_max or pretend the DATA limit supplies them. The following envelope
remains useful but must use the owner-approved record bound/layout, not S equal
to one maximum packet. Slice 4 and default-guarantee acceptance are blocked on this
choice; routine inventory primitives cannot discharge it.

## Proposed default admission profile (review before implementation)

R covers the maximum next frame's rounded blocks/leases; W includes protected
reader workspace and precharged holder descriptors. The eventual default record
holder needs **F_max fragment slots**, sufficient per-slot/aggregate descriptor
capacity, and a **K_max retained-charge bound** selected/proven after the decision
above. One reusable slot is insufficient for a multi-packet record. Defaults must
pass positive tests without test-specific raised limits; none are chosen here.
The profile holds one record, potentially many HeldPackets. Additional holders
are explicit caller registrations within the general allowance, never competition
for S. Construction must account all slot/descriptor storage fallibly in W.

R alone is insufficient if other holders can consume all B-W-R. Protect setup
headroom S inside the non-reader side, with S covering the **entire record's K_max**.
Let C_s be setup-held credits and C_o other live/copy credits. The existing
actual-use check still applies; additionally enforce this admission envelope:

```text
W + max(R, A) + max(S, C_s) + C_o <= B
free_for_other = B - W - max(R, A) - max(S, C_s) - C_o   // checked
```

This is the proposed mechanism for the owner's no-refusal constraint, not an
extra quotation of the owner. It prevents ordinary first-come holders/copies or
late workspace registration from stealing setup admission. Reader-backed idle
is protected first, then unused setup headroom; only excess general idle is
reclaimable by general copies. S is an entitlement, not payload preallocation.
All slots/workspace are charged before retention; no per-packet descriptor growth.
Other holder caps remain ceilings/first-come within their general allowance,
not reservations. Optional extra copies/history are not the selected zero-copy
standard profile; admission must report their real requested working set and
never silently spend R/S. No automatic copy/chunk/drain or forced live eviction.

The single-packet necessary check is not the fragmented-record bound: on the
reviewed 64-bit 0.2 geometry, two 128 MiB frames cost 268,451,840 bytes
before W; 320 MiB leaves 67,092,480 bytes before workspace for the general side.
Do not hard-code that layout: derive R/S/W from actual 0.3 charges on each target,
including new attribution metadata, and prove the default W+R+S <= B. Defaults
must include enough slot/byte headroom, not simply increase the B constant.

Core B and tmats's 512 MiB owned ledger stay disjoint: held core backing is
charged once in core, attributed but not added to tmats-owned bytes. The proposed
combined accounted bound is now **320+512 = 832 MiB**, plus external overhead;
it is not a 512 MiB process cap. No tmats repository is changed by this plan.

## Slices (one independently reviewed PR each)

Each PR reports its exact head/checks, then freezes for review and owner merge;
no force push, merge/tag/publication or protection bypass by this maintainer.
Aim for about 300–600 lines; split implementation if necessary without deferring
an exposed API's essential safety/acceptance test. Keep CI/CodeQL job names intact
and satisfy required Analyze jobs/code-scanning merge rules. Heavy checks run in
bounded GitHub CI; light focused local checks, normally two build jobs.

| Slice | Scope | Required evidence before that slice can be accepted |
| --- | --- | --- |
| 1 — decision and plan (this PR) | Verbatim ADR first, then owner-aligned design/defaults/slices. | Docs/links/accounting examples checked; no runtime or default-change claim. |
| 2 — credit inventory and geometry | Per-buffer inventory/internal attribution; derive all byte charges; raise the 0.3 default B to 320 MiB, preserve H. | Independent exact/overflow/32-bit accounting, actual new default value, lazy zero-payload construction. Update legacy default-coalescing expectations for larger B; keep an explicit 256 MiB lowered-budget negative oracle. No public session-progress claim yet. |
| 3 — prepaid holder storage | Bounded accounts/fragment slots, metadata and block-descriptor reuse, zero-copy lease transfer with reader buffer preserved. Default slot geometry waits for the owner decision; stage incomplete session integration privately. | L2-HOT-008: O(1) unretained counter work under existing locks, no new lock/allocation; one hand-off lock. Atomic success/refusal leaves source intact, exact Drop/cancel accounting, zero warmed per-packet allocation and no replacement buffer; fragmented slot reuse. |
| 4 — enforced session and standard profile | Exclusive reader lane/R, protected W and setup headroom S, other-holder envelope, all constructor/legacy/coalescing paths. Expose the complete session API only with its guarantee. | **Mandatory single-packet and fragmented-record positive oracles below**, full general-side contention, idle/post-state invariants, L2-COA-010 / L3-BUD-008 (#28 legacy fairness versus session policy conflicts), bounded completion without holder returns. Owner fragmentation decision first; no deferral of either positive oracle. |
| 5 — qualification and integration stress | Reader/holder/pool reuse, coalescing, errors, deadlines/cancel and inventory integration; resource/performance controls. | L2-HOT-008: existing zero-warmed-allocation and four-worker burst tests, O(1) unretained counter/lock cost; exact recovery/tails; isolated RSS/Windows commit controls; execute the full-size default pair on Windows i686; read_strategy_bench informational, unchanged job names and no timing gate. |
| 6 — types 0.2 public migration | Adopt one published registry types ^0.2, defaults off; migrate public Rtc and reviewed PacketFacts adapter/coverage semantics. | Frozen schema, no guessed/lossy facts, consumer shared-type fixtures on MSRV, semver check from core 0.2 showing the intentional break, registry-only verified package. Complete-packet facts never fabricated from provisional chunk/drain reports. |
| 7 — candidate reconciliation | Requirements/API/migration/full coverage audit, version/lock, dated changelog/identical notes, package and org-standard unsigned dry run. | Exact-head CI, CodeQL, archived README/source verification; list any remaining gaps explicitly. Tag/publication stays a separate owner decision. |

## Required positive oracle 1: default maximum packet pair (necessary, insufficient)

`default_held_max_setup_then_max_packet_is_admitted` must use actual default
H/B/session/setup-holder limits, not a test-specific larger cap or descriptor
count. Generate two independent structurally standard-sized channel0/type01
setup packets of **134,217,728 bytes each** using scalar streaming source state,
with byte patterns/offsets known independently. No file-sized source Vec masks
reader memory. This proves structural memory admission, not TMATS payload validity.

1. Construct the default reader/session/holder with zero touched payload blocks.
2. Read the first maximum setup, hand off successfully without payload copy or
   replacement PacketBuf; keep it live and borrowable.
3. Read the next maximum packet completely while that setup is held, without a
   holder return or credit wait. Assert complete bytes/evidence, R preserved,
   used <= B, and no normal-capacity/slot/ceiling refusal.
4. Verify the first held setup's bytes remain intact. Drop it, then hand off the
   second using the same precharged slot. Repeat after warm-up with zero scoped
   descriptor/pool allocations and unchanged reader buffer identity/capacity.

Also run `default_setup_admission_survives_other_holders_at_ceiling`: fill the
default general allowance first and repeat admission, so the test kills a design
that merely raises B but lets other holders steal S. Exact-boundary/lowered-B,
H, holder cap and slot controls must produce typed refusals while normal defaults
still pass; do not relax defaults or label this valid case abnormal to pass CI.

## Required positive oracle 2: default fragmented record

After the owner decision, add `default_fragmented_setup_record_is_admitted` using
the resulting **actual defaults** and one multi-packet record assembled without
releasing earlier fragments. Verify independent DATA order/bytes/record completion,
every lease/slot charge, preserved reader buffer, zero warmed allocations and the
next maximum packet progressing with the complete record still held. Use independent
start/continuation/end control fixtures for **one record**, not separate records
or early fragment release. The test driver models record assembly; core must not
add TMATS content parsing to decide pool admission.

- Include 256 small 4 KiB text fragments (1 MiB record): it exposes the old one-slot
  assumption. Mixed tiny/multi-block fragments and exact slot/charge boundaries
  must also be covered; do not rely on DATA size as the capacity oracle.
- Include the 600-fragment (2,457,600 text bytes) case as a **positive default test
  if the original all-conforming guarantee is retained**. It cannot pass with
  the current full-block retention layout/B=320 MiB; a test declaration is not
  an implementation proof. Until resolved, this is the design counterexample,
  not a passing or ignored-positive claim.
- If choice A narrows the guarantee instead, the new ADR must explicitly authorize
  the fragment/charge bound. Test its default F_max/K_max positive boundary and
  report conforming beyond-bound cases as outside-profile, never malformed.
- Run with other general retention at its permitted ceiling to prove S cannot
  be stolen. No test-specific extra slots/budget, hidden copy, or deferred fragment
  release may turn an otherwise failing default case green.

## Platform execution and memory sensitivity

Slice 4 explicitly executes the **real-size 128 MiB held + 128 MiB next pair**
in the existing Windows i686 functional job as a separate ignored-test invocation
(`--ignored --exact --test-threads=1`), with watchdog-bounded completion. It is not
replaced by reduced geometry. The same real-size functional oracle runs on the
64-bit OSes; i686 still gains **no RSS gate**. Fragmented fixtures run functionally
on i686 too; all geometry/charges are derived per target.

Measure prebuilt isolated core processes; generation/compilation are outside:

| New 0.3 case | Expected touched storage | Proposed ceiling / sensitivity |
| --- | --- | --- |
| Pair only, no general retention filled | Two 128 MiB frame buffers plus actual W/runtime; R/S entitlements are not extra touched pages. | Start at **288 MiB**, justified against measured baseline/metadata, not B+16. A temporary extra **64 MiB touched unbudgeted copy must fail this gate**; restore it after proof. If W materially changes, review the evidence instead of silently widening the gate. |
| General-side stress | Pair plus a genuinely filled/touched permitted general allowance; assert byte counts/accounted usage near B. | **336 MiB = B+16 MiB** only for this separate near-320 MiB working set, with measured process margin. A virtual entitlement alone does not justify the larger ceiling. |
| Fragmented record | Depends on the owner-selected retention mechanism/charged bound, not DATA alone. | Set a separately reviewed touched-storage ceiling after the design decision; do not reuse 336 MiB to conceal per-fragment amplification. |

Windows also measures commit. Keep capture's 32 MiB and whole small-case 12 MiB
gates intact. Retain fixed-budget legacy cases and explicit lower-limit controls;
reconcile the approved larger default, not unrelated assertions. Mutants must
prove accounting/ceiling sensitivity; no runtime result is claimed by this plan.

## Release and coordination

Order: **types 0.2 -> core 0.3 -> tmats 0.1**. Types schema/publication precedes
core's registry-only packaging; implementation can overlap. Update tmats ADR-0036
prerequisites to types 0.2/core 0.3 on adoption, without changing its zero-copy
choice. This PR records that coordination need, not a cross-repository edit.
No publication without the owner's go-ahead; approved design/defaults are not an
approval to tag or publish either core 0.2 or core 0.3.
