
/// Research staging only: the per-worker scratch and block buffers a call may keep.
#[derive(Default)]
pub struct Scratches {
    decoders: Vec<Decoder>,
    free: Vec<Buffer>,
}

/// `candidates` on kept threads: the same intervals and limits.
fn candidates_on(data: &[u8], workers: usize, crew: &crate::room::Crew) -> Option<Vec<u64>> {
    (data.len() as u64).checked_mul(8)?;
    let last = last_probe(data.len());
    let width = last.div_ceil(workers).div_ceil(4).max(1) * 4;
    let parts: Vec<Mutex<Option<Vec<u64>>>> = (0..workers).map(|_| Mutex::new(None)).collect();
    crew.run(workers, &|i| {
        let mut v = Vec::new();
        let mut start = i * width;
        let stop = (start + width).min(last);
        while start < stop {
            let end = (start + (64 << 10)).min(stop);
            find_blocks(data, start, end, &mut v);
            if v.len() > MAX_BLOCKS {
                return;
            }
            start = end;
        }
        *parts[i].lock().unwrap() = Some(v);
    });
    let mut bits = Vec::new();
    for p in parts {
        bits.extend(p.into_inner().unwrap()?);
        if bits.len() > MAX_BLOCKS {
            return None;
        }
    }
    Some(bits)
}

/// `attempt_budget`'s own sequence with the destination, the per-worker scratch and the threads
/// each either made for this call or kept by the caller. When a block does not fit, the epoch has
/// joined with that block planned and unwritten: the room may grow, and the next epoch continues
/// from the same plans and buffers (#3628's `attempt_with`). No block is decoded twice. Returns
/// the output's length, a prefix of the room; on `None` the room's contents mean nothing.
pub fn attempt_room(
    data: &[u8],
    workers: usize,
    room: &mut dyn crate::room::Room,
    kept: Option<&mut Scratches>,
    crew: Option<&crate::room::Crew>,
) -> Option<usize> {
    use std::sync::atomic::Ordering::Relaxed;
    let workers = workers.clamp(1, MAX_WORKERS);
    let bits = match crew {
        Some(c) => candidates_on(data, workers, c)?,
        None => candidates(data, workers)?,
    };
    let mut decode = Decode::new(data, &bits, 1)?;
    let (estimate, n) = budget::shape(data, &bits, &decode.levels, workers)?;
    room.begin(estimate)?;
    let mut fresh = Scratches::default();
    let kept = kept.unwrap_or(&mut fresh);
    decode.decoders = mem::take(&mut kept.decoders);
    crate::room::USED.fetch_add(n as u64, Relaxed);
    crate::room::WARM.fetch_add(decode.decoders.len().min(n) as u64, Relaxed);
    decode.decoders.resize_with(n, Decoder::default);
    let mut carry = State::fresh(bits.len());
    carry.free = mem::take(&mut kept.free);
    let mut at = 0;
    loop {
        crate::room::EPOCHS.fetch_add(1, Relaxed);
        let dst = room.bytes();
        let end = dst.len();
        let state = carry.rebind(&mut dst[at..]);
        let state = match crew {
            Some(c) => decode.epoch_on(state, c)?,
            None => decode.epoch(state)?,
        };
        at = end - state.tail.len();
        let need = state.need;
        carry = state.rebind(&mut []);
        if need == 0 {
            break;
        }
        let want = at.checked_add(need)?;
        let target = if estimate > end { estimate } else { end.saturating_add(end / 2) };
        room.grow(at, want, target.max(want), workers)?;
    }
    kept.free = mem::take(&mut carry.free);
    kept.decoders = mem::take(&mut decode.decoders);
    Some(at)
}

impl Decode<'_> {
    /// `epoch` on kept threads.
    fn epoch_on<'b>(&mut self, state: State<'b>, crew: &crate::room::Crew) -> Option<State<'b>> {
        let pool = Pool {
            state: Mutex::new(state),
            moved: Condvar::new(),
            window: self.decoders.len() * WINDOW_PER_WORKER,
        };
        let n = self.decoders.len();
        let (data, bits, levels, k) = (self.data, self.bits, &self.levels, self.k);
        let each: Vec<Mutex<&mut Decoder>> = self.decoders.iter_mut().map(Mutex::new).collect();
        crew.run(n, &|i| {
            let mut decoder = each[i].lock().unwrap();
            if !matches!(
                catch_unwind(AssertUnwindSafe(|| {
                    pool.worker(data, bits, levels, k, &mut decoder)
                })),
                Ok(Some(()))
            ) {
                pool.cancel();
            }
        });
        drop(each);
        let st = pool.state.into_inner().ok()?;
        if st.failed || (st.need == 0 && (st.front != bits.len() || !valid(data, bits, &st.plans))) {
            return None;
        }
        Some(st)
    }
}
