//! Protected entitlement primitives; the owning reader API is a later slice.
use super::*;

#[cfg(test)]
mod tests {
    use super::*;
    fn pool() -> BlockPool { BlockPool::new(4 * BLOCK_BYTES + 4096).unwrap() }
    #[test]
    fn reserve_is_lazy_exact_and_preserved_by_all_general_admissions() {
        let p = pool();
        let fixed = p.stats().unwrap().used_bytes;
        let _w = p.workspace(256).unwrap();
        let r = p.reserve_reader(2).unwrap();
        assert_eq!(p.stats().unwrap().reserved_bytes, 2 * UNIT);
        assert_eq!(p.stats().unwrap().allocated_blocks, 0);
        assert!(matches!(p.try_begin(1), Err(PoolError::PolicyConflict)));
        assert!(matches!(p.frame_feasible(1), Err(PoolError::PolicyConflict)));
        assert!(matches!(p.reserve_reader(1), Err(PoolError::PolicyConflict)));
        let capacity = p.shared.budget - fixed - 256 - 2 * UNIT;
        let copy = p.coalescing(capacity, 0).unwrap();
        let before = p.stats().unwrap();
        assert!(matches!(p.coalescing(1, 0), Err(PoolError::WouldBlock)));
        assert!(matches!(p.workspace(1), Err(PoolError::WouldBlock)));
        assert!(matches!(p.workspace(capacity + 1), Err(PoolError::BudgetTooSmall {..})));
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
        assert!(matches!(p.reserve_reader(1), Err(PoolError::PolicyConflict)));
        let b = [a.try_next_block().unwrap(), a.try_next_block().unwrap(), a.try_next_block().unwrap()];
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
        let b: [_;4] = std::array::from_fn(|_| a.try_next_block().unwrap());
        drop((b,a));
        let r = p.reserve_reader(2).unwrap();
        let before = p.stats().unwrap();
        let free = p.shared.budget - p.shared.fixed - 2 * UNIT;
        assert!(matches!(p.coalescing(free + 1,0), Err(PoolError::BudgetTooSmall {..})));
        assert_eq!(p.stats().unwrap().idle_blocks, before.idle_blocks);
        let copy = p.coalescing(free,0).unwrap();
        assert_eq!(p.stats().unwrap().idle_blocks, 2);
        let mut a = r.try_begin(2).unwrap();
        let b = [a.try_next_block().unwrap(), a.try_next_block().unwrap()];
        assert_eq!(p.stats().unwrap().block_allocations, 4);
        assert_eq!(p.stats().unwrap().used_bytes, p.shared.budget);
        p.cancel().unwrap();
        assert!(matches!(a.try_next_block(), Err(PoolError::InvalidRequest)));
        drop((r,a,b,copy));
        assert_eq!(p.stats().unwrap().allocated_blocks,0);
        assert_eq!(p.stats().unwrap().reserved_bytes,0);
        assert_eq!(p.stats().unwrap().coalesced_bytes,0);
    }
    #[test]
    fn geometry_failure_rollback_and_cancellation() {
        let p = pool();
        assert!(matches!(p.reserve_reader(0), Err(PoolError::InvalidRequest)));
        assert!(matches!(p.reserve_reader(usize::MAX), Err(PoolError::BudgetTooSmall {..})));
        let r = p.reserve_reader(2).unwrap();
        assert!(matches!(r.try_begin(3), Err(PoolError::BudgetTooSmall {..})));
        let mut a = r.try_begin(2).unwrap();
        let before = p.stats().unwrap().used_bytes;
        assert!(matches!(a.next_block_using(None, || Ok(Vec::new())), Err(PoolError::UnexpectedCapacity)));
        assert_eq!(p.stats().unwrap().reader_bytes, 0);
        assert_eq!(p.stats().unwrap().used_bytes, before);
        p.cancel().unwrap();
        assert!(matches!(a.try_next_block(), Err(PoolError::Cancelled)));
        drop((a,r));
        assert_eq!(p.stats().unwrap().reserved_bytes,0);
    }
}
