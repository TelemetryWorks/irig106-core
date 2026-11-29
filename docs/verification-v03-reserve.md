# Core 0.3 slice 3: reserve accounting primitives

Base: merged #37, main aacc185; owner keeps 320 MiB (ADR 0003, #36).
No holder accounts, quotas, setup entitlement, protected-reader public constructor,
receiver transfer or publishing. Those integration/qualification checks are next
slices, not credited by this private unit model. Historical 0.2 records are unchanged.

## Reproduction and tests first

Before implementation, retained_general_block_can_stall_an_unprotected_reader
passes: with a two-block pool, one held general block leaves a later admitted
two-block assembly at WouldBlock. This reproduces the credit stall without a hang.
Commit a7df89c adds reserve and inventory oracles before implementation; missing
reserve_reader/PolicyConflict/PoolStats fields fail compilation (E0599/E0609).
This is not evidence of an implemented end-to-end protected reader.

## Accounted boundary

W includes fixed control plus registered descriptors/read-ahead/scratch; A is
outstanding reader block charge, C is outstanding general block/copy charge, I is
idle. Actual W+A+C+I<=B; virtual W+R+C<=B, A<=R. Idle backs R first, never counted
twice. R is entitlement, not an allocation or touched memory. General admissions
are non-waiting and cannot consume R. Private legacy/second-reader conflicts are
typed PolicyConflict; #28 legacy credit-waiter priority remains unchanged.

The per-block class bit changes charged geometry: UNIT=BLOCK_BYTES+size_of::<PooledBlock>(),
derived per target; no historical 524,320-byte constant is reused. At the default
335,544,320-byte B, control/lease charges allow 639 blocks. Neither R nor buffers
are allocated from declared P. Cold allocation remains outside the pool lock;
claimed reader/general credits roll back on failure/cancel. Registration Drop
retains entitlement until both assembly and reader blocks have returned, avoiding
a live-block reclassification or replacement-registration race.

CreditInventory reports valid frame/DATA bytes separately from full pinned payload
capacity, lease metadata and permanent owner workspace. Empty PacketBuf retains
workspace; coalesced copies own separately charged bytes. Snapshots are O(1), no
allocation/lock, not allocation grants; sum distinct owners once. Shared/idle
storage remains in PoolStats, which also exposes virtual R and actual A/C.

## Executed local controls

The workspace run passes 165 Rust tests plus 33 doctests. Clippy with warnings
as errors and the workspace/resource-policy scripts pass. Six temporary mutants
are killed by runtime assertions: workspace spending R, copy feasibility omitting R,
copy admission spending R, registration ignoring live general credits, registration
Drop retiring with live reader blocks, and failed allocation leaking A. All are
restored; this focused set is not exhaustive mutation coverage. Heavy maximum-size
oracles were not run locally; exact-head CI evidence is recorded in the PR.

## Oracles and limits

Private tests cover lazy R, exact W+R+C=B, one-byte-short and usize overflow,
existing general saturation, idle reuse, no failed-copy eviction, constructor/copy
reserve theft, typed conflicts, outstanding-lease retirement, fallible allocation
rollback and cancellation during unlocked allocation. The latter uses a five-second
watchdog, with stats/cancel inside the allocation callback to prove the mutex is free.
No wait is introduced on a protected block path; no new lock acquisition is added
to unretained per-block work (L2-HOT-008). Public frame/copy/empty inventory fixtures
and the warmed allocation test include snapshot calls; the existing four-worker
burst test remains the steady-state reuse oracle.

CI runs the real 128 MiB setup at default B with successful explicit coalescing,
then the same source with caller-lowered B=256 MiB and BudgetTooSmall. This is
legacy behavior, not protected-session coalescing or a pair-progress proof.
Existing capture 32 MiB / whole-small 12 MiB and other resource gates are unchanged.
Heavy memory/platform checks run in CI, not locally. New module inventory is
included in package verification. Exact-head run IDs and executed checks go in
the PR; no tag-only job or publication is authorized.

Still unverified here: owning reader/workspace registration and prepared-receiver
transfer, protected source-copy attribution, H-rounded default R and positioned
reserve-bound refusals, real max-held/max-next default pair, fragment-driver and
full-session concurrency/RSS/performance controls (slices 4/5), final 0.3 release
reconciliation. The ordinary WholePacketReader does not yet guarantee progress
while callers retain prior packets. Narrow dead-code expectations mark only the
private integration entry points until slice 4; no unsafe/dependency change.
