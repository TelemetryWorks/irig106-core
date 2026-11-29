//! One owning ordered reader with a protected capacity entitlement.
use super::*;
/// Virtual progress entitlement, never a payload allocation request.
/// ```compile_fail,E0639
/// use irig106_core::ReserveLimits;
/// let _ = ReserveLimits { ..ReserveLimits::new() };
/// ```
#[derive(Debug, Clone, Copy, Default)]
#[non_exhaustive]
pub struct ReserveLimits {
    blocks: Option<usize>,
}
impl ReserveLimits {
    /// Default covers H rounded up to whole blocks, including lease charges.
    pub const fn new() -> Self {
        Self { blocks: None }
    }
    /// Explicit lower/greater progress entitlement. Zero is invalid.
    /// Frames needing more blocks get positioned BudgetTooSmall, never a wait.
    pub const fn with_progress_blocks(mut self, blocks: usize) -> Self {
        self.blocks = Some(blocks);
        self
    }
}
/// Owns and reuses its PacketBuf; borrows never escape its reuse lifetime.
/// Prepare empty receivers before general pressure. No holder quotas or copies.
/// Progress means capacity for the next admitted frame, not guaranteed I/O/OOM,
/// arbitrary retention or completion after cancellation/deadline/source errors.
/// ```compile_fail,E0502
/// use irig106_core::ProtectedReader;
/// fn reuse(r: &mut ProtectedReader<std::io::Empty>, deadline: std::time::Instant) {
///     let packet = r.packet().unwrap();
///     r.next_packet(deadline);
///     println!("{:?}", packet.credits());
/// }
/// ```
pub struct ProtectedReader<R> {
    // Drop blocks before the reader's registration/workspace.
    buffer: PacketBuf,
    inner: WholePacketReader<R>,
    _workspace: Workspace,
}
impl<R: Read> ProtectedReader<R> {
    /// Non-seekable source, using unchanged explicit WholePolicy admission.
    pub fn stream(
        input: R,
        policy: WholePolicy,
        pool: BlockPool,
        limits: ReserveLimits,
    ) -> Result<Self, Error> {
        let buffer = PacketBuf::new(pool.clone()).map_err(pool_error)?;
        let inner = WholePacketReader::stream(input, policy, pool)?;
        Self::register(buffer, inner, limits)
    }
    fn register(
        buffer: PacketBuf,
        mut inner: WholePacketReader<R>,
        limits: ReserveLimits,
    ) -> Result<Self, Error> {
        // Charge all permanent owner/control storage before protecting R.
        let workspace = inner
            .pool
            .workspace(mem::size_of::<Self>())
            .map_err(pool_error)?;
        let blocks = limits
            .blocks
            .unwrap_or((inner.policy.hard as usize).div_ceil(BLOCK_BYTES));
        inner.reserve = Some(inner.pool.reserve_reader(blocks).map_err(pool_error)?);
        Ok(Self {
            buffer,
            inner,
            _workspace: workspace,
        })
    }
    /// Consume the next frame, clearing the prior reader packet. No credit wait.
    /// Body allocation still grows only as bytes arrive, fallibly under B.
    pub fn next_packet(&mut self, deadline: Instant) -> Result<Option<WholeEvent>, Error> {
        self.inner.next_packet_into(&mut self.buffer, deadline)
    }
    /// Borrow the complete current packet; absent after transfer/tail/error.
    pub fn packet(&self) -> Option<&PacketBuf> {
        self.buffer.info.as_ref().map(|_| &self.buffer)
    }
    /// Move leases/metadata into prepaid empty same-pool receiver storage.
    /// Never allocates/copies/waits. Refusal preserves both owners. The reader
    /// keeps its own descriptors/workspace, ready for the next admitted frame.
    pub fn try_transfer_into(&mut self, receiver: &mut PacketBuf) -> Result<(), PoolError> {
        if !self.buffer.pool.same_pool(&receiver.pool)
            || receiver.info.is_some()
            || !receiver.blocks.is_empty()
            || self.buffer.info.is_none()
            || receiver.blocks.capacity() < self.buffer.blocks.len()
        {
            return Err(PoolError::InvalidRequest);
        }
        self.inner
            .reserve
            .as_ref()
            .unwrap()
            .transfer(&mut self.buffer.blocks)?;
        receiver.blocks.append(&mut self.buffer.blocks); // capacity preflighted; source capacity retained
        receiver.info = self.buffer.info.take();
        Ok(())
    }
    /// Accounted pool usage and reserve; not a process-memory measurement.
    pub fn stats(&self) -> Result<PoolStats, PoolError> {
        self.inner.pool.stats()
    }
    /// Logical consumed position, excluding pending read-ahead.
    pub fn position(&self) -> u64 {
        self.inner.position()
    }
    /// Header retained after a positioned H/B/target/reserve refusal.
    pub fn refused_header(&self) -> Option<&Header> {
        self.inner.refused_header()
    }
    /// Explicit discard; never automatic after refusal. Clears prior packet.
    #[allow(clippy::result_large_err)] // Preserve allocation-free typed drain reports.
    pub fn drain_next(&mut self, deadline: Instant) -> Result<Option<DrainEvent>, DrainError> {
        self.buffer.clear();
        self.inner.drain_next(deadline)
    }
    /// Explicit provisional callback chunks; never whole-packet fallback.
    #[allow(clippy::result_large_err)] // Preserve allocation-free typed callback reports.
    pub fn next_chunks<E, F>(
        &mut self,
        deadline: Instant,
        sink: F,
    ) -> Result<Option<ChunkOutcome>, ChunkError<E>>
    where
        F: for<'a> FnMut(ChunkEvent<'a>) -> Result<(), E>,
    {
        self.buffer.clear();
        self.inner.next_chunks(deadline, sink)
    }
    /// Stop and return the physical source; pending read-ahead is discarded.
    pub fn into_inner(self) -> R {
        self.inner.into_inner()
    }
}
impl<R: StableSource> ProtectedReader<R> {
    /// Stable seekable source; preserves probe/restore and source-change checks.
    pub fn seek_checked(
        input: R,
        policy: WholePolicy,
        pool: BlockPool,
        limits: ReserveLimits,
    ) -> Result<Self, Error> {
        let buffer = PacketBuf::new(pool.clone()).map_err(pool_error)?;
        let inner = WholePacketReader::seek_checked(input, policy, pool)?;
        Self::register(buffer, inner, limits)
    }
}
fn pool_error(source: PoolError) -> Error {
    Error {
        reason: ErrorKind::Pool { source },
        position: 0,
        recovery: None,
    }
}
