//! F20. The Program's final extent supplies both the action and the
//! proof of a complete 64-byte window for its following gap.
#![forbid(unsafe_code)]

use super::{action_seed, count, precondition, product, Action, FORWARD};
use crate::{crc, Kernels};

#[cfg(not(all(
    target_arch = "x86_64",
    target_feature = "pclmulqdq",
    target_feature = "ssse3"
)))]
use super::scalar::{advance, group, regular};
#[cfg(all(
    target_arch = "x86_64",
    target_feature = "pclmulqdq",
    target_feature = "ssse3"
))]
use super::vector_fold::{regular, step, vector, REVERSE, SEAM};
#[cfg(all(
    target_arch = "x86_64",
    target_feature = "pclmulqdq",
    target_feature = "ssse3"
))]
use safe_arch::m128i as V;
#[cfg(not(all(
    target_arch = "x86_64",
    target_feature = "pclmulqdq",
    target_feature = "ssse3"
)))]
type V = u128;

const POLICY: u8 = SQ_POLICY;
const CARRY: bool = POLICY == 2;
const WINDOW: usize = u16::MAX as usize + 64;

#[inline(always)]
fn begin(s: u32) -> [V; 4] {
    let mut v = [V::from(0u128); 4];
    v[3] = V::from(precondition(s, 0) as u128);
    v
}

#[inline(always)]
fn close(v: [V; 4]) -> u32 {
    let mut buf = [0; 64];
    for (dst, x) in buf.chunks_exact_mut(16).zip(v) {
        dst.copy_from_slice(&u128::from(x).to_be_bytes());
    }
    crc::update(0, &buf)
}

#[inline(always)]
fn compact(v: [V; 4]) -> u32 {
    // The concatenation has shifts of 48, 32, 16 and 0 bytes.
    // Top bits of the last lane are still arbitrary. First compact
    // them along with the three earlier lanes, before the final fold.
    let last = u128::from(v[3]);
    let mut z = u128::from(last as u64) ^ product::<17>(last, FORWARD[0]);
    for i in 0..3 {
        let x = u128::from(v[i]);
        let k = FORWARD[48 - 16 * i];
        z ^= product::<0>(x, k) ^ product::<17>(x, k);
    }
    debug_assert_eq!(z >> 95, 0);
    let reduced = (z as u64) ^ product::<17>(z, FORWARD[0]) as u64;
    crc::update(0, &reduced.to_be_bytes())
}

#[inline(always)]
fn first_step(v: &mut [V; 4], data: &[u8; 64], r: usize) {
    #[cfg(all(
        target_arch = "x86_64",
        target_feature = "pclmulqdq",
        target_feature = "ssse3"
    ))]
    step(v, FORWARD[r].into(), data, [REVERSE.into(); 4]);
    #[cfg(not(all(
        target_arch = "x86_64",
        target_feature = "pclmulqdq",
        target_feature = "ssse3"
    )))]
    advance(v, FORWARD[r], group(data));
}

#[inline(always)]
fn jump(v: &mut [V; 4], key: u128, data: &[u8; 64], rem: usize) {
    #[cfg(all(
        target_arch = "x86_64",
        target_feature = "pclmulqdq",
        target_feature = "ssse3"
    ))]
    {
        let m = &SEAM[rem];
        let mask = [
            vector(m),
            vector(&m[16..]),
            vector(&m[32..]),
            vector(&m[48..]),
        ];
        step(v, key.into(), data, mask);
    }
    #[cfg(not(all(
        target_arch = "x86_64",
        target_feature = "pclmulqdq",
        target_feature = "ssse3"
    )))]
    {
        let a = group(data);
        let mask = group(&super::MASK[rem..]);
        advance(v, key, std::array::from_fn(|i| a[i] & mask[i]));
    }
}

pub(in crate::open) struct State {
    s: u32,
    lanes: [V; 4],
}

impl State {
    #[inline(always)]
    pub(in crate::open) fn new(s: u32) -> Self {
        Self {
            s,
            lanes: if CARRY { begin(s) } else { [V::from(0u128); 4] },
        }
    }

    #[inline(always)]
    pub(in crate::open) fn current(&self) -> u32 {
        if CARRY {
            close(self.lanes)
        } else {
            self.s
        }
    }

    #[inline(always)]
    pub(in crate::open) fn tile(
        &mut self,
        dst: &[u8],
        start: usize,
        end: usize,
        marks: &mut [Action],
        used: usize,
        slots: &[[u8; 16]],
        k: Kernels,
    ) -> Option<()> {
        let tile = dst.get(start..end)?;
        if used >= marks.len() {
            return None;
        }
        if tile.is_empty() {
            if used != 0 {
                return None;
            }
            count("tile_calls", 1);
            count("empty_tiles", 1);
            count("frame_empty_final", 1);
            return Some(());
        }
        if (!CARRY && used == 0) || tile.len() > u16::MAX as usize || dst.len() < WINDOW {
            count("frame_fallback", 1);
            count("frame_fallback_marks", used);
            let out = super::tile::<128>(self.current(), tile, &marks[..used], slots, k);
            *self = Self::new(out);
            return Some(());
        }
        let base = start.min(dst.len() - WINDOW);
        let frame: &[u8; WINDOW] = dst.get(base..base + WINDOW)?.try_into().ok()?;
        let origin = start - base;
        // On the early tiles origin is zero. On a late tile this backs
        // the window up enough that origin + tile.len() <= WINDOW.
        debug_assert!(origin + tile.len() <= WINDOW);
        marks[used] = Action {
            start: tile.len() as u32,
            code: 0,
            len: 0,
        };
        count("tile_calls", 1);
        count("frame_tiles", 1);
        count("frame_marks", used);
        count("frame_shift", usize::from(origin != 0));
        if used == 0 {
            count("empty_tiles", 1);
            count("frame_unmarked", 1);
        }
        bounded(self, frame, origin, &marks[..=used], slots);
        Some(())
    }
}

#[inline(never)]
fn bounded(
    state: &mut State,
    frame: &[u8; WINDOW],
    origin: usize,
    marks: &[Action],
    slots: &[[u8; 16]],
) {
    // With no real marks in a carried tile, the sentinel itself ends
    // the ordinary prefix. The relative start is after all of its data.
    let end = marks[0].start as usize;
    let r = end % 64;
    let mut first = [0; 64];
    first[64 - r..].copy_from_slice(&frame[origin..origin + r]);
    let mut v = if CARRY { state.lanes } else { begin(state.s) };
    first_step(&mut v, &first, r);
    count("output_read", r);
    count("initial64", 1);
    regular(&mut v, &frame[origin + r..origin + end]);
    for pair in marks.windows(2) {
        let mark = pair[0];
        let n = usize::from(mark.len);
        let from = mark.start as usize + n;
        let stop = pair[1].start as usize;
        let rem = (stop - from) % 64;
        // The producer has committed this >=129 byte word. The next
        // start (or sentinel) is >=from, so both ends are in [64,WINDOW].
        // Narrow only the starts of the corresponding 64-byte groups.
        debug_assert!((129..=16384).contains(&n));
        debug_assert!(from <= stop && origin + stop <= WINDOW);
        let lo = (origin + from + rem - 64) as u16 as usize;
        let hi = (origin + stop - 64) as u16 as usize;
        let data = frame[lo..lo + 64].try_into().unwrap();
        let shift = 128 + ((n + rem - 128) & 0x3fff);
        debug_assert_eq!(shift, n + rem);
        v[3] ^= V::from(action_seed(mark, slots));
        jump(&mut v, FORWARD[shift], data, rem);
        count("output_read", 64);
        count("jump64", 1);
        regular(&mut v, &frame[lo + 64..hi + 64]);
    }
    if CARRY {
        state.lanes = v;
    } else if POLICY == 1 {
        count("frame_compact", 1);
        state.s = compact(v);
    } else {
        state.s = close(v);
    }
}
