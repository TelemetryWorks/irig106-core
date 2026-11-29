# Core 0.3 slice 4: owning protected reader

Base merged #38 (43257f5). Types 0.2 and B=320 MiB are already approved.
Tests-first commit 1513f49 fails E0433 for missing ProtectedReader/ReserveLimits.
This slice integrates existing framing/admission; no payload interpretation,
per-holder quotas, implicit copying/draining/chunking or release authorization.

ProtectedReader owns its PacketBuf and WholePacketReader, charging their permanent
workspace/control before R. ReserveLimits defaults to ceil(H/BLOCK_BYTES); an
explicit block bound refuses larger frames, positioned at the validated header.
Reader assembly is non-waiting within R. Prepared receiver transfer validates
empty/same pool/capacity, then preflights W+R+C+q under one lock, reclasses leases
and moves metadata/descriptors without payload copy/allocation. Reader workspace
stays in place. Refusal changes neither owner. Protected-source coalescing counts
source blocks inside R, copied bytes in C; general sources still pay old+new.

Capacity progress does not promise source liveness, allocator success or arbitrary
retention. Cooperative checks use an atomic cancel signal and clock at read/retry
boundaries and before commitment, no new mutex acquisition per body read. Blocking
I/O, source callbacks/probes, allocator/page faults cannot be preempted. Errors
other than positioned size refusals remain terminal. Existing legacy/capture
behavior and #28 fairness are preserved; no change to the hybrid strategy.

Oracles cover pending-read-ahead next-header probe/restore, exact EOF, SourceChanged,
NoCompletePacket, recovery/tail offsets, Interrupted cancellation and expired
deadline, full general copy pressure, receiver/source preservation, nonempty/other
pool receivers, derived R for non-block-aligned H, construction rollback, and
zero warmed allocation through repeated reader/receiver reuse. The pointer oracle
checks payload storage is moved intact. Existing four-worker tests remain; broader
session concurrency/performance qualification is slice 5.

Eight temporary runtime mutants are killed locally: R rounded down, hand-off
spending R, omitting W, ignoring current C, keeping reader flags, keeping A,
protected-source double charging, and legacy assembly used by the protected path.
All are restored; this focused set is not exhaustive coverage. Local clippy,
workspace/resource contracts and release-control tests pass. Exact-head CI and
archive/memory evidence are recorded in the PR.

The CI-only real-size oracle generates two independent 128 MiB packets without a
recording Vec, holds the first, and reads the second with zero credit wait and
512 live blocks at default B. It checks both payload patterns, offset and A/C/R
charges. At caller-lowered 256 MiB, transfer gets BudgetTooSmall, reader intact.
Run explicitly (--ignored --exact --test-threads=1) on all three 64-bit OSes and
Windows i686. The i686 invocation is functional, not a new i686 memory gate.

A separate isolated pair probe touches two 128 MiB payloads with a **288 MiB**
64-bit RSS/private-commit ceiling: payload 256 MiB +32 MiB runtime/allocator/W
margin, not B+16. Existing capture 32 MiB/whole small 12 MiB and other ceilings
are unchanged. A throwaway extra touched 64 MiB control must trip it in CI and
be discarded; run IDs/results and focused mutants go in the PR. RSS sees touched
resident pages, not unwritten reservations; no universal OOM or process-cap claim.
Heavy pair/memory runs are CI-only. Package verification includes the new reader
module/tests; privileged release jobs remain skipped on this development PR.

Not yet earned: full concurrent protected-worker/fragment-driver qualification,
whole-budget stress and performance comparisons under the new owning API, OS-OOM
behavior, same-size stable-source mutation without a changed stamp, and final 0.3
release/coverage reconciliation. Those remain slices 5/6, not hidden by this pair.
