//! Protected entitlement and atomic zero-copy reader-to-general credit transfer.
use super::*;

#[derive(Debug)]
pub(crate) struct ReaderReserve {
    pool: BlockPool,
}
impl BlockPool {
    pub(crate) fn reserve_reader(&self, blocks: usize) -> Result<ReaderReserve, PoolError> {
        if blocks == 0 {
            return Err(PoolError::InvalidRequest);
        }
        let mut state = self.lock()?;
        if state.cancelled {
            return Err(PoolError::Cancelled);
        }
        if state.assembling || state.reserve_blocks != 0 {
            return Err(PoolError::PolicyConflict);
        }
        let needed = blocks
            .checked_mul(UNIT)
            .and_then(|n| n.checked_add(self.shared.fixed))
            .and_then(|n| n.checked_add(state.workspace))
            .unwrap_or(usize::MAX);
        if needed > self.shared.budget {
            return Err(PoolError::BudgetTooSmall {
                needed,
                limit: self.shared.budget,
            });
        }
        if needed + state.general_bytes() > self.shared.budget {
            return Err(PoolError::WouldBlock);
        }
        state.reserve_blocks = blocks;
        state.reserve_open = true;
        Ok(ReaderReserve { pool: self.clone() })
    }
}
impl ReaderReserve {
    pub(crate) fn frame_feasible(&self, blocks: usize) -> Result<(), PoolError> {
        let state = self.pool.lock()?;
        if state.cancelled {
            return Err(PoolError::Cancelled);
        }
        if !state.reserve_open || state.assembling || state.reader_blocks != 0 {
            return Err(PoolError::PolicyConflict);
        }
        let needed = blocks.saturating_mul(UNIT);
        if needed > state.reserved_bytes() {
            return Err(PoolError::BudgetTooSmall {
                needed,
                limit: state.reserved_bytes(),
            });
        }
        Ok(())
    }
    pub(crate) fn transfer(&self, blocks: &mut [PooledBlock]) -> Result<(), PoolError> {
        let mut state = self.pool.lock()?;
        if state.cancelled {
            return Err(PoolError::Cancelled);
        }
        if !state.reserve_open
            || state.assembling
            || blocks.is_empty()
            || blocks.len() != state.reader_blocks
            || blocks.iter().any(|b| !b.reader)
        {
            return Err(PoolError::PolicyConflict);
        }
        let q = blocks.len() * UNIT;
        let needed = self.pool.shared.fixed + state.workspace + state.reserved_bytes() + q;
        if needed > self.pool.shared.budget {
            return Err(PoolError::BudgetTooSmall {
                needed,
                limit: self.pool.shared.budget,
            });
        }
        if needed + state.general_bytes() > self.pool.shared.budget {
            return Err(PoolError::WouldBlock);
        }
        // Only returnable leases change class. Reader workspace stays in place.
        state.reader_blocks -= blocks.len();
        for block in blocks {
            block.reader = false;
        }
        Ok(())
    }
    pub(crate) fn try_begin(&self, blocks: usize) -> Result<BlockAssembly, PoolError> {
        self.pool.begin_using(blocks, None, true)
    }
}
impl Drop for ReaderReserve {
    fn drop(&mut self) {
        if let Ok(mut state) = self.pool.lock() {
            state.reserve_open = false;
            state.retire_reserve();
            self.pool.shared.changed.notify_all();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn pool() -> BlockPool {
        BlockPool::new(4 * BLOCK_BYTES + 4096).unwrap()
    }
    #[test]
    fn reserve_is_lazy_exact_and_preserved_by_all_general_admissions() {
        let p = pool();
        let fixed = p.stats().unwrap().used_bytes;
        let _w = p.workspace(256).unwrap();
        let r = p.reserve_reader(2).unwrap();
        assert_eq!(p.stats().unwrap().reserved_bytes, 2 * UNIT);
        assert_eq!(p.stats().unwrap().allocated_blocks, 0);
        assert!(matches!(p.try_begin(1), Err(PoolError::PolicyConflict)));
        assert!(matches!(
            p.frame_feasible(1),
            Err(PoolError::PolicyConflict)
        ));
        assert!(matches!(
            p.reserve_reader(1),
            Err(PoolError::PolicyConflict)
        ));
        let capacity = p.shared.budget - fixed - 256 - 2 * UNIT;
        let copy = p.coalescing(capacity, 0).unwrap();
        let before = p.stats().unwrap();
        assert!(matches!(p.coalescing(1, 0), Err(PoolError::WouldBlock)));
        assert!(matches!(p.workspace(1), Err(PoolError::WouldBlock)));
        assert!(matches!(
            p.workspace(capacity + 1),
            Err(PoolError::BudgetTooSmall { .. })
        ));
        assert_eq!(p.stats().unwrap().used_bytes, before.used_bytes);
        let mut a = r.try_begin(2).unwrap();
        let b = [a.try_next_block().unwrap(), a.try_next_block().unwrap()];
        assert_eq!(p.stats().unwrap().used_bytes, p.shared.budget);
        assert_eq!(p.stats().unwrap().reader_bytes, 2 * UNIT);
        assert_eq!(p.stats().unwrap().general_bytes, capacity);
        assert_eq!(p.stats().unwrap().waiting_for_credits, 0);
        drop((b, a, copy, r));
        assert_eq!(p.stats().unwrap().reserved_bytes, 0);
        assert_eq!(p.stats().unwrap().reader_bytes, 0);
    }
    #[test]
    fn registration_accounts_live_general_credits_idle_and_retiring_leases() {
        let p = pool();
        let mut a = p.try_begin(3).unwrap();
        assert!(matches!(
            p.reserve_reader(1),
            Err(PoolError::PolicyConflict)
        ));
        let b = [
            a.try_next_block().unwrap(),
            a.try_next_block().unwrap(),
            a.try_next_block().unwrap(),
        ];
        drop(a);
        let before = p.stats().unwrap().used_bytes;
        assert!(matches!(p.reserve_reader(2), Err(PoolError::WouldBlock)));
        assert_eq!(p.stats().unwrap().used_bytes, before);
        drop(b);
        let r = p.reserve_reader(2).unwrap(); // idle backs R, not double-counted.
        let mut a = r.try_begin(2).unwrap();
        let b = a.try_next_block().unwrap();
        drop(r); // Keep entitlement until outstanding reader work is returned.
        assert!(matches!(p.try_begin(1), Err(PoolError::PolicyConflict)));
        drop(a);
        assert_ne!(p.stats().unwrap().reserved_bytes, 0);
        drop(b);
        assert_eq!(p.stats().unwrap().reserved_bytes, 0);
        drop(p.try_begin(1).unwrap());
    }
    #[test]
    fn idle_backing_is_not_spent_by_copies_and_failures_do_not_evict() {
        let p = pool();
        let mut a = p.try_begin(4).unwrap();
        let b: [_; 4] = std::array::from_fn(|_| a.try_next_block().unwrap());
        drop((b, a));
        let r = p.reserve_reader(2).unwrap();
        let before = p.stats().unwrap();
        let free = p.shared.budget - p.shared.fixed - 2 * UNIT;
        assert!(matches!(
            p.coalescing(free + 1, 0),
            Err(PoolError::BudgetTooSmall { .. })
        ));
        assert_eq!(p.stats().unwrap().idle_blocks, before.idle_blocks);
        let copy = p.coalescing(free, 0).unwrap();
        assert_eq!(p.stats().unwrap().idle_blocks, 2);
        let mut a = r.try_begin(2).unwrap();
        let b = [a.try_next_block().unwrap(), a.try_next_block().unwrap()];
        assert_eq!(p.stats().unwrap().block_allocations, 4);
        assert_eq!(p.stats().unwrap().used_bytes, p.shared.budget);
        p.cancel().unwrap();
        assert!(matches!(a.try_next_block(), Err(PoolError::InvalidRequest)));
        drop((r, a, b, copy));
        assert_eq!(p.stats().unwrap().allocated_blocks, 0);
        assert_eq!(p.stats().unwrap().reserved_bytes, 0);
        assert_eq!(p.stats().unwrap().coalesced_bytes, 0);
    }
    #[test]
    fn registration_exact_fit_one_byte_short_and_no_second_protected_assembly() {
        for short in [false, true] {
            let p = pool();
            let fixed = p.stats().unwrap().used_bytes;
            let _w = p
                .workspace(p.shared.budget - fixed - 2 * UNIT + usize::from(short))
                .unwrap();
            match p.reserve_reader(2) {
                Err(PoolError::BudgetTooSmall { needed, limit }) => {
                    assert!(short);
                    assert_eq!((needed, limit), (p.shared.budget + 1, p.shared.budget));
                    assert_eq!(p.stats().unwrap().reserved_bytes, 0);
                }
                Ok(r) => {
                    assert!(!short);
                    let mut a = r.try_begin(1).unwrap();
                    assert!(matches!(r.try_begin(1), Err(PoolError::PolicyConflict)));
                    let b = a.try_next_block().unwrap();
                    drop(a);
                    assert!(matches!(r.try_begin(1), Err(PoolError::PolicyConflict)));
                    drop(b);
                    drop(r.try_begin(2).unwrap());
                }
                other => panic!("unexpected boundary: {other:?}"),
            }
        }
    }
    #[test]
    fn cancellation_during_unlocked_allocation_returns_reader_claim_once() {
        let worker = std::thread::spawn(|| {
            let p = pool();
            let r = p.reserve_reader(1).unwrap();
            let mut a = r.try_begin(1).unwrap();
            let result = a.next_block_using(None, || {
                assert_eq!(p.stats().unwrap().reader_bytes, UNIT); // mutex is free
                p.cancel()?;
                BlockAssembly::allocate()
            });
            assert!(matches!(result, Err(PoolError::Cancelled)));
            assert_eq!(p.stats().unwrap().reader_bytes, 0);
            assert_eq!(p.stats().unwrap().allocated_blocks, 0);
            drop((a, r));
            assert_eq!(p.stats().unwrap().reserved_bytes, 0);
        });
        let until = Instant::now() + std::time::Duration::from_secs(5);
        while !worker.is_finished() {
            assert!(Instant::now() < until, "allocation held the pool mutex");
            std::thread::yield_now();
        }
        worker.join().unwrap();
    }
    #[test]
    fn registration_drop_preserves_reserve_for_an_empty_open_assembly() {
        let p = pool();
        let r = p.reserve_reader(2).unwrap();
        let mut a = r.try_begin(2).unwrap();
        drop(r); // Assembly is open, but no block has been taken yet.
        let empty = p.stats().unwrap();
        assert_eq!(
            (
                empty.reserved_bytes,
                empty.reader_bytes,
                empty.allocated_blocks
            ),
            (2 * UNIT, 0, 0)
        );
        assert!(matches!(p.try_begin(1), Err(PoolError::PolicyConflict)));
        let b = a.try_next_block().unwrap();
        assert_eq!(p.stats().unwrap().reader_bytes, UNIT);
        assert_eq!(p.stats().unwrap().reserved_bytes, 2 * UNIT);
        drop(a);
        assert_eq!(p.stats().unwrap().reserved_bytes, 2 * UNIT);
        drop(b);
        assert_eq!(p.stats().unwrap().reserved_bytes, 0);
        assert_eq!(p.stats().unwrap().reader_bytes, 0);
        drop(p.try_begin(1).unwrap());
    }
    #[test]
    fn workspace_refusal_counts_warm_idle_without_evicting_it() {
        let p = pool();
        let mut a = p.try_begin(4).unwrap();
        let blocks: [_; 4] = std::array::from_fn(|_| a.try_next_block().unwrap());
        drop((blocks, a)); // No assembly contention can mask the actual-use check.
        let _r = p.reserve_reader(2).unwrap();
        let before = p.stats().unwrap();
        assert_eq!(
            (
                before.idle_blocks,
                before.general_bytes,
                before.reader_bytes
            ),
            (4, 0, 0)
        );
        let bytes = p.shared.budget - p.shared.fixed - before.reserved_bytes;
        assert_eq!(
            p.shared.fixed + before.reserved_bytes + bytes,
            p.shared.budget
        );
        assert!(before.used_bytes + bytes > p.shared.budget);
        assert!(matches!(p.workspace(bytes), Err(PoolError::WouldBlock)));
        assert_eq!(format!("{:?}", p.stats().unwrap()), format!("{before:?}"));
    }
    #[test]
    fn geometry_failure_rollback_and_cancellation() {
        let p = pool();
        assert!(matches!(
            p.reserve_reader(0),
            Err(PoolError::InvalidRequest)
        ));
        assert!(matches!(
            p.reserve_reader(usize::MAX),
            Err(PoolError::BudgetTooSmall { .. })
        ));
        let r = p.reserve_reader(2).unwrap();
        assert!(matches!(
            r.try_begin(3),
            Err(PoolError::BudgetTooSmall { .. })
        ));
        let mut a = r.try_begin(2).unwrap();
        let before = p.stats().unwrap().used_bytes;
        assert!(matches!(
            a.next_block_using(None, || Ok(Vec::new())),
            Err(PoolError::UnexpectedCapacity)
        ));
        assert_eq!(p.stats().unwrap().reader_bytes, 0);
        assert_eq!(p.stats().unwrap().used_bytes, before);
        p.cancel().unwrap();
        assert!(matches!(a.try_next_block(), Err(PoolError::Cancelled)));
        drop((a, r));
        assert_eq!(p.stats().unwrap().reserved_bytes, 0);
    }
}
