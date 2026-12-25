//! The direct route into a room its caller keeps (`crate::into`): `attempt_budget`'s own sequence,
//! except that a block that does not fit makes the room grow instead of refusing the attempt.
use super::*;
use crate::into::{Room, Trace};

/// The workers' scratch and block buffers, kept from one call to the next. Every decode
/// overwrites what it reads of them, as it does from one block to the next.
#[derive(Default)]
pub(crate) struct Spare {
    decoders: Vec<Decoder>,
    free: Vec<Buffer>,
}

/// The output's length, a prefix of the room, or `None` on any refusal, whereupon the room's
/// contents mean nothing. When a block does not fit, the epoch has joined with that block
/// planned and unplaced and every earlier one written: after the growth the next epoch takes up
/// the same plans and buffers, so no block is decoded twice (#3628). It grows only for output that
/// precedes any fault in the input, as `decode_parallel`'s general route does.
pub(crate) fn attempt_into<R: Room>(
    data: &[u8],
    workers: usize,
    room: &mut R,
    spare: &mut Spare,
    trace: &mut Trace,
) -> Option<usize> {
    let workers = workers.clamp(1, MAX_WORKERS);
    let bits = candidates(data, workers)?;
    let mut decode = Decode::new(data, &bits, 1)?;
    let shape = budget::budget(data, &bits, &decode.levels, workers)?;
    room.fit(shape.capacity)?;
    decode.decoders = mem::take(&mut spare.decoders);
    trace.warm = decode.decoders.len().min(shape.workers);
    decode.decoders.resize_with(shape.workers, Decoder::default);
    let mut carry = State::fresh(bits.len());
    carry.free = mem::take(&mut spare.free);
    let mut at = 0;
    loop {
        let dst = room.bytes();
        let end = dst.len();
        let state = decode.epoch(carry.rebind(&mut dst[at..]))?;
        at = end - state.tail.len();
        let need = state.need;
        carry = state.rebind(&mut []);
        if need == 0 {
            break;
        }
        // `epoch` checks the stream structure only once every block is placed. Without this a few
        // hundred bytes, faulty near the start, could have the room grow by gigabytes first.
        if !chained(data, &bits, &carry.plans, carry.front) {
            return None;
        }
        trace.grows += 1;
        room.grow(at, at.checked_add(need)?, end.saturating_add(end / 2))?;
    }
    spare.free = mem::take(&mut carry.free);
    spare.decoders = mem::take(&mut decode.decoders);
    Some(at)
}
