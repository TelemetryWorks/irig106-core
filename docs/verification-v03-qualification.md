# Core 0.3 slice 5: resource/platform/performance qualification

Base main 60e7139 (merged #39). No library/API/default/read-strategy/dependency
change. Qualification does not authorize a tag, publication or merge. Candidate
reconciliation (slice 6) still owns the complete coverage/semver/release audit.

## Executed protocol oracles

Four bounded worker queues hold four packets each behind explicit ready/release
gates. While all 16 remain held, the ordered ProtectedReader reads a seventeenth
packet without any holder return. Four bursts verify per-channel FIFO routing,
independent payload index/offset, complete delivery, A=R, 17 physical blocks and
zero credit waits. After the first warm burst, scoped counting allocators cover
read/transfer and worker DATA borrow/clear operations: zero allocations; cold block
allocations stay at 17. Channel/harness operations are outside the counted scopes.
Receives/joins and the outer test have watchdogs; scheduling speed is not the oracle.

A separate worker holds a DATA borrow across pool cancellation and reader Drop.
The bytes remain valid; after the worker drops the owner, A/C/R/allocated all reach
zero and used returns to cold. This pins ownership and credit return, not a promise
to preempt blocking input or allocator operations.

The copy-out driver consumes **600 x 4 KiB ASCII DATA fragments**, verifies sequence
wrap/offset/order, and copies them into a separately admitted **3 MiB** document.
Core holds exactly one block throughout; C=0 and cumulative cold allocations=1.
The caller closes this known synthetic record before requesting the next packet;
no subsequent bytes enter the document. The light test uses a 28-byte next frame;
CI explicitly uses the real **128 MiB** next frame on all 64-bit OSes and Windows
i686. This is opaque setup DATA transport/copy-out, **not a TMATS parser, CSDW or
wire-level record-closure/conformance oracle**. Those semantics remain tmats-side.
The independent document/metadata bound is not added again to core B.

Tests-first ca96085 pins concurrency/cancellation and initially fails the new
resource-policy contract with KeyError before budget-stress exists. Three temporary
mutants are killed by runtime assertions and restored: eager ordinary-return
trimming, per-transfer descriptor allocation, and DATA copy-out including headers.
These focused controls are not exhaustive mutation coverage.

## Whole-budget memory/commit probe

The CI-only isolated `budget-stress` process explicitly coalesces 64+64+63 MiB,
then a bounded small packet chosen from the remaining general allowance. With C
still live, it reads the full 128 MiB reserve. Actual used reaches B within 0–3
bytes; A=R, idle=0, C=coalesced. It fills/reads every payload byte, and raw live
payload exceeds B−1 MiB: this is **near-320 MiB touched storage**, not a virtual
entitlement count. Dynamic remainder sizing uses observed per-target workspace,
lease and copy charges, not historical 64-bit constants.

Ceiling **336 MiB = B+16 MiB** allows process/allocator margin. Existing pair
288 MiB, capture 32 MiB, whole-small 12 MiB and other ceilings are unchanged.
A throwaway extra touched 32 MiB control must fail this gate, then be removed.
Unix measures peak RSS; Windows checks working set/private/peak commit. i686 is
functional-only: there is no new 32-bit RSS/commit gate. RSS sees touched resident
pages, not unused reservations; these are scoped regressions, not an OS-OOM guarantee.
Exact-head measurements, control run and discarded control sha are recorded in the PR.

## Informational actual-reader comparison

`protected_reader_cost_benchmark` reuses the bounded file harness for legacy and
owning protected **actual hybrid** readers, matched policy, sizes 28/400/4096/
65536/524288. CPU model/compile-time features, source read calls, calibrated Linux
read syscalls, packets/s and decimal MB/s are logged. Three alternating samples;
large cases aggregate 16 passes. Construction/generation/cold block initialization
are excluded, EOF included. Common enum-dispatch/evidence work remains in the timed
harness. Fixtures declare no data checksum; both modes must report Absent.
This is synthetic warm-cache transport, not disk/live-network/heavy-decode evidence.
No timing gate or change to read strategy/cutoff/geometric refill is authorized.

## Remaining release-candidate work

After independent review/merge, slice 6 reconciles requirements/API/migration,
full coverage including old partial-verification gaps, semver/public dependency,
version/lock/CHANGELOG/dated notes, extracted package/README and unsigned publish
path. Actual OS overcommit/OOM, undetectable same-size StableSource mutation,
real recorder/decoder/live-UDP workload performance, and tmats semantic closure
remain outside this synthetic qualification. Types 0.2 is already published;
release order stays types 0.2 -> core 0.3 -> tmats 0.1, with owner publishing approval.
