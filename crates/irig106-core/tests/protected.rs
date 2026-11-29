//! Owning reader reserve, prepared zero-copy hand-off and real-size CI oracle.
use irig106_core::*;
use std::{
    io::{self, Read, Seek, SeekFrom},
    time::{Duration, Instant},
};
#[path = "support/watchdog.rs"]
mod support;
fn until() -> Instant {
    Instant::now() + Duration::from_secs(30)
}
struct Frames {
    lengths: Vec<u32>,
    pos: u64,
    kind: u8,
}
impl Frames {
    fn new(lengths: Vec<u32>, kind: u8) -> Self {
        Self {
            lengths,
            pos: 0,
            kind,
        }
    }
    fn size(&self) -> u64 {
        self.lengths.iter().map(|&p| u64::from(p)).sum()
    }
}
impl Read for Frames {
    fn read(&mut self, out: &mut [u8]) -> io::Result<usize> {
        let mut start = 0;
        for (index, &p) in self.lengths.iter().enumerate() {
            if self.pos < start + u64::from(p) {
                let at = (self.pos - start) as usize;
                let n = out
                    .len()
                    .min(if at < 24 { 24 - at } else { p as usize - at });
                if at < 24 {
                    let mut h = [0u8; 24];
                    h[..2].copy_from_slice(&[0x25, 0xeb]);
                    h[4..8].copy_from_slice(&p.to_le_bytes());
                    h[8..12].copy_from_slice(&(p - 24).to_le_bytes());
                    h[13] = index as u8;
                    h[15] = self.kind;
                    let sum: u32 = h[..22]
                        .chunks_exact(2)
                        .map(|w| u32::from(u16::from_le_bytes([w[0], w[1]])))
                        .sum();
                    h[22..24].copy_from_slice(&(sum as u16).to_le_bytes());
                    out[..n].copy_from_slice(&h[at..at + n]);
                } else {
                    out[..n].fill(0x31u8.wrapping_add(index as u8));
                }
                self.pos += n as u64;
                return Ok(n);
            }
            start += u64::from(p);
        }
        Ok(0)
    }
}
impl Seek for Frames {
    fn seek(&mut self, from: SeekFrom) -> io::Result<u64> {
        let p = match from {
            SeekFrom::Start(p) => i128::from(p),
            SeekFrom::Current(n) => i128::from(self.pos) + i128::from(n),
            SeekFrom::End(n) => i128::from(self.size()) + i128::from(n),
        };
        self.pos = u64::try_from(p).map_err(|_| io::Error::other("negative seek"))?;
        Ok(self.pos)
    }
}
impl StableSource for Frames {
    fn source_stamp(&mut self) -> io::Result<SourceStamp> {
        Ok(SourceStamp::new(self.size(), 1, 0))
    }
}
#[test]
fn prepared_transfer_preserves_reader_workspace_and_refuses_without_consuming() {
    support::watchdog(Duration::from_secs(5), || {
        let pool = BlockPool::new(5 * BLOCK_BYTES + 131072).unwrap();
        let mut held = PacketBuf::new(pool.clone()).unwrap();
        let mut r = ProtectedReader::stream(
            Frames::new(vec![(2 * BLOCK_BYTES) as u32; 3], 1),
            WholePolicy::new(),
            pool.clone(),
            ReserveLimits::new().with_progress_blocks(2),
        )
        .unwrap();
        assert_eq!(pool.stats().unwrap().allocated_blocks, 0);
        assert!(matches!(pool.try_begin(1), Err(PoolError::PolicyConflict)));
        r.next_packet(until()).unwrap();
        let original = r.packet().unwrap();
        let ptr = original.frame_spans().next().unwrap().as_ptr();
        let workspace = original.credits().workspace_bytes;
        // A protected source is already covered by R, not charged twice.
        let copy = original.coalesce_until(until()).unwrap();
        assert_eq!(copy.frame()[24], 0x31);
        assert!(matches!(
            r.try_transfer_into(&mut held),
            Err(PoolError::WouldBlock)
        ));
        assert_eq!(
            r.packet().unwrap().frame_spans().next().unwrap().as_ptr(),
            ptr
        );
        assert!(held.info().is_none());
        drop(copy);
        r.try_transfer_into(&mut held).unwrap();
        assert!(r.packet().is_none());
        assert_eq!(held.frame_spans().next().unwrap().as_ptr(), ptr);
        assert_eq!(r.stats().unwrap().reader_bytes, 0);
        assert!(matches!(
            r.next_packet(until()).unwrap(),
            Some(WholeEvent::Packet)
        ));
        assert_eq!(r.packet().unwrap().credits().workspace_bytes, workspace);
        assert_eq!(
            r.packet().unwrap().info().unwrap().offset,
            (2 * BLOCK_BYTES) as u64
        );
        assert!(
            r.packet()
                .unwrap()
                .data_spans()
                .flatten()
                .all(|&b| b == 0x32)
        );
        assert!(held.data_spans().flatten().all(|&b| b == 0x31));
        assert!(matches!(
            r.try_transfer_into(&mut held),
            Err(PoolError::InvalidRequest)
        ));
        assert_eq!(r.stats().unwrap().waiting_for_credits, 0);
        assert!(r.stats().unwrap().used_bytes <= r.stats().unwrap().budget_bytes);
    });
}
#[test]
fn lowered_progress_refusal_is_positioned_for_explicit_chunk_or_drain() {
    support::watchdog(Duration::from_secs(5), || {
        for chunks in [false, true] {
            let pool = BlockPool::new(3 * BLOCK_BYTES + 131072).unwrap();
            let mut r = ProtectedReader::stream(
                Frames::new(vec![BLOCK_BYTES as u32 + 4, 28], 1),
                WholePolicy::new(),
                pool.clone(),
                ReserveLimits::new().with_progress_blocks(1),
            )
            .unwrap();
            for _ in 0..2 {
                let error = r.next_packet(until()).unwrap_err();
                assert!(matches!(
                    error.reason,
                    ErrorKind::Pool {
                        source: PoolError::BudgetTooSmall { .. },
                        ..
                    }
                ));
                assert_eq!(r.position(), 24);
                assert!(r.refused_header().is_some());
                assert_eq!(pool.stats().unwrap().allocated_blocks, 0);
            }
            if chunks {
                r.next_chunks(until(), |_| Ok::<(), io::Error>(())).unwrap();
            } else {
                r.drain_next(until()).unwrap();
            }
            assert!(matches!(
                r.next_packet(until()).unwrap(),
                Some(WholeEvent::Packet)
            ));
            assert_eq!(
                r.packet().unwrap().info().unwrap().offset,
                BLOCK_BYTES as u64 + 4
            );
        }
    });
}
#[test]
fn stable_exact_eof_and_constructor_rollback_keep_existing_semantics() {
    support::watchdog(Duration::from_secs(5), || {
        let pool = BlockPool::new(4 * BLOCK_BYTES + 131072).unwrap();
        let cold = pool.stats().unwrap().used_bytes;
        assert!(
            ProtectedReader::stream(
                Frames::new(vec![28], 1),
                WholePolicy::new(),
                pool.clone(),
                ReserveLimits::new()
            )
            .is_err()
        );
        assert_eq!(pool.stats().unwrap().used_bytes, cold);
        let mut r = ProtectedReader::seek_checked(
            Frames::new(vec![BLOCK_BYTES as u32 + 28], 9),
            WholePolicy::new().with_hard_limit(BLOCK_BYTES as u32 + 28),
            pool.clone(),
            ReserveLimits::default(),
        )
        .unwrap();
        r.next_packet(until()).unwrap();
        assert_eq!(
            r.packet().unwrap().info().unwrap().admission.authorization,
            Authorization::Unconfirmed(UnconfirmedReason::ExactEof)
        );
        let error = ProtectedReader::stream(
            Frames::new(vec![28], 1),
            WholePolicy::new(),
            pool.clone(),
            ReserveLimits::new().with_progress_blocks(1),
        )
        .err()
        .unwrap();
        assert!(matches!(
            error.reason,
            ErrorKind::Pool {
                source: PoolError::PolicyConflict,
                ..
            }
        ));
        let source = r.into_inner();
        assert_eq!(source.pos, source.size());
        assert_eq!(pool.stats().unwrap().reserved_bytes, 0);
    });
}
#[test]
#[ignore = "real 128 MiB pair executes explicitly in CI on 64-bit OSes and Windows i686"]
fn default_held_max_setup_then_max_packet_is_admitted() {
    support::watchdog(Duration::from_secs(60), || {
        for budget in [DEFAULT_POOL_BUDGET, 256 * 1024 * 1024] {
            let pool = BlockPool::new(budget).unwrap();
            let mut held = PacketBuf::new(pool.clone()).unwrap();
            let mut r = ProtectedReader::stream(
                Frames::new(vec![DEFAULT_HARD_LIMIT; 2], 1),
                WholePolicy::new(),
                pool.clone(),
                ReserveLimits::default(),
            )
            .unwrap();
            assert_eq!(pool.stats().unwrap().allocated_blocks, 0);
            assert!(matches!(
                r.next_packet(until()).unwrap(),
                Some(WholeEvent::Packet)
            ));
            let result = r.try_transfer_into(&mut held);
            if budget != DEFAULT_POOL_BUDGET {
                assert!(matches!(result, Err(PoolError::BudgetTooSmall { .. })));
                assert_eq!(r.packet().unwrap().credits().frame_bytes, 134217728);
                assert!(held.info().is_none());
                continue;
            }
            result.unwrap();
            assert!(matches!(
                r.next_packet(until()).unwrap(),
                Some(WholeEvent::Packet)
            ));
            assert_eq!(held.credits().frame_bytes, 134217728);
            assert_eq!(r.packet().unwrap().info().unwrap().offset, 134217728);
            assert!(held.data_spans().flatten().all(|&b| b == 0x31));
            assert!(
                r.packet()
                    .unwrap()
                    .data_spans()
                    .flatten()
                    .all(|&b| b == 0x32)
            );
            let s = r.stats().unwrap();
            assert_eq!(
                (s.allocated_blocks, s.idle_blocks, s.waiting_for_credits),
                (512, 0, 0)
            );
            assert_eq!(s.reader_bytes, s.reserved_bytes);
            assert_eq!(
                s.general_bytes,
                held.credits().pinned_capacity_bytes + held.credits().lease_bytes
            );
            assert!(s.used_bytes <= s.budget_bytes);
        }
    });
}

#[test]
fn recovery_truncation_cancel_deadline_and_source_change_fail_closed() {
    support::watchdog(Duration::from_secs(5), || {
        struct Interrupted {
            reads: usize,
            pool: BlockPool,
        }
        impl Read for Interrupted {
            fn read(&mut self, _: &mut [u8]) -> io::Result<usize> {
                self.reads += 1;
                if self.reads == 3 {
                    self.pool.cancel().unwrap();
                }
                Err(io::ErrorKind::Interrupted.into())
            }
        }
        let pool = BlockPool::with_defaults().unwrap();
        let mut r = ProtectedReader::stream(
            Interrupted {
                reads: 0,
                pool: pool.clone(),
            },
            WholePolicy::new(),
            pool,
            ReserveLimits::new().with_progress_blocks(1),
        )
        .unwrap();
        assert!(matches!(
            r.next_packet(until()).unwrap_err().reason,
            ErrorKind::Pool {
                source: PoolError::Cancelled,
                ..
            }
        ));
        assert!(r.next_packet(until()).unwrap().is_none());
        assert_eq!(r.into_inner().reads, 3);
        let pool = BlockPool::with_defaults().unwrap();
        let mut r = ProtectedReader::stream(
            Frames::new(vec![28], 1),
            WholePolicy::new(),
            pool.clone(),
            ReserveLimits::new(),
        )
        .unwrap();
        assert!(matches!(
            r.next_packet(Instant::now()).unwrap_err().reason,
            ErrorKind::Pool {
                source: PoolError::DeadlineExceeded,
                ..
            }
        ));
        assert!(r.packet().is_none());
        assert_eq!(r.position(), 0);
        assert_eq!(pool.stats().unwrap().allocated_blocks, 0);
        drop(r);
        struct Changing(Frames);
        impl Read for Changing {
            fn read(&mut self, b: &mut [u8]) -> io::Result<usize> {
                self.0.read(b)
            }
        }
        impl Seek for Changing {
            fn seek(&mut self, s: SeekFrom) -> io::Result<u64> {
                self.0.seek(s)
            }
        }
        impl StableSource for Changing {
            fn source_stamp(&mut self) -> io::Result<SourceStamp> {
                Ok(SourceStamp::new(
                    self.0.size(),
                    1,
                    u128::from(self.0.pos > 24),
                ))
            }
        }
        let mut r = ProtectedReader::seek_checked(
            Changing(Frames::new(vec![28], 1)),
            WholePolicy::new().with_read_ahead_bytes(24),
            pool.clone(),
            ReserveLimits::new(),
        )
        .unwrap();
        assert!(matches!(
            r.next_packet(until()).unwrap_err().reason,
            ErrorKind::Admission {
                source: AdmissionError::SourceChanged,
                ..
            }
        ));
        assert!(r.packet().is_none());
        assert_eq!(pool.stats().unwrap().reader_bytes, 0);
        drop(r);
        let mut input = vec![0x55; 7];
        Frames::new(vec![28, 28], 1)
            .read_to_end(&mut input)
            .unwrap();
        input.truncate(input.len() - 1);
        let mut r = ProtectedReader::stream(
            std::io::Cursor::new(input),
            WholePolicy::new(),
            pool,
            ReserveLimits::new(),
        )
        .unwrap();
        r.next_packet(until()).unwrap();
        assert_eq!(r.packet().unwrap().info().unwrap().recovered_bytes, 7);
        assert!(matches!(
            r.next_packet(until()).unwrap(),
            Some(WholeEvent::Tail {
                tail: Tail {
                    kind: TailKind::TruncatedPacket,
                    bytes: 27,
                    ..
                },
                ..
            })
        ));
        assert!(r.packet().is_none());
    });
}

#[test]
fn reader_completes_with_general_copy_credits_saturated_and_cancel_is_terminal() {
    support::watchdog(Duration::from_secs(10), || {
        let pool = BlockPool::new(3 * BLOCK_BYTES + 131072).unwrap();
        let mut receiver = PacketBuf::new(pool.clone()).unwrap();
        let mut r = ProtectedReader::stream(
            Frames::new(vec![28, (2 * BLOCK_BYTES) as u32], 1),
            WholePolicy::new().with_read_ahead_bytes(24),
            pool.clone(),
            ReserveLimits::new().with_progress_blocks(2),
        )
        .unwrap();
        r.next_packet(until()).unwrap();
        let mut copies = Vec::new();
        for _ in 0..8192 {
            match r.packet().unwrap().coalesce_until(until()) {
                Ok(copy) => copies.push(copy),
                Err(PoolError::WouldBlock) => break,
                other => panic!("unexpected copy admission: {other:?}"),
            }
        }
        assert!(!copies.is_empty() && copies.len() < 8192);
        assert!(matches!(
            r.packet().unwrap().coalesce_until(until()),
            Err(PoolError::WouldBlock)
        ));
        r.next_packet(until()).unwrap(); // No copy has been returned.
        let s = r.stats().unwrap();
        assert_eq!(s.reader_bytes, s.reserved_bytes);
        assert_eq!(s.waiting_for_credits, 0);
        assert!(s.used_bytes <= s.budget_bytes);
        let packet = r.packet().unwrap();
        let ptr = packet.frame_spans().next().unwrap().as_ptr();
        pool.cancel().unwrap();
        assert!(matches!(
            r.try_transfer_into(&mut receiver),
            Err(PoolError::Cancelled)
        ));
        assert_eq!(
            r.packet().unwrap().frame_spans().next().unwrap().as_ptr(),
            ptr
        );
        assert!(receiver.info().is_none());
        assert!(matches!(
            r.next_packet(until()).unwrap_err().reason,
            ErrorKind::Pool {
                source: PoolError::Cancelled,
                ..
            }
        ));
        assert!(r.next_packet(until()).unwrap().is_none());
    });
}

#[test]
fn next_header_probe_restores_pending_read_ahead_and_empty_input_stays_typed() {
    support::watchdog(Duration::from_secs(5), || {
        struct StableCursor(std::io::Cursor<Vec<u8>>);
        impl Read for StableCursor {
            fn read(&mut self, b: &mut [u8]) -> io::Result<usize> {
                self.0.read(b)
            }
        }
        impl Seek for StableCursor {
            fn seek(&mut self, s: SeekFrom) -> io::Result<u64> {
                self.0.seek(s)
            }
        }
        impl StableSource for StableCursor {
            fn source_stamp(&mut self) -> io::Result<SourceStamp> {
                Ok(SourceStamp::new(self.0.get_ref().len() as u64, 1, 0))
            }
        }
        let p = BLOCK_BYTES as u32 + 28;
        let mut bytes = Vec::new();
        Frames::new(vec![p, 28], 9).read_to_end(&mut bytes).unwrap();
        let pool = BlockPool::new(4 * BLOCK_BYTES + 131072).unwrap();
        let mut r = ProtectedReader::seek_checked(
            StableCursor(std::io::Cursor::new(bytes)),
            WholePolicy::new().with_hard_limit(p),
            pool.clone(),
            ReserveLimits::default(),
        )
        .unwrap();
        r.next_packet(until()).unwrap();
        assert!(
            matches!(r.packet().unwrap().info().unwrap().admission.authorization,
            Authorization::NextHeader {offset,..} if offset == u64::from(p))
        );
        assert!(
            r.packet()
                .unwrap()
                .data_spans()
                .flatten()
                .all(|&b| b == 0x31)
        );
        r.next_packet(until()).unwrap();
        assert_eq!(r.packet().unwrap().info().unwrap().offset, u64::from(p));
        assert_eq!(r.packet().unwrap().data_spans().next().unwrap(), [0x32; 4]);
        let mut other = PacketBuf::new(BlockPool::with_defaults().unwrap()).unwrap();
        assert!(matches!(
            r.try_transfer_into(&mut other),
            Err(PoolError::InvalidRequest)
        ));
        assert!(r.packet().is_some());
        assert!(other.info().is_none());
        drop(r);
        let mut r = ProtectedReader::stream(
            io::empty(),
            WholePolicy::new().with_hard_limit(28),
            pool,
            ReserveLimits::default(),
        )
        .unwrap();
        assert!(matches!(
            r.next_packet(until()).unwrap_err().reason,
            ErrorKind::NoCompletePacket { .. }
        ));
        assert!(r.next_packet(until()).unwrap().is_none());
    });
}

#[test]
fn transfer_exact_fit_counts_all_workspace_and_preserves_refused_source() {
    support::watchdog(Duration::from_secs(5), || {
        fn load(budget: usize) -> (ProtectedReader<Frames>, PacketBuf, BlockPool) {
            let pool = BlockPool::new(budget).unwrap();
            let held = PacketBuf::new(pool.clone()).unwrap();
            let mut r = ProtectedReader::stream(
                Frames::new(vec![28], 1),
                WholePolicy::new()
                    .with_hard_limit(28)
                    .with_read_ahead_bytes(24),
                pool.clone(),
                ReserveLimits::default(),
            )
            .unwrap();
            r.next_packet(until()).unwrap();
            (r, held, pool)
        }
        let (mut low, mut high) = (2 * BLOCK_BYTES, 2 * BLOCK_BYTES + 131072);
        while low < high {
            let mid = low + (high - low) / 2;
            let (mut r, mut held, _) = load(mid);
            match r.try_transfer_into(&mut held) {
                Ok(()) => high = mid,
                Err(PoolError::BudgetTooSmall { .. }) => low = mid + 1,
                other => panic!("unexpected boundary: {other:?}"),
            }
        }
        for budget in [low, low - 1] {
            let (mut r, mut held, pool) = load(budget);
            let before = pool.stats().unwrap();
            if budget == low {
                r.try_transfer_into(&mut held).unwrap();
                let s = pool.stats().unwrap();
                assert_eq!(s.used_bytes + s.reserved_bytes, budget);
                assert!(r.packet().is_none());
                assert!(held.info().is_some());
            } else {
                assert!(
                    matches!(r.try_transfer_into(&mut held),Err(PoolError::BudgetTooSmall{needed,limit,..}) if needed==low && limit==budget)
                );
                assert_eq!(
                    format!("{:?}", pool.stats().unwrap()),
                    format!("{before:?}")
                );
                assert_eq!(r.packet().unwrap().data_spans().next().unwrap(), [0x31; 4]);
                assert!(held.info().is_none());
            }
        }
    });
}

#[test]
fn protected_owner_charges_exact_control_workspace_beyond_buffer_and_reader() {
    let pool = BlockPool::with_defaults().unwrap();
    let cold = pool.stats().unwrap().used_bytes;
    let policy = WholePolicy::new().with_hard_limit(28);
    let buffer = PacketBuf::new(pool.clone()).unwrap();
    let legacy = WholePacketReader::stream(io::empty(), policy, pool.clone()).unwrap();
    let base_workspace = pool.stats().unwrap().used_bytes;
    assert!(base_workspace > cold);
    drop((buffer, legacy));
    assert_eq!(pool.stats().unwrap().used_bytes, cold);

    let reader =
        ProtectedReader::stream(io::empty(), policy, pool.clone(), ReserveLimits::default())
            .unwrap();
    let owned = pool.stats().unwrap();
    assert_eq!(owned.allocated_blocks, 0); // R remains virtual; only workspace grew.
    assert!(owned.reserved_bytes > 0);
    assert_eq!(
        owned.used_bytes,
        base_workspace + std::mem::size_of::<ProtectedReader<io::Empty>>()
    );
    drop(reader);
    assert_eq!(pool.stats().unwrap().used_bytes, cold);
    assert_eq!(pool.stats().unwrap().reserved_bytes, 0);
}

#[test]
fn cancel_with_worker_held_packet_preserves_borrow_and_returns_credits_once() {
    support::watchdog(Duration::from_secs(5), || {
        use std::{sync::mpsc::sync_channel, thread};
        let pool = BlockPool::with_defaults().unwrap();
        let cold = pool.stats().unwrap().used_bytes;
        let mut held = PacketBuf::new(pool.clone()).unwrap();
        let mut r = ProtectedReader::stream(
            Frames::new(vec![28, 28], 1),
            WholePolicy::new(),
            pool.clone(),
            ReserveLimits::new().with_progress_blocks(1),
        )
        .unwrap();
        r.next_packet(until()).unwrap();
        r.try_transfer_into(&mut held).unwrap();
        let (ready, ready_rx) = sync_channel(1);
        let (go, go_rx) = sync_channel(1);
        let worker = thread::spawn(move || {
            let data = held.data_spans().next().unwrap();
            ready.send(()).unwrap();
            go_rx.recv_timeout(Duration::from_secs(3)).unwrap();
            assert_eq!(data, [0x31; 4]);
            drop(held);
        });
        ready_rx.recv_timeout(Duration::from_secs(3)).unwrap();
        let charge = pool.stats().unwrap().general_bytes;
        pool.cancel().unwrap();
        assert!(matches!(
            r.next_packet(until()).unwrap_err().reason,
            ErrorKind::Pool {
                source: PoolError::Cancelled,
                ..
            }
        ));
        drop(r);
        assert_eq!(pool.stats().unwrap().general_bytes, charge);
        go.send(()).unwrap();
        let end = until();
        while !worker.is_finished() {
            assert!(Instant::now() < end);
            thread::yield_now();
        }
        worker.join().unwrap();
        let s = pool.stats().unwrap();
        assert_eq!(
            (
                s.reader_bytes,
                s.general_bytes,
                s.reserved_bytes,
                s.allocated_blocks
            ),
            (0, 0, 0, 0)
        );
        assert_eq!(s.used_bytes, cold);
    });
}

fn copy_fragmented_record_then_next(next: u32) {
    const FRAGMENTS: usize = 600;
    const TEXT: usize = 4096;
    const P: usize = TEXT + 24;
    struct FragmentText(Frames);
    impl Read for FragmentText {
        fn read(&mut self, out: &mut [u8]) -> io::Result<usize> {
            let before = self.0.pos as usize;
            let n = self.0.read(out)?;
            if before < FRAGMENTS * P && before % P >= 24 {
                out[..n].fill(b"ABCDEFGHIJKLMNOPQRSTUVWXYZ"[(before / P) % 26]);
            }
            Ok(n)
        }
    }
    let mut lengths = vec![P as u32; FRAGMENTS];
    lengths.push(next);
    let pool = BlockPool::with_defaults().unwrap();
    let mut reader = ProtectedReader::stream(
        FragmentText(Frames::new(lengths, 1)),
        WholePolicy::new(),
        pool.clone(),
        ReserveLimits::default(),
    )
    .unwrap();
    let cold = pool.stats().unwrap().used_bytes;
    // Independent consumer budget; not added to core B and not TMATS parsing.
    let limit = 3 * 1024 * 1024;
    let mut document = Vec::new();
    document.try_reserve_exact(FRAGMENTS * TEXT).unwrap();
    assert!(document.capacity() + std::mem::size_of_val(&document) <= limit);
    for index in 0..FRAGMENTS {
        reader.next_packet(until()).unwrap();
        let packet = reader.packet().unwrap();
        assert_eq!(packet.info().unwrap().offset, (index * P) as u64);
        assert_eq!(packet.info().unwrap().header.sequence(), index as u8);
        for data in packet.data_spans() {
            assert!(document.len() + data.len() <= limit);
            document.extend_from_slice(data);
        }
        let s = pool.stats().unwrap();
        assert_eq!(
            (
                s.allocated_blocks,
                s.block_allocations,
                s.general_bytes,
                s.waiting_for_credits
            ),
            (1, 1, 0, 0)
        );
        assert_eq!(
            s.used_bytes,
            cold + BLOCK_BYTES + std::mem::size_of::<PooledBlock>()
        );
    }
    assert_eq!(document.len(), FRAGMENTS * TEXT);
    for (index, text) in document.chunks_exact(TEXT).enumerate() {
        assert!(text.iter().all(|&b| b == b'A' + (index % 26) as u8));
    }
    // The caller closes this known synthetic record before consuming the next.
    let closed_length = document.len();
    reader.next_packet(until()).unwrap();
    let packet = reader.packet().unwrap();
    assert_eq!(packet.info().unwrap().offset, (FRAGMENTS * P) as u64);
    assert_eq!(packet.credits().frame_bytes, next as usize);
    assert!(packet.data_spans().flatten().all(|&b| b == 0x89));
    assert_eq!(document.len(), closed_length);
    assert_eq!(
        pool.stats().unwrap().block_allocations,
        (next as usize).div_ceil(BLOCK_BYTES) as u64
    );
}
#[test]
fn fragmented_copy_out_has_constant_core_credits() {
    support::watchdog(Duration::from_secs(5), || {
        copy_fragmented_record_then_next(28)
    });
}
#[test]
#[ignore = "CI-only 600-fragment copy-out followed by real 128 MiB admission"]
fn fragmented_copy_out_then_maximum_frame() {
    support::watchdog(Duration::from_secs(60), || {
        copy_fragmented_record_then_next(DEFAULT_HARD_LIMIT)
    });
}
