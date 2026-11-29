//! Structural parsing for IRIG 106 Chapter 10 recordings.
//!
//! Primary framing, retained bounded capture and whole-packet ownership using
//! the 106-24R1 layout. Whole delivery uses receive-driven pooled blocks, explicit
//! size admission, shared budgets and default-ON packet-data checksums. Optional
//! coalescing, drain and provisional callback chunks never happen as fallback.
//! Typed completion/recovery, secondary evidence, bounded inventory and sequence
//! comparisons do not interpret payloads or establish full recording conformance.
//! Shared types-0.2 [`Rtc`] and [`PacketFacts`] cross consumer boundaries.
//! [`Packet::packet_facts`] / [`PacketInfo::packet_facts`] copy scalar header
//! observations, not payloads or integrity/trust/completeness grades.
//!
//! A payload consumer can request a bounded prefix and check completeness before
//! decoding. The following independent frame declares four DATA bytes:
//! ```
//! use irig106_core::{Event, PacketReader, ReaderLimits};
//! let bytes = [0x25,0xEB,0,0,28,0,0,0,4,0,0,0,0,0,0,9,0,0,0,0,0,0,0x45,0xF4,1,2,3,4];
//! let mut reader = PacketReader::new(&bytes[..], ReaderLimits::new().with_capture_bytes(4))?;
//! match reader.next_packet(|_| 4)? {
//!     Some(Event::Packet(packet)) if packet.body_prefix.len() == packet.header.data_length() as usize => {
//!         assert_eq!(packet.body_prefix, [1,2,3,4]); // Complete DATA, still uninterpreted.
//!     }
//!     _ => panic!("fixture must deliver complete DATA"),
//! }
//! # Ok::<(), irig106_core::Error>(())
//! ```

//! Whole delivery is an explicit alternative to capture. Reuse the owning buffer
//! and borrow its spans; default limits do not preallocate declared lengths:
//! ```
//! use irig106_core::{BlockPool, PacketBuf, WholeEvent, WholePacketReader, WholePolicy};
//! use std::time::{Duration, Instant};
//! let bytes = [0x25,0xEB,0,0,28,0,0,0,4,0,0,0,0,0,0,9,0,0,0,0,0,0,0x45,0xF4,1,2,3,4];
//! let pool = BlockPool::with_defaults()?;
//! let mut packet = PacketBuf::new(pool.clone())?;
//! let mut reader = WholePacketReader::stream(&bytes[..], WholePolicy::new(), pool)?;
//! let event = reader.next_packet_into(&mut packet, Instant::now() + Duration::from_secs(1))?;
//! assert!(matches!(event, Some(WholeEvent::Packet)));
//! assert_eq!(packet.contiguous().unwrap(), &bytes);
//! assert_eq!(packet.data_spans().next().unwrap(), &[1,2,3,4]);
//! let facts: irig106_types::PacketFacts = packet.info().unwrap().packet_facts();
//! assert_eq!((facts.packet_length(), facts.data_length()), (28, 4));
//! # Ok::<(), Box<dyn std::error::Error>>(())
//! ```

#![forbid(unsafe_code)]
#![deny(missing_docs)]

mod admission;
mod error;
mod header;
mod inspection;
mod integrity;
mod pool;
mod reader;
mod sequence;
mod whole;

pub use error::{Error, ErrorKind, Recovery, Tail};
pub use header::{Header, HeaderError, PRIMARY_HEADER_LEN, primary_checksum};
pub use inspection::{
    AdmissionCounts, ChannelStats, Counts, DataChecksumCounts, Inspection, InspectionError,
    InspectionLimits, Presence, PresenceFacts, ScanStatus,
};
pub use integrity::{DataChecksumState, PacketRanges, SecondaryIntegrity};
pub use irig106_types::{PacketFacts, Rtc};
pub use reader::{Event, Packet, PacketReader, ReaderLimits, TailKind};
pub use sequence::{SequenceKind, SequenceObservation};

pub use pool::{
    BLOCK_BYTES, BlockAssembly, BlockPool, CreditInventory, DEFAULT_POOL_BUDGET, PoolError,
    PoolStats, PooledBlock,
};

pub use admission::{
    AdmissionError, AdmissionEvidence, Authorization, DEFAULT_HARD_LIMIT, DEFAULT_READ_AHEAD_BYTES,
    DEFAULT_SMALL_BODY_CUTOFF, EditionPolicy, SourceStamp, StableSource, UnconfirmedReason,
    WholePolicy,
};
pub use whole::{
    CHUNK_BYTES, ChunkAbort, ChunkAbortKind, ChunkEnd, ChunkError, ChunkEvent, ChunkFailure,
    ChunkOutcome, ChunkStart, CoalescedPacket, CoalescingEvidence, DrainDisposition, DrainError,
    DrainEvent, DrainReason, DrainReport, PacketBuf, PacketChunk, PacketInfo, ProtectedReader,
    ReserveLimits, WholeEvent, WholePacketReader,
};
