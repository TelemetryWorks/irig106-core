# Core 0.3 slice 2: published types 0.2 and scalar packet facts

Base main 2e3da46 (merged #35); owner 2026-11-29 authorizes starting after registry
verification. This slice migrates the public type family, not protected-reader
reserve/holder accounting. Budget ADR 0003 is a separate docs PR; its approved
320 MiB default is implemented in the later reserve-accounting slice. Current
pool behavior remains the 0.2 baseline. No tag/publication is authorized.

## Publication gate and dependency

Independently checked 2026-11-29 19:09 UTC: crates.io API lists non-yanked
irig106-types **0.2.0**; the sparse index has the same version/checksum; downloaded
registry .crate bytes hash to
**61da023e3fbd8212095e55be1fbff57ee52432870202fdc9a29c42f1c2cf5789**.
Its normalized manifest says edition 2024/MSRV 1.85, no build script. The owner
also reports [release 46286309784](https://github.com/TelemetryWorks/irig106-types/actions/runs/46286309784)
fully green, including Verify publication; registry checks here are independent,
not a claim to have re-executed that workflow's signature verification.

Core now has one registry dependency **types ^0.2**, defaults off, pinned by
Cargo.lock to the verified checksum. No path/git source, duplicate older types,
serde or new transitive dependency is introduced. Re-exported Rtc/Header::rtc()
now use that public identity: intentionally breaking for core 0.3. The workspace
uses **0.3.0-dev.0**, rather than leaving breaking candidate bytes labelled 0.2.0;
this is development identity, not a prepared/authorized release. Final stable
version/changelog/dated notes remain the later candidate slice. Missing final
release records are expected PR-gate findings; not permission for a tag run.

## Adapter boundary (L2-TYP-003 / L3-TYP-003)

The downloaded source defines nine private PacketFacts fields with a frozen
new_v1 constructor; core uses that constructor, never a guessed struct layout.
Packet::packet_facts() and PacketInfo::packet_facts() return the re-exported
same types-0.2 value. CoalescedPacket.info() already supplies PacketInfo.

| Shared observation | Core source |
| --- | --- |
| byte_offset | Packet/PacketInfo offset (sync start, not recovery start) |
| rtc | Header::rtc(), primary six-byte RTC, even with secondary header |
| packet_length / data_length | Original declared u32 lengths, not capture size |
| channel_id | Header::channel() |
| data_type / data_type_version / sequence / flags | Corresponding raw header accessors, without normalization or edition inference |

Adapters copy scalars only, allocate no storage, retain/copy no payload and do not
alter inspection counts. Facts contain no capture-completeness, checksum result,
secondary/admission/recovery/trust grade or stream/session identity. Keep those
outside the value and borrow DATA separately. Header parsing alone has no public
facts adapter here; chunks/drains do not acquire complete observations. Caller
constructed/mutated metadata does not inherit core's validation. The shared type
itself is unvalidated vocabulary, not proof of a complete or valid payload.

## Tests-first and executed local controls

Commit 66b320b records integration tests before implementation: compile failures
**E0425/E0599**, absent PacketFacts and packet_facts methods, not runtime failures.
The updated metadata version assertion also fails on the old manifest. A separate
workflow contract first fails for the absent MSRV adapter test command, then passes
when it is added to the existing read-only Build and MSRV jobs. No job is renamed.

Independent literal primary fields: channel 0x4321, Packet Length 52, DATA 9,
version 0xA5, sequence 0xD7, flags 0xFF, type 0xF9, RTC 0x060504030201; primary
sum 0x0C30. Leading 19 garbage bytes pin provenance. Whole/capture/coalesced facts
agree with types-0.2 annotations; a two-byte capture still reports DATA 9. Payload
bytes/pointers remain unchanged. Deliberate data checksum mismatch stays separate
from facts; capture remains NotChecked. A 256-flag matrix with named/unknown raw
types preserves each byte. The private header-only unit oracle pins every length
byte (0x04030228 / 0x04030201) and u64::MAX offset without packet-sized storage;
that internal primitive is not a complete-packet observation.

The existing scoped whole-reader counting allocator now invokes facts conversion
on every measured warmed frame: zero allocations. A separate partial-capture
allocator oracle measures repeated Packet::packet_facts() calls after capture
construction, also zero allocations. Ten temporary controls fail
runtime assertions: zero offset, zero RTC, drop upper Packet/Data Length bytes,
zero channel, swap type/version, zero sequence, mask flags, allocate during facts
conversion, and substitute captured length for declared DATA. All were restored.
These focused controls do not claim exhaustive mutation/branch coverage.

Full local commands/results and exact-head CI, package/README inspection, MSRV and
unsigned publish-path run IDs are recorded in the PR after completion. CI executes
the adapter consumer fixture on **1.85.0**, including the candidate Build before
packaging; all old OS/RSS/commit gates remain unchanged. Broad semver tooling,
protected-reader proof, approved-default implementation and final release
reconciliation belong to their later slices. No unsafe library code is added.
