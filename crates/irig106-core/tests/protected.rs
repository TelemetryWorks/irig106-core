//! Owning reader reserve, prepared zero-copy hand-off and real-size CI oracle.
use irig106_core::*;
use std::{io::{self, Read, Seek, SeekFrom}, time::{Duration, Instant}};
#[path = "support/watchdog.rs"] mod support;
fn until() -> Instant { Instant::now() + Duration::from_secs(30) }
struct Frames { lengths: Vec<u32>, pos: u64, kind: u8 }
impl Frames {
    fn new(lengths: Vec<u32>, kind: u8) -> Self { Self { lengths, pos: 0, kind } }
    fn size(&self) -> u64 { self.lengths.iter().map(|&p| u64::from(p)).sum() }
}
impl Read for Frames {
    fn read(&mut self, out: &mut [u8]) -> io::Result<usize> {
        let mut start = 0;
        for (index,&p) in self.lengths.iter().enumerate() {
            if self.pos < start + u64::from(p) {
                let at = (self.pos - start) as usize;
                let n = out.len().min(if at < 24 {24-at} else {p as usize-at});
                if at < 24 {
                    let mut h = [0u8;24];
                    h[..2].copy_from_slice(&[0x25,0xeb]);
                    h[4..8].copy_from_slice(&p.to_le_bytes());
                    h[8..12].copy_from_slice(&(p-24).to_le_bytes());
                    h[13]=index as u8; h[15]=self.kind;
                    let sum: u32 = h[..22].chunks_exact(2).map(|w| u32::from(u16::from_le_bytes([w[0],w[1]]))).sum();
                    h[22..24].copy_from_slice(&(sum as u16).to_le_bytes());
                    out[..n].copy_from_slice(&h[at..at+n]);
                } else { out[..n].fill(0x31u8.wrapping_add(index as u8)); }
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
        let p = match from { SeekFrom::Start(p)=>i128::from(p), SeekFrom::Current(n)=>i128::from(self.pos)+i128::from(n), SeekFrom::End(n)=>i128::from(self.size())+i128::from(n) };
        self.pos=u64::try_from(p).map_err(|_| io::Error::other("negative seek"))?; Ok(self.pos)
    }
}
impl StableSource for Frames {
    fn source_stamp(&mut self) -> io::Result<SourceStamp> { Ok(SourceStamp::new(self.size(),1,0)) }
}
#[test]
fn prepared_transfer_preserves_reader_workspace_and_refuses_without_consuming() {
    support::watchdog(Duration::from_secs(5), || {
        let pool=BlockPool::new(5*BLOCK_BYTES+131072).unwrap();
        let mut held=PacketBuf::new(pool.clone()).unwrap();
        let mut r=ProtectedReader::stream(Frames::new(vec![(2*BLOCK_BYTES) as u32;3],1),WholePolicy::new(),pool.clone(),ReserveLimits::new().with_progress_blocks(2)).unwrap();
        assert_eq!(pool.stats().unwrap().allocated_blocks,0);
        assert!(matches!(pool.try_begin(1),Err(PoolError::PolicyConflict)));
        r.next_packet(until()).unwrap();
        let original=r.packet().unwrap();
        let ptr=original.frame_spans().next().unwrap().as_ptr();
        let workspace=original.credits().workspace_bytes;
        // A protected source is already covered by R, not charged twice.
        let copy=original.coalesce_until(until()).unwrap();
        assert_eq!(copy.frame()[24],0x31);
        assert!(matches!(r.try_transfer_into(&mut held),Err(PoolError::WouldBlock)));
        assert_eq!(r.packet().unwrap().frame_spans().next().unwrap().as_ptr(),ptr);
        assert!(held.info().is_none());
        drop(copy);
        r.try_transfer_into(&mut held).unwrap();
        assert!(r.packet().is_none());
        assert_eq!(held.frame_spans().next().unwrap().as_ptr(),ptr);
        assert_eq!(r.stats().unwrap().reader_bytes,0);
        assert!(matches!(r.next_packet(until()).unwrap(),Some(WholeEvent::Packet)));
        assert_eq!(r.packet().unwrap().credits().workspace_bytes,workspace);
        assert_eq!(r.packet().unwrap().info().unwrap().offset,(2*BLOCK_BYTES) as u64);
        assert!(r.packet().unwrap().data_spans().flatten().all(|&b|b==0x32));
        assert!(held.data_spans().flatten().all(|&b|b==0x31));
        assert!(matches!(r.try_transfer_into(&mut held),Err(PoolError::InvalidRequest)));
        assert_eq!(r.stats().unwrap().waiting_for_credits,0);
        assert!(r.stats().unwrap().used_bytes<=r.stats().unwrap().budget_bytes);
    });
}
#[test]
fn lowered_progress_refusal_is_positioned_for_explicit_chunk_or_drain() {
    support::watchdog(Duration::from_secs(5), || {
        for chunks in [false,true] {
            let pool=BlockPool::new(3*BLOCK_BYTES+131072).unwrap();
            let mut r=ProtectedReader::stream(Frames::new(vec![BLOCK_BYTES as u32+4,28],1),WholePolicy::new(),pool.clone(),ReserveLimits::new().with_progress_blocks(1)).unwrap();
            for _ in 0..2 {
                let error=r.next_packet(until()).unwrap_err();
                assert!(matches!(error.reason,ErrorKind::Pool{source:PoolError::BudgetTooSmall{..},..}));
                assert_eq!(r.position(),24); assert!(r.refused_header().is_some());
                assert_eq!(pool.stats().unwrap().allocated_blocks,0);
            }
            if chunks { r.next_chunks(until(), |_| Ok::<(),io::Error>(())).unwrap(); }
            else { r.drain_next(until()).unwrap(); }
            assert!(matches!(r.next_packet(until()).unwrap(),Some(WholeEvent::Packet)));
            assert_eq!(r.packet().unwrap().info().unwrap().offset,BLOCK_BYTES as u64+4);
        }
    });
}
#[test]
fn stable_exact_eof_and_constructor_rollback_keep_existing_semantics() {
    support::watchdog(Duration::from_secs(5), || {
        let pool=BlockPool::new(4*BLOCK_BYTES+131072).unwrap();
        let cold=pool.stats().unwrap().used_bytes;
        assert!(ProtectedReader::stream(Frames::new(vec![28],1),WholePolicy::new(),pool.clone(),ReserveLimits::new()).is_err());
        assert_eq!(pool.stats().unwrap().used_bytes,cold);
        let mut r=ProtectedReader::seek_checked(Frames::new(vec![BLOCK_BYTES as u32+28],9),WholePolicy::new(),pool.clone(),ReserveLimits::new().with_progress_blocks(2)).unwrap();
        r.next_packet(until()).unwrap();
        assert_eq!(r.packet().unwrap().info().unwrap().admission.authorization,Authorization::Unconfirmed(UnconfirmedReason::ExactEof));
        let error=ProtectedReader::stream(Frames::new(vec![28],1),WholePolicy::new(),pool.clone(),ReserveLimits::new().with_progress_blocks(1)).err().unwrap();
        assert!(matches!(error.reason,ErrorKind::Pool{source:PoolError::PolicyConflict,..}));
        let source=r.into_inner();
        assert_eq!(source.pos,source.size());
        assert_eq!(pool.stats().unwrap().reserved_bytes,0);
    });
}
#[test]
#[ignore="real 128 MiB pair executes explicitly in CI on 64-bit OSes and Windows i686"]
fn default_held_max_setup_then_max_packet_is_admitted() {
    support::watchdog(Duration::from_secs(60), || {
        for budget in [DEFAULT_POOL_BUDGET,256*1024*1024] {
            let pool=BlockPool::new(budget).unwrap();
            let mut held=PacketBuf::new(pool.clone()).unwrap();
            let mut r=ProtectedReader::stream(Frames::new(vec![DEFAULT_HARD_LIMIT;2],1),WholePolicy::new(),pool.clone(),ReserveLimits::default()).unwrap();
            assert_eq!(pool.stats().unwrap().allocated_blocks,0);
            assert!(matches!(r.next_packet(until()).unwrap(),Some(WholeEvent::Packet)));
            let result=r.try_transfer_into(&mut held);
            if budget!=DEFAULT_POOL_BUDGET {
                assert!(matches!(result,Err(PoolError::BudgetTooSmall{..})));
                assert_eq!(r.packet().unwrap().credits().frame_bytes,134217728);
                assert!(held.info().is_none()); continue;
            }
            result.unwrap();
            assert!(matches!(r.next_packet(until()).unwrap(),Some(WholeEvent::Packet)));
            assert_eq!(held.credits().frame_bytes,134217728);
            assert_eq!(r.packet().unwrap().info().unwrap().offset,134217728);
            assert!(held.data_spans().flatten().all(|&b|b==0x31));
            assert!(r.packet().unwrap().data_spans().flatten().all(|&b|b==0x32));
            let s=r.stats().unwrap();
            assert_eq!((s.allocated_blocks,s.idle_blocks,s.waiting_for_credits),(512,0,0));
            assert_eq!(s.reader_bytes,s.reserved_bytes);
            assert_eq!(s.general_bytes,held.credits().pinned_capacity_bytes+held.credits().lease_bytes);
            assert!(s.used_bytes<=s.budget_bytes);
        }
    });
}
