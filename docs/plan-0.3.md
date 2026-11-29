# Core 0.3 reviewed-slice plan

Owner decision: [ADR 0001, verbatim](adr/0001-core-0.3-reader-reserve.md), accepted
2026-11-29. Direction: option 5, memory A, types 0.2. This plan proposes the
engineering detail/tests for review; no implementation, current defaults,
manifest or publishing settings change in this PR. The [design](proposal-0.3.md)
retains the zero-copy hand-off, precharged descriptors and credit invariants.

## Binding acceptance boundary

Core 0.3 defaults B to **335,544,320 bytes (320 MiB)**, H to 134,217,728 (128 MiB).
One maximum held setup and the next maximum packet must be admitted at defaults,
without a holder byte/slot refusal, replacement-buffer allocation, eviction/copy
of the held setup, reserve theft or waiting on holders. Smaller ordinary setups
must work too. Refusal is not an acceptable default workaround for this case;
abnormal input and explicitly caller-lowered limits retain typed refusal paths.
The owner has not authorized changing payload meaning or publishing anything.

The standard-profile promise bounds retained setup storage to **one setup at a
time**, while another frame may be in flight. Replacing setup returns the old
held setup before handing off the new one. Recording conformance alone cannot
bound arbitrary caller-retained histories/copies; do not mislabel conforming
input as abnormal to excuse a broken default profile. Operational source errors,
cancellation and allocation/OS failures are separate from capacity refusals.

## Proposed default admission profile (review before implementation)

R covers the maximum next frame's rounded blocks/leases; W includes protected
reader workspace and precharged holder descriptors. The default setup holder
has at least one reusable slot, descriptor capacity for H, and a retained-byte
ceiling sufficient for a maximum setup's *charged capacity*, not just DATA bytes.
All these defaults must be exercised without supplying custom limits in tests.
The default standard profile has one setup holder; additional holders are explicit
caller registrations within the general allowance, never competition for S.

R alone is insufficient if other holders can consume all B-W-R. Protect setup
headroom S inside the non-reader side, with S covering one maximum held setup.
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

On the reviewed 64-bit 0.2 geometry, two 128 MiB frames cost 268,451,840 bytes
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
| 3 — prepaid holder storage | Bounded accounts/slots, metadata and block-descriptor reuse, zero-copy lease transfer with reader buffer preserved. Stage incomplete session integration privately. | Atomic success/refusal leaves source intact, slot-full/byte-cap/wrong-pool checks, exact Drop/cancel accounting, no replacement constructor or allocation per warmed retained packet. |
| 4 — enforced session and standard profile | Exclusive reader lane/R, protected W and setup headroom S, other-holder envelope, all constructor/legacy/coalescing paths. Expose the complete session API only with its guarantee. | **Mandatory real-size default worst-case test below**, full general-side contention, idle/post-state invariants, #28 legacy fairness versus session policy conflicts, bounded completion without holder returns. No deferral of the positive test. |
| 5 — qualification and integration stress | Reader/holder/pool reuse, coalescing, errors, deadlines/cancel and inventory integration; resource/performance controls. | Four-worker/warmed allocator tests; exact recovery/tails; RSS/Windows commit control on the real library; 32-bit functional coverage; informational read_strategy_bench with unchanged names/no timing gate. |
| 6 — types 0.2 public migration | Adopt one published registry types ^0.2, defaults off; migrate public Rtc and reviewed PacketFacts adapter/coverage semantics. | Frozen schema, no guessed/lossy facts, consumer shared-type fixtures on MSRV, semver check from core 0.2 showing the intentional break, registry-only verified package. Complete-packet facts never fabricated from provisional chunk/drain reports. |
| 7 — candidate reconciliation | Requirements/API/migration/full coverage audit, version/lock, dated changelog/identical notes, package and org-standard unsigned dry run. | Exact-head CI, CodeQL, archived README/source verification; list any remaining gaps explicitly. Tag/publication stays a separate owner decision. |

## Required positive oracle: default maximum pair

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

Run the full-size oracle in CI when slice 4 exposes the API; measure the isolated
core process, with generation/compilation outside it. For the new **0.3 default
pair/stress case only**, propose ceiling B+16 MiB = **336 MiB**, justified as at
most the 320 MiB accounted working set plus process/allocator margin. A one-off
unbudgeted-extra-frame mutant must trip accounting or the ceiling, then be removed.
Do not raise capture's 32 MiB or existing whole small-case 12 MiB gates. Keep
explicit fixed-budget legacy 0.2-style cases; reconcile behavior changes caused
by the approved larger default rather than silently widening old assertions.
Windows also measures commit; i686 is functional coverage, not a new memory gate.

## Release and coordination

Order: **types 0.2 -> core 0.3 -> tmats 0.1**. Types schema/publication precedes
core's registry-only packaging; implementation can overlap. Update tmats ADR-0036
prerequisites to types 0.2/core 0.3 on adoption, without changing its zero-copy
choice. This PR records that coordination need, not a cross-repository edit.
No publication without the owner's go-ahead; approved design/defaults are not an
approval to tag or publish either core 0.2 or core 0.3.
