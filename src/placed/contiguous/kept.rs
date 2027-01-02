//! The direct route into a room its caller keeps (`crate::into`): `attempt_budget`'s own sequence,
//! except that a block that does not fit makes the room grow instead of refusing the attempt.
use super::*;
use crate::into::{Room, Trace};

/// The workers' scratch and block buffers, kept from one call to the next. Every decode
/// overwrites what it reads of them, as it does from one block to the next. The frames
/// (`frames::Slab`) are each call's own, so nothing here borrows any: `unlent` leaves them behind.
#[derive(Default)]
pub(crate) struct Spare {
    decoders: Vec<Decoder<'static>>,
    free: Vec<Buffer<'static>>,
}

impl Decoder<'_> {
    /// The worker's own buffers, for a call with other frames
    fn unlent<'g>(self) -> Decoder<'g> {
        Decoder {
            scratch: self.scratch,
            joined: self.joined,
            scan: self.scan,
            syms: self.syms,
            #[cfg(all(feature = "front-ranks", target_arch = "x86_64"))]
            ranks: self.ranks,
            lent: Lent {
                words: self.lent.words,
                ..Lent::default()
            },
        }
    }
}

impl Buffer<'_> {
    /// The block's own buffers, for a call with other frames. A free one holds no frames.
    fn unlent<'g>(self) -> Buffer<'g> {
        #[cfg(feature = "out-scratch-flat")]
        debug_assert!(self.tape.is_empty());
        Buffer {
            tape: Default::default(),
            #[cfg(feature = "out-scratch-flat")]
            program: self.program,
            pre: self.pre,
            runs: self.runs,
            settled_crc: self.settled_crc,
        }
    }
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
    let mut slab = slab(workers, bits.len());
    let mut decode = Decode::new(data, &bits, 1, slab.frames())?;
    let shape = budget::budget(data, &bits, &decode.levels, workers)?;
    room.fit(shape.capacity)?;
    decode.decoders = spare.decoders.drain(..).map(Decoder::unlent).collect();
    trace.warm = decode.decoders.len().min(shape.workers);
    decode.decoders.resize_with(shape.workers, Decoder::default);
    let mut carry = State::fresh(bits.len());
    carry.free = spare.free.drain(..).map(Buffer::unlent).collect();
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
    spare.free = carry.free.into_iter().map(Buffer::unlent).collect();
    spare.decoders = decode.decoders.into_iter().map(Decoder::unlent).collect();
    Some(at)
}
