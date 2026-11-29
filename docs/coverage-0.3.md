# Core 0.3.0 coverage audit and release-candidate boundary

Audited 2026-11-29 from main cf50961 (reviewed #40 cd7e32f merged), plus this
release-preparation PR. This is a complete requirement-ID/source/oracle inventory,
not a measured line/branch percentage, exhaustive mutation result or full IRIG
conformance certificate. Candidate execution/package/semver run IDs and extracted
README/archive checks are recorded in the PR at its exact head. Historical runs
below remain historical; they do not count as new-version execution. No tag or
publication is authorized. [The 0.2 audit](coverage-0.2.md) is preserved unchanged.

## Modes, defaults and dependency closure

| Path | Storage / outcome | Checksum / inventory |
| --- | --- | --- |
| Retained PacketReader capture | Caller DATA cap, fixed framing metadata/read buffer; independent of declared P. No complete-frame payload retention required. | Absent/NotChecked; complete Event can be observed once. |
| WholePacketReader + PacketBuf | Received bytes in 512 KiB pooled blocks; one bounded provisional block; complete frame only. | ON by default, opt-out NotChecked, mismatch evidence; complete PacketInfo observed once. |
| ProtectedReader | Owns/reuses its buffer/workspace; virtual R defaults to H-rounded charged blocks. Complete frames use non-waiting reserved credits; explicit transfer into prepared receivers preserves R. | Same complete PacketInfo/facts; no holder accounts or automatic copy. |
| coalesce_until | Explicit old blocks + independent complete-frame copy/metadata charged simultaneously. Never automatic; check contiguous() first. | Preserves original info; original/copy are one observation. |
| drain_next | Explicit omission through fixed 4 KiB scratch, even above whole H/B/target storage limits. | Absent/NotChecked; never PacketInfo/inventory credit. |
| next_chunks | Explicit fixed 4 KiB callback borrows; Begin/Chunk provisional, Abort invalidates, returned End commits. | Incremental checksum ON/opt-out; End remains distinct from complete PacketInfo/inventory. |

Whole defaults: H = 134,217,728 bytes, B = 335,544,320 bytes, read-ahead = 65,536,
strict small-body cutoff = 4,096 after primary; no default recovery cap, legacy
setup extension or non-seekable oversoft opt-in. Ordinary standard-sized packets
(P <= 524,288) are contiguous; max setup uses 256 blocks. Default B admits at most
639 blocks before additional workspace charges, not 640. Explicit maximum-setup
coalescing can fit at B=320 MiB when other owners leave room; caller-lowered
B=256 MiB still returns BudgetTooSmall. Protected R is not double-counted as source.

R is virtual entitlement, never preallocation: W+A+C+I<=B and W+R+C<=B, A<=R.
Idle backs R first. Prepared receiver transfer moves q from A to C only after
W+R+C+q<=B succeeds; no replacement reader constructor/allocation is required.
Wrong/nonempty receiver, impossible transfer, temporary general pressure and
cancellation all preserve the source. Capacity progress within R does not promise
arbitrary retention, source liveness, allocator success or semantic setup closure.
PacketBuf/CoalescedPacket CreditInventory snapshots distinguish valid DATA/frame
lengths from pinned capacity, leases and permanent workspace; they do not grant
credits. Core B and tmats's separately owned ledger must not overlap.

Pools warm lazily and ordinary returns retain the warmed high-water set within B;
large-return/explicit pressure trim targets eight idle blocks, not every return.
B accounts core storage/control, not allocator-private overhead, source adapters,
thread stacks, inventory maps or caller queues/context/output. Those need bounds.
Checksums are arithmetic integrity evidence, not authenticity or payload meaning.

`Cargo.toml`, Cargo.lock and src/lib.rs establish one library registry dependency:
**irig106-types ^0.2**, defaults off, locked to published **0.2.0**, checksum
61da023e3fbd8212095e55be1fbff57ee52432870202fdc9a29c42f1c2cf5789. No path/git/
patch dependency, older types or transitive library dependency. Types publication
and index/served-byte identity were independently verified in [slice 2](verification-v03-types.md).
**Types 0.2 is required first and is already published**; core is the sole member
of its release set. Order: types 0.2 -> core 0.3 -> tmats 0.1. No downstream
repository is modified/certified by this candidate.

Public Rtc identity changes versus 0.2, including Header::rtc() and capture
consumers. PacketFacts is shared unvalidated vocabulary; nine raw observations
are copied without payload ownership/trust/capture-completeness inference.
[Migration](migration.md) distinguishes transport retention from this API break.

## Semver boundary

Pinned cargo-semver-checks **0.51.0**, baseline annotated v0.2.0 source commit
054d625e23e9f7a467cdf885fe9702bd043aaeae, runs on pinned Rust 1.100.0 in CI with **--release-type patch**
to expose every detected API break, despite the intentional 0.x minor bump.
Local preflight on Rust 1.100.0: **229 checks pass, 31 skip**, no findings. Final
stable-version execution is recorded in the PR; no blanket compatibility claim.

The tool does **not detect foreign dependency version identity** here. The separate
scripts/check_types_identity.py consumer accepts core's Rtc/PacketFacts as types
0.2, then rejects assigning Header::rtc() to types-0.1 Rtc with compiler **E0308**
(multiple versions of irig106_types). Core 0.3 is required even though the tool's
patch-strict query passes. No known public item removal/signature break beyond
that identity change was found by source review/tooling. Default B also changes
behavior intentionally; structural transport rules remain, not source identity.

## L1 and L2 trace

C below means code plus scoped executable oracles exist; it does not mean all
possible inputs/failures are verified. P calls out residual verification below.
Canonical 0.1 capture IDs retain their original scope; whole-mode credit is
qualified @whole-0.2. The full wording remains in [requirements](requirements.md); 0.3 overlays override B/dependency and add @protected-0.3. Retained @whole-0.2 trace keys name the architecture, not the obsolete 256 MiB default.

| L1 | Scope and implementing L2 rows |
| --- | --- |
| L1-CORE-001 | Header/framing without payload semantics: L2-HDR-001, L2-LEN-001. |
| L1-CORE-002 | @capture-0.1 and @whole-0.2 have different storage rules: L2-IO-002, L2-CAP-002, L2-ADM-008, L2-BUD-008, L2-WHOLE-008, L2-HOT-008, L2-COA-010 plus L2-MEM/RES/RDR-003. |
| L1-CORE-003 | Linear bounded recovery / optional cap: L2-REC-003. |
| L1-CORE-004 | Completion, structural/I/O failure and explicit partial-mode reports: L2-END-004, L2-ERR-004 plus whole/budget/coalescing contracts. |
| L1-CORE-005 | Raw secondary/edition and checksum evidence: L2-SEC-005, L2-CHK-005, L2-EDN-005, L2-CHK-012. |
| L1-CORE-006 | Entry-bounded inventory, continuity, presence and scoped admission counters: L2-INV-006, L2-SEQ-006, L2-PRES-006, L2-INV-009. |
| L1-CORE-007 | One workspace/library, registry types and reviewed release controls: L2-PKG-007, L2-REL-007, L2-TYP-003. |

| L2 | Implementation → L3 / evidence | Scope |
| --- | --- | --- |
| L2-HDR-001 | src/header.rs → L3-HDR-001; [slice 2](verification-s02.md). | C; Header alone is not a packet. |
| L2-LEN-001 | header.rs + integrity.rs ranges → L3-LEN-001. | C; standard maxima/nonempty DATA are not primary-primitive checks. |
| L2-IO-002 / L2-CAP-002 | reader.rs @capture-0.1; whole.rs + pool.rs @whole-0.2 → L3-IO/CAP-002, BLOCK/HOT/GROW-008, DRAIN-013, CHUNK-014. | C/P; fixed quantum and external-memory limits below. |
| L2-REC-003 | Shared reader.rs framing → L3-REC-003. | C; no default search cap, EOF padding preserved. |
| L2-END-004 / L2-ERR-004 | error.rs + shared framing + mode wrappers → L3-END/ERR-004, DRAIN-013, CHUNK-014. | C/P; size refusals alone positioned; budget-race oracle missing. |
| L2-SEC-005 | integrity.rs + capture/whole/chunks → L3-SEC-005, CHUNK-014. | C; RDG-008 byte/word evidence, no time conversion. |
| L2-CHK-005 | PacketRanges + capture → L3-CHK-005. | C; capture contents remain NotChecked/Absent. |
| L2-EDN-005 | Header raw codes + admission.rs EditionPolicy → L3-EDN-005, LEGACY-008. | C; no inferred edition. |
| L2-INV-006 / L2-SEQ-006 / L2-PRES-006 | inspection.rs + sequence.rs → L3-INV/SEQ/PRES-006. | C; bounded entries, not fallible BTree allocation or semantic facts. |
| L2-INV-009 | inspection.rs AdmissionCounts → L3-INV-009. | C; complete whole observations only. |
| L2-CHK-012 | integrity.rs accumulator + whole/chunks + inspection.rs → L3-CHK-012. | C; default ON accepted Q7, <10% benchmark target not met. |
| L2-ADM-008 | admission.rs + whole.rs/chunks.rs → L3-ADM/DEFAULT/EOF/LEGACY/SETUP-008. | C/P; corroboration is structural; false-positive fixture gap below. |
| L2-BUD-008 | pool.rs + whole.rs workspaces → L3-BUD/DEFAULT/RSS/PLAT-008. | C/P; allocator/OS limits and race branch below. |
| L2-WHOLE-008 | whole.rs complete path, positioned refusal, drain.rs/chunks.rs explicit modes → L3-EOF/SETUP-008, DRAIN-013, CHUNK-014. | C; no implicit fallback or partial PacketInfo. |
| L2-HOT-008 | hybrid/adaptive reader.rs + whole.rs, borrowed PacketBuf → L3-BLOCK/HOT-008. | C; small/buffered second-copy exception, scoped warmed allocations. |
| L2-COA-010 | whole.rs CoalescedPacket + pool.rs returnable credits → coalescing suite, L3-SETUP/BUD-008. | C/P; free-before-credit ordering inspected, not allocator-hook traced. |
| L2-PKG-007 | Virtual manifests, tests/workspace checks, archive verification → L3-PKG-007. | C; Rust 2024/MSRV 1.85, types 0.2 only. |
| L2-REL-007 | pipeline/workflow, independent review and owner gate → L3-REL-007. | C for dry controls; real 0.3 signatures/registry/docs.rs and private settings unverified. |
| L2-TYP-003 | header.rs/reader.rs/whole.rs adapters → L3-TYP-003. | C; identity compiler fixture covers tool blind spot. |
| L2-MEM-003 | pool.rs + PacketBuf/CoalescedPacket credits → L3-MEM-003. | C; 320 MiB lazy default, per-target geometry, snapshots not grants. |
| L2-RES-003 | pool/reserve.rs + guards/workspaces → L3-RES-003. | C/P; accounting model and actual wrapper; no exhaustive race model. |
| L2-RDR-003 | whole/protected.rs owning wrapper + pool transfer → L3-RDR/QUAL-003. | C; no wait within R, prepaid transfer, explicit failure boundaries. |

## Complete L3 inventory

Paths below are relative to crates/irig106-core unless scripts/.github is stated.
Test names select independent wire/behavior oracles; full suites run in CI.
Historical [provenance](provenance.md) preserves the promoted time-reader lineage.
External L3-CLI-104/CLI-107 are provenance only, not core verification credit.

| L3 | Executable evidence / independent oracle | Credit / limits |
| --- | --- | --- |
| L3-HDR-001 | tests/primary_header.rs: literal_header_preserves_fields_and_shared_rtc, checksum_wraps_excludes_stored_word_and_covers_every_primary_word, all_four_length_bytes_survive_field_access. | C, independent literals/upper bytes. |
| L3-LEN-001 | primary_header: checksum_qualified_lengths_isolate_minimum_alignment_and_data_bounds; integrity: width_four_range_at_largest_aligned_packet_length. | C, recomputed primary checksums isolate lengths. |
| L3-IO-002@capture-0.1 | tests/reader.rs: bounded_reader_crosses_small_buffers_without_exposing_filler, interrupted_reads_retry_but_real_errors_terminate; scripts/check_rss.py. | C, retained capture path only. |
| L3-CAP-002@capture-0.1 | reader capture-cap/secondary tests; completion: caller_limit_errors_are_typed_and_do_not_become_no_complete_packet; scripts/check_rss.py 64 MiB packet / 4-byte capture. | C; real allocator failure not forced. |
| L3-REC-003 | completion: recovery_cap_is_inclusive_and_optional, recovery_budget_resets_per_incident_and_eof_keeps_evidence; whole: recovery_chunk_boundaries_and_short_interrupted_input_keep_exact_bytes; RSS 48 MiB gaps. | C, exact candidate-displacement caps, no default cap. |
| L3-END-004 | completion: empty_and_every_first_packet_cut_are_no_complete_packet, every_established_packet_cut_remains_a_tail; whole/drain/chunk truncation suites. | C; complete inventory distinct from framing establishment by explicit drain. |
| L3-ERR-004 | reader impossible-length/typed-downcast/filler PermissionDenied regressions; completion: structural_and_io_failures_keep_typed_causes_and_recovery; whole fatal/I/O and Q8 tests. | C/P; race-only cache branch below. |
| L3-SEC-005 | integrity: secondary_byte_word_both_and_neither_are_distinct_evidence; chunks: ranges_bytes_checksums_and_commit_are_exact (literal 106/0x2644/0x1234 and None). | C, selected byte interpretation plus alternative word evidence. |
| L3-CHK-005 | integrity: every_trailer_width_keeps_data_filler_checksum_disjoint, insufficient_trailer_space_stops_before_capture, width_four_range_at_largest_aligned_packet_length. | C, capture NotChecked/Absent only. |
| L3-EDN-005 | primary_header raw flags/version tests; whole: setup_scope_unknown_edition_and_header_versions_are_explicit. | C, arbitrary versions never select edition. |
| L3-INV-006 | tests/inspection.rs interleaved rows, transactional entry limits, repeated_packets_do_not_grow_inventory; src/inspection.rs every_counter_overflow_preserves_inventory_atomically. | C, checked u64 counts; entry limits do not guarantee OS allocation success. |
| L3-SEQ-006 | tests/sequence.rs interleaved channels/wrap, successor_after_four_kib_recovery_is_not_contiguous, recovery_attached_to_other_channel_prevents_contiguous, all_recoveries_accumulate_until_each_channels_next_packet. | C, no lost-packet inference. |
| L3-PRES-006 | inspection: mid_file_recovery_keeps_unseen_presence_unknown_after_clean_eof, separate index_only/events_only fixtures; sequence one-byte sticky recovery. | C, setup presence channel0 only; absence requires unfiltered clean/recovery-free scope. |
| L3-INV-009 | inspection: whole_admission_counts_partition_authorizations_and_report_coverage; unit admission_overflow_is_atomic_for_every_field_and_other_counts. | C, exact max/overflow atomicity, capture coverage zero. |
| L3-CHK-012 | tests/data_checksum.rs independent weighted-byte/literal sums for all widths, filler, odd/short/multi-block cases, corruption, on/off/capture/counters; src/integrity.rs randomized_differential_over_unaligned_spans_and_odd_tails (900 cases), maximum-lane/carry probes. | C, no extra payload pass/copy; cost target not met, Q7 accepts ON with opt-out. |
| L3-PKG-007 | scripts/test_workspace.py metadata/default-feature/exact archive inventory; cargo package --locked (verification ON); extracted archive README/manifest comparison in candidate PR. | C on candidate CI; registry types 0.2 only, 40-file inventory. |
| L3-REL-007 | scripts/release/test_pipeline.py + test_workflow.py, actionlint/zizmor; gate/build/read-only publish-path job. | C dry controls only; mutation jobs skipped on PR; owner settings and real tag execution unverified. |
| L3-BLOCK-008 | whole one-block maximum / two-block boundaries, data_checksum all-width/secondary matrix; maximum_setup_fits_default_h_and_b (CI explicitly --ignored). | C, 524,288 one block; max setup 256; no automatic coalescing. |
| L3-HOT-008 | whole mixed_ordinary_frames_allocate_zero_after_warmup, whole_reader_workers_reuse_buffers_and_inspect_without_warm_allocations, hybrid pointer/call-size and adaptive straddle matrix, previous_large_includes_body_exactly_at_cutoff; pool four-worker 16-block bursts. | C, warmed pool/descriptor operations only; caller/first-entry allocations excluded. |
| L3-DEFAULT-008 | pool bounded_pool_ownership_pressure_cancellation_and_burst_hysteresis; whole policy/default/buffer configuration tests; maximum setup CI. | C, lazy zero blocks, H/B defaults, idle eight after trim, ordinary returns retain more. |
| L3-EOF-008 | whole direct_blocks_admission_eof_and_truncation, exact_eof_mutation_between_snapshots_is_refused_before_body_storage, growth_beyond_an_unchanged_stamp_is_source_changed; chunks exact-EOF/known-short and final-source fixtures. | C, no proof against undetectable same-size writes. |
| L3-LEGACY-008 | whole refusals_legacy_and_no_speculative_growth, setup_scope_unknown_edition_and_header_versions_are_explicit; ordered example routing tests. | C, explicit default-off option and evidence, not inferred. |
| L3-GROW-008 | whole small_huge_claim_is_one_provisional_block_or_known_eof_drain; whole_resources bogus case; prior touched-P-allocation control. | C, fixed provisional block/read-ahead, known-short zero blocks; not exact per-byte RSS. |
| L3-ADM-008 | whole failed_probe_restores_cursor_and_never_falls_back_to_stream_trust, frame_feasibility_precedes_both_probe_and_known_short_drain, recovered_seekable_oversoft_frame_preserves_prefetch_during_probe_or_exact_eof; chunk exact-H tests. | C/P; no separately isolated false-positive-in-payload corroboration oracle located; see gap list. |
| L3-SETUP-008 | CI explicitly runs maximum_setup_fits_default_h_and_b: 128 MiB accepted and explicit coalescing succeeds at default B=320 MiB; same fixture refuses coalescing at caller B=256 MiB. whole_resources retains raised-B=272 MiB coalescing case. | C, actual touched 128/256 MiB data; current B=320 MiB. |
| L3-BUD-008 | pool units readiness_after_wake_wins_over_expired_deadline, deadlines_expire_without_cancelling_or_consuming_resources, no_returner_is_provable_only_without_outstanding_resources, spurious wake/cancel/allocation rollback; whole worker-return; coalescing exact fit/two copies/concurrent build/queued-reader fairness. | C/P; bounded joins, used<=B; begin_until race refusal cache not isolated. |
| L3-DRAIN-013 | tests/drain.rs live_size_refusal_then_explicit_drain_then_next_packet, refusal_then_stop_leaves_live_body_unread, hard_ceiling_is_inclusive_for_explicit_drain_reason, source_mutation_after_first_quantum_aborts_before_reading_remainder, typed error/tail/cache/recovery cases; whole allocator oracle. | C; i686 explicitly executes synthetic 4 GiB drain; 64-bit all-OS 64 MiB drain gate. |
| L3-CHUNK-014 | tests/chunks.rs range/checksum/secondary/provisional-error/callback-lifetime cases, source_mutation_after_first_chunk_quantum_aborts_before_reading_remainder, chunk_hard_limit_accepts_exact_h_and_positions_h_plus_four, active full pool and huge-short-claim; whole allocator oracle; compile-fail borrow/Inspection doctests. | C; new C10/C16/C21/C24 mutants killed, 4 KiB callbacks, returned End only; 64-bit all-OS 64 MiB/B=4 MiB gate; i686 functional only. |
| L3-RSS-008 | scripts/check_whole_resources.py cold/bogus/refuse/recovery/drain/chunk 12 MiB, pressure baseline 12, active B=16 +8 MiB overhead, admit/setup/coalesce 80/144/272, protected pair/stress 288/336; capture scripts/check_rss.py 32 MiB unchanged. | C/P; trim-to-eight accounting/checkpoints covered, no separate lifetime-peak <=12 MiB process after a prior large burst. |
| L3-PLAT-008 | Same core-only GNU time/macOS time/Windows commit+working-set probes; Windows i686 executes workspace and full synthetic drain; allocation/request/accounting tests and prior touched-allocation/retention controls. | C/P; no i686 memory gate, no all-architecture/allocator/OOM guarantee. |
| L3-TYP-003 | tests/packet_facts.rs literal/256-flag matrix, header facts upper-length/u64 offset oracle, partial capture facts, zero allocation; scripts/check_types_identity.py. | C; shared type identity, no grade/content conversion. |
| L3-MEM-003 | pool default geometry, packet_facts/coalescing inventories, whole allocator probes, explicit maximum_setup_fits_default_h_and_b. | C; full pinned capacity + workspace, lazy payload, default/caller-lowered matrix. |
| L3-RES-003 | pool/reserve.rs eight unit oracles: exact fit/one short, saturation, retirement, cancellation/unlocked allocation, idle/workspace guards. Reviewer R14/R19 are killed; no broad/exhaustive mutation credit. | C/P; actual wrapper below, OS/model limits remain. |
| L3-RDR-003 | tests/protected.rs prepared pointer-preserving transfer, source/copy pressure, exact-fit W, positioned bounds/drain/chunks, pending probes, source/tail/cancel/deadline cases; exact owner workspace-size test kills P12. | C; default real held/max-next and lowered-256 refusal execute on 3 OSes/i686; protected warm allocator test in whole.rs. |
| L3-QUAL-003 | whole protected_four_worker_bursts_keep_reader_progress_and_zero_warm_allocations; protected worker-held cancel + 600-fragment driver; budget-stress probe and protected_reader_cost_benchmark. | C/P; full-size 600-fragment→128 MiB executes on 3 OSes/i686. Synthetic transport only, not TMATS/CSDW closure; informational warm-cache performance. |

## Evidence and execution boundaries

Release-candidate metadata test first rejects 0.3.0-dev.0, then passes the stable
version. The checker nit adds an independent B−1 MiB sample with reduced C so the
generic payload invariant remains satisfied: removing only the within-four-bytes
check now fails (G2 killed). All temporary controls are restored/discarded.

- Reviewed #37 types migration: CI 46301069759, CodeQL 46301066296, unsigned TP
  46301069737. Registry checksum and nine-field literal/allocator oracles recorded.
- Reviewed #38 reserve primitives: CI 46303381183, CodeQL 46303376529, unsigned TP
  46303381188. Empty-open-assembly retirement and actual idle/workspace refusal
  tests independently kill R19/R14, including on executed Windows i686.
- Reviewed #39 owning reader: CI 46306255549, CodeQL 46306252482, unsigned TP
  46306255591. Real default pair passes on all 3 OSes and i686. Pair peaks Linux
  266,588 / macOS 265,040 / Windows 266,536 KiB vs 294,912. Removed touched-64-MiB
  control run 46305362205 fails at 332,028 KiB, publish=false.
- Reviewed #40 qualification: CI 46307872289, CodeQL 46307869557, unsigned TP
  46307872308. Actual used reaches B, A=R, C live, idle=0. Whole-budget peaks Linux
  329,744 / macOS 330,112 / Windows 331,912 KiB vs 344,064. Removed touched-32-MiB
  control run 46307961866 fails at 362,452 KiB, publish=false. Four-worker scopes
  allocate zero after warm-up; fragment driver keeps exactly one block for 600
  fragments before the real maximum frame.
- Same #40 warm-cache transport benchmark: added protected median time about
  6.3/6.1/5.0/1.7/0.4 percent across 28/400/4096/65536/524288 bytes, with matched
  source/kernel reads. CPU EPYC 9V74, compile-time fxsr/sse/sse2, no checksum
  declared. These are historical generated-workload observations, not candidate
  timing promises. Candidate repeats the informational matrix in CI.
- Retained 0.1 capture/0.2 feature ledgers and [0.2 audit](coverage-0.2.md) preserve
  seed provenance, checksum/whole-mode oracles and earlier allocation/retention
  controls. They do not substitute for new-version checks.
- Candidate CI repeats full Rust/doctest/OS/MSRV checks, examples, 40-file package
  verification, dependency/workflow audits and memory suites. The unsigned TP
  Build repeats Linux full-size/pair/fragment/memory checks before artifact upload;
  read-only Publish path reproduces frozen bytes and the pinned published 0.0.1
  known-good fixture. No signatures or registry mutations occur on this PR.
- RSS sees touched resident pages, not unwritten reservations. Windows also
  samples private/peak commit. i686 functional coverage is not a memory gate.
  Ceilings are scoped regression evidence, not B itself or universal memory safety.

## Still unverified, partial or deliberately outside scope

1. **Concrete oracle gaps:** the race-only BudgetTooSmall from begin_until after
   an intervening workspace constructor (review #30 P5) lacks a deterministic
   cache/resume test. Upfront BudgetTooSmall/cache and workspace rechecks are
   tested. No dedicated fixture distinguishing a checksum-valid lookalike *inside
   payload* at the corroboration offset was located for L3-ADM-008; positive probe,
   hard/budget ordering and failed-probe paths are tested. There is no isolated
   small-process RSS test after a large burst proving eight-idle-block residency;
   trim credits/counts are checked but large cases retain their lifetime peak.
   These rows are partial, not silently marked fully verified.
2. **Allocator/OS limits:** injected reservation/capacity failures and rollback
   exist, but actual global OOM/commit exhaustion, allocator-private overhead and
   Linux OOM-killer survival are not proven. Unwritten virtual reservations can
   evade RSS. Coalesced Vec-before-credit Drop order is inspected and Rust field
   order is relied upon; no allocator-hook free/credit timestamp oracle exists.
   There is no exhaustive concurrency/model-checking/fuzz campaign or claimed
   100% branch/mutation coverage. BTree inspection allocation is entry-bounded,
   not fallible try-reserve storage.
3. **Source/transport contracts:** StableSource cannot detect same-size mutation
   hidden by its adapter's stamps; no platform File identity adapter is supplied.
   Cancellation/deadlines cannot preempt arbitrary blocking Read/Seek, allocator
   faults or callbacks. I/O WouldBlock is terminal; storage try/copy/transfer contention preserves owners. Actual UDP transport,
   reassembly/loss/backpressure adapters and semantic INT-045 setup/time closure
   are downstream work, not established by generated stdin/Read fixtures.
4. **Performance:** generated warm-cache direct/hybrid and checksum benchmarks
   are informational, not real recorder/storage/network performance. The <10%
   warm-cache checksum cost target was **not met**: reviewed #29's optimized
   run 45879792260 showed roughly 19–23% at 64 KiB and 26–30% at 512 KiB; owner Q7
   nevertheless chooses ON with opt-out. Current candidate timings are in CI;
   no timing gate, geometric-refill/size-class optimization or universal claim.
   Common dispatch/evidence work is included in the protected/legacy harness;
   file construction, cold initialization and context/decode costs are excluded.
5. **Platform/standard scope:** Windows i686 functional coverage is not a memory
   gate; no 32-bit Linux/macOS or all-target qualification. Local aarch64 checks
   do not substitute for other targets. Core does not validate payload meaning,
   full edition/recording constraints, nonempty DATA or per-channel type-version
   constancy; secondary RDG-008 ambiguity remains evidence, not time validity.
   no_std/alloc, async and downstream tmats/time/decode integration are not part
   of this release. Synthetic fragment closure is caller-supplied; TMATS/CSDW
   parsing and wire-level setup closure remain downstream. Per-holder ceilings
   are a future option, not a promised 0.3 feature. No downstream repository was modified or certified here.
6. **Publication:** real v0.3.0 remote annotation/main-CI ancestry, signature
   verification, crates.io served-byte/checksum identity and docs.rs success await
   the separately authorized tag run. PR artifacts are unsigned. Server-side
   Trusted Publisher registration/only-mode, tag eligibility, required owner
   approval and disabled bypass need owner confirmation; dry controls cannot
   prove them. Historical releases and incident recovery are not evidence of
   0.3.0 publication. Future tag-pinned README links resolve only
   after that authorized tag exists.

These limits do not authorize relaxing requirements, raising gates, publication
or hiding failures. The owner/reviewer decides candidate acceptance with this
explicit partial-verification record; publication needs a separate go-ahead.
