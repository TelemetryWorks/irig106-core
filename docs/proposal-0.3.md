# Core 0.3 design: types 0.2 and protected reader reserve (option 2)

Owner **setup copy A**, 2026-11-29, [verbatim ADR 0002](adr/0002-setup-copy-a-core-0.3-scope.md),
supersedes option-5 implementation scope in [ADR 0001](adr/0001-core-0.3-reader-reserve.md).
Tmats copies **setup text only** into its own budget; core now needs only the
public types 0.2 migration and option 2's enforced reader reserve/per-buffer
inventory. See [the revised slice plan and 256/320 MiB comparison](plan-0.3.md).
No implementation or current default/version/dependency changes in this docs PR.

## Scope and alternatives

| Option | Current status |
| --- | --- |
| 1 — snapshots/watermarks only | Insufficient: racy apparent headroom does not protect reader progress. |
| 2 — protected reserve + per-buffer inventory | **Selected for core 0.3.** Aggregate admission preserves R; consumers account their own retained buffers, without core per-holder ceilings. |
| 3 — setup copy-out | **Selected on the tmats side for setup text only.** Existing explicit chunk/packet views can feed admitted document storage. This amends ADR-0036 only in that scope. It is not permission to copy other payloads or select automatic fallback. |
| 4 — separate pools/other copies | Not selected; other payload copying still needs its own authority. |
| 5 — core holder accounts/ceilings/prepaid holder slots | **Future option only**, not part of 0.3. Requires separate design/approval, including record-fragment capacity/metadata bounds if used for whole-record retention. |

Fragmentation is no longer solved by pinning every setup packet in core: 600 tiny
fragments previously pinned about 300 MiB of blocks before reader/workspace.
Tmats now releases core views as text is copied into its own admitted document.
No conforming record is silently reclassified as abnormal and no fragment cap is
inferred. Tmats must bound document and provenance metadata and handle provisional
abort/rollback. Core does not acquire TMATS parsing or record-assembly semantics.

## Proposed minimal API boundary

Illustrative names, not implemented methods; new policy/evidence uses constructors,
builders and non-exhaustive types. Keep shared framing and complete-packet facts.

```text
PacketBuf::credits() / CoalescedPacket::credits() -> CreditInventory
ProtectedReader::stream(source, policy, pool, ReserveLimits::default()) -> Result<...>
ProtectedReader::next_packet(deadline) -> Result<Option<WholeEvent>, Error>
ProtectedReader::packet() -> Option<&PacketBuf>
ProtectedReader::try_transfer_into(&mut prepared_empty_receiver) -> Result<(), PoolError>
ProtectedReader::stats() -> ReserveStats
```

Register and protect the reader's reusable PacketBuf/descriptors/read-ahead/scratch
up front. A future zero-copy consumer supplies an empty, pre-registered receiver
with prepaid descriptor capacity. Move only leases/metadata into it; the reader
keeps its own empty buffer/capacity. Transfer preflight is atomic; refusal leaves
the complete reader packet unchanged. Never require a replacement constructor
when C is full. This is aggregate reserve enforcement, **not** a holder service:
no holder IDs/ceilings/slot registry or default setup entitlement S in core 0.3.
Ordinary tmats setup-copy processing does not need this retained-packet transfer.

Inventory distinguishes valid DATA/frame bytes, full pinned block capacity,
lease/control charge and workspace. A small DATA borrow may pin a full block.
Consumers sum their own snapshots; snapshots do not authorize allocation.
Receiver preparation/workspace must be charged before hand-off; late constructors
cannot take the protected reader workspace or R. Rust borrows prevent premature
reuse; returning/clearing transfers credits once. No hidden copies or reallocation.

## Aggregate reserve and progress

```text
B = total core budget; W = charged control/workspace including protected W_reader
R = reader entitlement; A = reader in-use credits (admitted frame need <= R)
C = all non-reader live block/copy credits; I = idle capacity
actual_used = W + A + C + I <= B
free_for_C = B - W - max(R, A) - C     // checked, atomic admission
idle_backing_R = min(I, max(R - A, 0)); only other idle is generally reclaimable
```

Default R covers H's rounded block/lease cost; this is virtual entitlement, never
a Packet-Length allocation. Idle backs R first; reuse it or allocate fallibly as
bytes arrive. General transfers/copies/constructors cannot spend R. An admitted
reader frame completes without waiting for non-reader credits after the prior
frame is returned/transferred. A transfer that would make W+R+C exceed B must
refuse **before** taking the packet, preserving reader progress. This is not an
unconditional promise to accept every future holder working set.

Preserve **L2-COA-010/L3-BUD-008 and #28** in legacy mode: only block-credit
waiters gate copies; WouldBlock never evicts idle, and queued assembly permits
do not gate copying. A protected reader has exclusive compatible assembly use;
second/legacy-incompatible assembly requests are typed conflicts. Coalescing
stays explicit/non-waiting/old+new charged to C, never R. No per-holder fairness
policy. Cancellation/deadlines stay cooperative, not preemption of blocking I/O,
allocator faults or callbacks. Lower progress bounds need explicit admission
limits; one-block R cannot promise arbitrary H-sized frames.

## Budget and performance choices

Owner 2026-11-29 selects **keep 320 MiB** ([ADR 0003](adr/0003-keep-320-mib.md));
the 256 MiB proposal is not adopted. See [the comparison](plan-0.3.md#approved-default-budget--keep-320-mib)
for rationale. Setup text is outside core B, so 320 is retained for future
maximum-packet zero-copy admission and legacy explicit maximum-setup coalescing,
not because copying setup text requires a larger reader pool.

On reviewed 64-bit 0.2 geometry, R=134,225,920: 256 MiB leaves 134,209,536-W for C
but is 16,384+W bytes short of another max packet; 320 leaves 201,318,400-W and
fits that pair with 67,092,480-W spare. Derive future layout charges per target.
Keeping 320 also makes the existing **legacy** explicit maximum-setup coalescing
admissible: old blocks plus contiguous payload need 268,443,648 bytes before
owner metadata/workspace, already 8,192 over 256 MiB. See the plan's owner table;
setup-copy A does not need coalescing; the owner nevertheless retains the
320 MiB default. No new copy fallback is authorized.

Core backing is charged once in core B; copied setup text and other tmats-owned
allocations belong to its separate ledger. Combined accounted bounds are
**768 MiB at B=256** or **832 MiB at B=320**, plus external overhead, not a single
512 MiB process cap. Reader reserve protects capacity; no OS-OOM guarantee.

Under **L2-HOT-008**, unretained packets add O(1) counter work under existing
per-block locks, no new lock/allocation; lease transfer adds one atomic hand-off
lock, no payload copy. Verify zero warmed allocations, four-worker reuse and
read_strategy_bench informationally, no timing gate. Tests must cover prepared
receiver reuse, full general pressure, idle accounting, source/tail/cancel errors,
32-bit limits and actual budget/reserve-stealing mutants. These are planned checks,
not performance/progress results from unimplemented APIs.

## Public dependency, release order and future option 5

Rtc is public through re-export/header accessors; moving from types ^0.1 to
one **types ^0.2**, defaults off, is a breaking **core 0.3**, not 0.2 patch.
Start after verified crates.io 0.2.0 package/index/checksum, then use the published
registry API. Freeze/inspect PacketFacts before mapping structural evidence;
never guess fields, erase uncertainty or promote provisional reports to complete
facts. Test shared identity/semver/MSRV/package behavior. Order remains
**types 0.2 -> core 0.3 -> tmats 0.1**, with separate owner publishing go-ahead.

Future option 5 could add core-enforced holder ceilings/paid slots to option 2.
It is **not** 0.3 work: it needs independent approval, default fragment/charge
proof if retaining multi-packet records, metadata precharging and admission/fairness
rules. The previous S/F_max/K_max scheme is not quietly retained in this scope.
Tmats separately updates ADR-0036 for setup-copy A and its prerequisite to core
0.3/types 0.2; no tmats repository edit or general zero-copy override occurs here.
