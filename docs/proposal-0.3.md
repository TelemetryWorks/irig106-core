# Core 0.3 proposal: held credits, reader progress and types 0.2

Design only, 2026-11-29; baseline core 0.2 / main 054d625. Owner Q22 needs
held-credit inventory and protected ordered-reader progress. The assignment states
that types 0.2 PacketFacts is unpublished. No implementation, dependency/version
bump or release authorization is made here; existing 0.2 behavior stays unchanged.

## Options and recommendation

| Option | Benefit | Limitation |
| --- | --- | --- |
| Per-PacketBuf snapshot + caller watermark | Small API; shows what retained DATA pins. | Other holders/copies/constructors can consume apparent headroom; no guaranteed reserve. |
| Separate pools / explicit copy | Isolation with simpler accounting. | Holding a reader-pool buffer still pins it; isolation requires copying into separately bounded storage, with old+new cost. |
| One pool, bounded holder accounts + exclusive reader reserve | Zero-copy hand-off, accurate ownership and enforceable progress. | Requires atomic attribution/admission across all allocation paths. |

**Recommend the third**, including per-buffer snapshots. Keep separate-pool
copying as an explicit alternative, never automatic fallback. Core supplies
accounting/capabilities; tmats owns retention/eviction, setup closure and queues.

## API sketch and invariant (Q22)

Illustrative names, not existing APIs; new policy/stats types use constructors,
builders and non-exhaustive evidence:

```text
PacketBuf::credits() / CoalescedPacket::credits() -> CreditInventory
pool.progress_session(ProgressLimits, HolderLimits) -> Result<ProgressSession, PoolError>
session.try_reader() -> Result<ReaderBudget, PoolError>    // exclusive ordered-reader capability
session.holder(byte_cap) -> Result<HolderBudget, PoolError>
holder.try_retain(PacketBuf) -> Result<HeldPacket, (RetainError, PacketBuf)>
holder.try_coalesce(&HeldPacket, deadline) -> Result<HeldCoalesced, PoolError>
HeldPacket::data_spans() -> borrows of this owned packet
holder.stats() -> HolderStats                            // own held/limit
session.stats() -> ProgressStats                         // protected/free/in-use
```

A DATA span pins **whole block capacity and lease overhead**, not DATA length.
Inventory separates valid bytes, payload capacity, lease charge and attributable
workspace. Shared control is not charged per packet. Retention enforcement counts
block/coalesced leases; registered reader/buffer/holder workspace is separately W.
Own HeldPacket, then borrow spans; release/move while borrowed is rejected by safe
Rust. Wrappers must not expose an uncharged owning buffer. Cloned handles share
one account, not duplicated credits. Snapshots are diagnostic: try_retain checks
pool identity, holder cap and reserve atomically, returning ownership on refusal.

Let B be aggregate budget, W committed control/workspace, R protected reader
entitlement, C all non-reader live credits. Enforce **W + R + C <= B**. R covers
charged block-rounded capacity/leases for one maximum deliverable frame; scratch,
read-ahead/descriptors are W. Pool accounting computes feasibility, not caller
arithmetic. Idle capacity remains charged and is reusable/evictable; reservation
is an entitlement, not additional storage or preallocation from declared P.
Actual growth remains fallible and receive-driven with one provisional block.

After successful hand-off, a frame moves from reader attribution to C while R is
preserved. Clearing/Drop returns credits exactly once. Guarantee capacity for the
**next admitted frame after hand-off or return of the previous frame**. Before
then, the delivered frame still occupies R; recursively reading while retaining
it unclassified is not covered. Failed hand-off returns the frame: consume/release,
explicitly copy within a separate budget, or stop; never wait holding reader input
for retention credits. No thread-ownership inference or automatic eviction/drop.

Recommend R covering H. A smaller explicit progress bound must also constrain
that reader's whole admission: one block cannot guarantee an arbitrary H-sized
packet. Unsupported frames get typed positioned refusal, not automatic chunks/
drain. At H=128 MiB/B=256 MiB, a held maximum setup plus the next maximum frame
needs **more than 256 MiB including W/leases**: reject that configuration/hand-off,
or explicitly raise B/reduce retention or admission. This does not change defaults.

Bound holder count/metadata and charge registration fallibly. Constructors cannot
increase W at R's expense; coalescing stays non-waiting, old+new charged to the
holder/general side, never R. Legacy/unclassified allocation and assembly APIs
must not bypass the reserve or steal its reader permit: reject incompatible use
with a typed policy conflict while the session is active. Start without an
incompatible assembly. A second reader needs another reserve/scheduling contract,
not this guarantee. Caller decoder/output state needs separate bounds. Deadlines/
cancellation stay cooperative; blocking I/O/callbacks, allocation failure and OS
OOM/CPU starvation are outside a capacity-progress guarantee.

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
Recommend the last so tmats/validator share its Rtc/PacketFacts identity. Preserve
raw uncertainty/ranges/integrity coverage where the final schema supports them;
unsupported/lossy mapping needs an explicit outcome. Exact adapter shape is a
review prerequisite; no payload interpretation moves into core.

## Sequence and qualification

Release order: **types 0.2 -> core 0.3 -> tmats 0.1**. Freeze/review/publish types
first; core implementation can overlap, but core's verified package/dry run must
resolve published registry types 0.2, without path/git substitutes. Then qualify/
publish core 0.3 before tmats 0.1 package verification. Validator aligns to the
same family; its release is separate. Every publication needs owner authorization.

After design approval, slice inventory/holder attribution, enforced reserve, then
types/facts integration. Test exact-fit/one-byte-short limits, atomic hand-off/
refusal/Drop/cancel, stalled multiple holders while the reader completes its H-sized
frame, constructors/legacy assembly/coalescing bypasses, idle reuse, checked 32-bit
accounting and zero warmed allocations. Use watchdogs and RSS/commit controls that
kill reserve-stealing/unbounded-retention mutants without raising existing gates.
Semver-check core 0.2 -> 0.3 and compile consumer identity/facts fixtures on MSRV.
No source, manifest, current release notes or policy is changed by this proposal.
