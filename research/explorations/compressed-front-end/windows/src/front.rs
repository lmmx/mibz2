//! The records front by traced windows (`README.md` has the design, the prices and what lost).
//!
//! What it leaves is what the shipped `front_avx2_u8` leaves: a record `byte << 8 | rows` for each run in order, runs over
//! 127 rows in pieces, each byte's rows, and the block's length. `None` leaves the block to the shipped front, whose
//! verdict stands: every damaged block, and what this kernel has no arithmetic for.
use std::arch::asm;
use std::arch::x86_64::*;

/// Literals a window, windows a batch
const W: usize = 64;
const LANES: usize = 32;
const BATCH: usize = W * LANES;
/// Symbols the structure pass takes at a time
const CHUNK: usize = 1024;
/// Bytes that pass may read past a chunk
const OVER: usize = 96;
/// The most rows a record holds
const CAP: u32 = 127;
/// The most run symbols of one run that is no error
const DIGITS: u32 = 21;
/// Blocks that may be longer keep the shipped front: a list entry has 24 bits for its byte's rows, and a batch may pass the
/// block's bound by the rows of its short runs and by one bound's worth of long ones before that is seen.
const LONGEST: usize = 4 << 20;
const _: () = assert!(2 * LONGEST + BATCH * (CAP as usize) < 1 << 24);

pub struct Block<'a> {
    pub syms: &'a [u8],
    pub pos256: &'a [u32],
    pub seq: &'a [u8; 256],
    pub eob: u16,
    pub max_len: usize,
}

/// 2,048 literals and what is worked out about them
#[repr(C, align(64))]
struct Batch {
    /// each literal's symbol (rank + 1; 0 for symbol 256) and its run's rows (at most 127)
    s: [u8; BATCH + CHUNK + 64],
    w: [u8; BATCH + CHUNK + 64],
    /// by rows: literal `i` of the 32 windows. The ranks less a bias; the positions traced back; two classes: what brings
    /// a rank under 64 to the scale of the others
    t: [u8; BATCH],
    v: [u8; BATCH],
    off: [u8; BATCH],
    /// each literal's place: a byte (one class), or 16 bits in the order of `SWAP` (two)
    code: [u16; BATCH],
    /// the runs over 127 rows: the literal, the rows
    long: [(u32, u32); BATCH + CHUNK + 1],
    longs: usize,
    n: usize,
}

#[repr(C, align(64))]
struct State {
    /// the list, oldest first, an entry `rows so far << 8 | byte`; 64 new entries after it; two copies used by turns
    x: [[u32; 256 + W + 8]; 2],
    /// the places read in this window hold its stamp
    m: [u8; 256 + W + 32],
    /// a window's widths `<< 8`, in the order of `spread`
    ws: [u32; W],
    /// a chunk of symbols: each and the next in a byte; for each 32 the literals, the widths of 64 and more, and the low half of
    /// the address that the batch's next literal went to
    q: [u8; CHUNK + 64],
    lit: [u32; CHUNK / 32],
    far: [u32; CHUNK / 32],
    places: [u32; CHUNK / 32],
    /// the block's last symbols, with literals after them
    ends: [u8; CHUNK + 2 * OVER],
    batch: [Batch; 2],
}

pub struct Front {
    st: Box<State>,
    pub runs: Vec<u16>,
    pub counts: [u32; 256],
}

impl Default for Front {
    fn default() -> Self {
        // SAFETY: every field is an integer or an array of them
        let st = unsafe { Box::<State>::new_zeroed().assume_init() };
        Front { st, runs: Vec::new(), counts: [0; 256] }
    }
}

/// The tracer's mark where a part begins: nothing without the feature `parts`
#[inline(always)]
fn part(_id: u32) {
    #[cfg(feature = "parts")]
    mibz2::cfe::mark(_id);
}

#[repr(C, align(64))]
struct Tables {
    /// for a set of literals among eight symbols: their places in order; the same plus 8
    pack: [[u8; 8]; 256],
    pack8: [[u8; 8]; 256],
    /// how many they are
    many: [u64; 256],
    /// for a set of dead entries among eight: the places of the others, three bits each; 4 times their number
    live: [u32; 256],
    bytes: [u64; 256],
}
static TABLES: Tables = tables();
const fn tables() -> Tables {
    let mut t = Tables { pack: [[0x80; 8]; 256], pack8: [[0x80; 8]; 256], many: [0; 256], live: [0; 256], bytes: [0; 256] };
    let mut m = 0;
    while m < 256 {
        let (mut k, mut j, mut l) = (0, 0, 0);
        while k < 8 {
            if m >> k & 1 == 1 {
                t.pack[m][j] = k as u8;
                t.pack8[m][j] = k as u8 + 8;
                j += 1;
            } else {
                t.live[m] |= (k as u32) << (3 * l);
                l += 1;
            }
            k += 1;
        }
        t.many[m] = j as u64;
        t.bytes[m] = 4 * l as u64;
        m += 1;
    }
    t
}

impl Front {
    /// The block's records in `runs`, each byte's rows in `counts`, its length returned; or `None`, both then unsaid.
    pub fn front(&mut self, b: &Block) -> Option<usize> {
        if !(std::is_x86_feature_detected!("avx2")
            && std::is_x86_feature_detected!("bmi1")
            && std::is_x86_feature_detected!("bmi2")
            && std::is_x86_feature_detected!("lzcnt")
            && std::is_x86_feature_detected!("popcnt"))
        {
            return None;
        }
        // places for the alphabet; positions past it hold what `seq` has there, as in the shipped list
        let la = usize::from(b.eob).saturating_sub(1).clamp(1, 256).next_multiple_of(16);
        // SAFETY: the CPU has every feature these enable
        unsafe {
            if la <= 192 {
                self.block::<false>(b, la)
            } else {
                self.block::<true>(b, la)
            }
        }
    }

    #[target_feature(enable = "avx2,bmi1,bmi2,lzcnt,popcnt")]
    unsafe fn block<const TWO: bool>(&mut self, b: &Block, la: usize) -> Option<usize> {
        let m = b.syms.len();
        if b.max_len > LONGEST || m >= 1 << 24 {
            return None;
        }
        let st = &mut *self.st as *mut State;
        // ---- the list, and the run before the first literal, which is of its first byte
        let mut sum0 = 0u32;
        for p in 0..la {
            (*st).x[0][la - 1 - p] = u32::from(b.seq[p]);
            sum0 += u32::from(b.seq[p]);
        }
        (*st).m = [0; 256 + W + 32];
        let digits = b.syms.iter().take(DIGITS as usize + 1).take_while(|&&s| s < 2).count();
        if digits > DIGITS as usize {
            return None;
        }
        let open: u32 = b.syms[..digits].iter().enumerate().map(|(k, &s)| (1 + u32::from(s)) << k).sum();
        if open as usize > b.max_len {
            return None;
        }
        // A record a literal, and further ones only for a run over 127 rows, whose rows are held to `max_len`. A window writes 64
        // whatever it has, and a store at most 16 past what it means.
        self.runs.clear();
        self.runs.reserve(m + b.max_len / CAP as usize + 2 + 2 * W + 32);
        let out0 = self.runs.as_mut_ptr();
        let mut out = out0;
        if open > 0 {
            (*st).x[0][la - 1] += open << 8;
            out = pieces(out, u16::from(b.seq[0]) << 8, open);
        }
        let mut work = Work { st, la, turn: 0, stamp: 0, big: open as usize, max_len: b.max_len, top: _mm256_setzero_si256() };

        // ---- the batches
        let mut src = Source { syms: b.syms, pos256: b.pos256, at: 0 };
        let mut cur = &mut (*st).batch[0] as *mut Batch;
        let mut next = &mut (*st).batch[1] as *mut Batch;
        ((*cur).n, (*cur).longs) = (0, 0);
        work.fill(&mut src, cur)?;
        let mut lits = 0;
        if (*cur).n > 0 {
            rows_in::<TWO>(cur);
            trace::<TWO, true>(cur);
            rows_out::<TWO>(cur, la);
        }
        while (*cur).n > 0 {
            let n = (*cur).n.min(BATCH);
            lits += n;
            hand_over(cur, next);
            work.fill(&mut src, next)?;
            let mut at = Place { k: 0, l: 0, l1: 0, out };
            if (*next).n > 0 {
                // The next batch's trace: what lies inside the eights of rows here, and the 28 pairs of eights in the loops over the
                // first 28 windows of this batch, which is full since another follows
                part(11);
                rows_in::<TWO>(next);
                part(12);
                trace::<TWO, false>(next);
                work.windows::<TWO, true>(cur, PAIRS.len(), next, &mut at);
                work.windows::<TWO, false>(cur, LANES, next, &mut at);
                part(11);
                rows_out::<TWO>(next, la);
            } else {
                work.windows::<TWO, false>(cur, n.div_ceil(W), next, &mut at);
            }
            part(16);
            out = work.last(cur, &mut at);
            // the rows so far, from the list's entries
            if work.rows(sum0) as usize > b.max_len {
                return None;
            }
            std::mem::swap(&mut cur, &mut next);
        }
        if !src.pos256.is_empty() || _mm256_movemask_epi8(_mm256_cmpeq_epi8(work.top, _mm256_min_epu8(work.top, _mm256_set1_epi8(la.min(255) as u8 as i8)))) != -1 {
            return None;
        }
        out = out.sub(lits.next_multiple_of(W) - lits);
        let n = work.rows(sum0) as usize;
        if n > b.max_len {
            return None;
        }
        self.counts = [0; 256];
        for &e in &(&(*st).x)[work.turn][..la] {
            self.counts[(e & 255) as usize] += e >> 8;
        }
        self.runs.set_len(out.offset_from(out0) as usize);
        Some(n)
    }
}

/// A run's records but for its last are of 127 rows. Stores up to 15 past the last.
#[inline]
#[target_feature(enable = "avx2,bmi1,bmi2,lzcnt,popcnt")]
unsafe fn pieces(out: *mut u16, byte: u16, rows: u32) -> *mut u16 {
    let more = ((rows - 1) / CAP) as usize;
    let v = _mm256_set1_epi16((byte | CAP as u16) as i16);
    let mut k = 0;
    while k < more {
        _mm256_storeu_si256(out.add(k).cast(), v);
        k += 16;
    }
    *out.add(more) = byte | (rows - CAP * more as u32) as u16;
    out.add(more + 1)
}

struct Source<'a> {
    syms: &'a [u8],
    pos256: &'a [u32],
    at: usize,
}

struct Work {
    st: *mut State,
    la: usize,
    /// which copy of the list is the present one
    turn: usize,
    stamp: u32,
    /// the rows of runs over 127
    big: usize,
    max_len: usize,
    /// the largest symbol in each lane
    top: __m256i,
}

/// What a batch has past its 2,048 literals begins the next
#[target_feature(enable = "avx2,bmi1,bmi2,lzcnt,popcnt")]
unsafe fn hand_over(from: *mut Batch, to: *mut Batch) {
    let n = (*from).n.saturating_sub(BATCH);
    let (s, w) = ((*from).s.as_ptr().add(BATCH), (*from).w.as_ptr().add(BATCH));
    let (s1, w1) = ((*to).s.as_mut_ptr(), (*to).w.as_mut_ptr());
    let mut k = 0;
    while k < n {
        _mm256_store_si256(s1.add(k).cast(), _mm256_load_si256(s.add(k).cast()));
        _mm256_store_si256(w1.add(k).cast(), _mm256_load_si256(w.add(k).cast()));
        k += 32;
    }
    (*to).n = n;
    (*to).longs = 0;
    for k in 0..(*from).longs {
        let (i, w) = (*from).long[k];
        if i as usize >= BATCH {
            (*to).long[(*to).longs] = (i - BATCH as u32, w);
            (*to).longs += 1;
        }
    }
}

impl Work {
    /// The rows in the list's entries
    #[target_feature(enable = "avx2,bmi1,bmi2,lzcnt,popcnt")]
    unsafe fn rows(&self, bytes: u32) -> u32 {
        let x = (*self.st).x[self.turn].as_ptr();
        let mut a = _mm256_setzero_si256();
        let mut k = 0;
        while k < self.la {
            a = _mm256_add_epi32(a, _mm256_load_si256(x.add(k).cast()));
            k += 8;
        }
        let v: [u32; 8] = std::mem::transmute(a);
        // (the sum is under 2^32: the rows are under 2^24, and the 256 bytes' own sum is what is taken away)
        v.iter().fold(0u32, |a, &b| a.wrapping_add(b)).wrapping_sub(bytes) >> 8
    }

    /// Literals until the batch has 2,048 or the symbols are over; then literals that change nothing, to its end
    #[target_feature(enable = "avx2,bmi1,bmi2,lzcnt,popcnt")]
    unsafe fn fill(&mut self, src: &mut Source, b: *mut Batch) -> Option<()> {
        part(10);
        let m = src.syms.len();
        while (*b).n < BATCH && src.at < m {
            let left = m - src.at;
            let n = left.min(CHUNK);
            let s = if left >= CHUNK + OVER {
                src.syms.as_ptr().add(src.at)
            } else {
                let e = &mut (*self.st).ends;
                e[..left].copy_from_slice(&src.syms[src.at..]);
                e[left..].fill(2);
                e.as_ptr()
            };
            let turns = n.div_ceil(64) * 2;
            self.structure(b, s, turns)?;
            (*b).n -= 32 * turns - n;
            // symbol 256 is a 255 whose place is in the side list
            while let Some((&p, rest)) = src.pos256.split_first() {
                let p = (p as usize).wrapping_sub(src.at);
                if p >= n {
                    if p >= m {
                        return None;
                    }
                    break;
                }
                if *s.add(p) != 255 {
                    return None;
                }
                let lit = &(*self.st).lit;
                let k = (lit[p / 32] & ((1 << (p % 32)) - 1)).count_ones();
                (*b).s[self.place(b, p / 32) + k as usize] = 0;
                src.pos256 = rest;
            }
            src.at += n;
        }
        if (*b).n < BATCH {
            let n = (*b).n;
            (&mut (*b).s)[n..BATCH].fill(1);
            (&mut (*b).w)[n..BATCH].fill(0);
        }
        Some(())
    }

    /// The literals among `32 * turns` symbols from `s`, and their runs' rows, after the batch's others.
    ///
    /// # Safety
    /// `s` is readable for `32 * turns + OVER` bytes, `turns` is even and at most `CHUNK / 32`, and the batch has fewer than `BATCH`
    /// literals. (So a store of 8 ends inside the batch's arrays, which have room for a chunk more and 64.)
    #[inline]
    #[target_feature(enable = "avx2,bmi1,bmi2,lzcnt,popcnt")]
    unsafe fn structure(&mut self, b: *mut Batch, s: *const u8, turns: usize) -> Option<()> {
        let st = self.st;
        let two = _mm256_set1_epi8(2);
        let (q, lit) = ((*st).q.as_mut_ptr(), (*st).lit.as_mut_ptr());
        // Two symbols of 0 (one row), 1 (two) or 2 (a literal) in a byte, the first in bits 0-1, the next in bits 2-3
        macro_rules! codes {
            ($v:expr) => {{
                let p = s.add(32 * $v);
                let c = _mm256_min_epu8(two, _mm256_loadu_si256(p.cast()));
                let d = _mm256_min_epu8(two, _mm256_loadu_si256(p.add(1).cast()));
                _mm256_or_si256(c, _mm256_slli_epi16::<2>(d))
            }};
        }
        macro_rules! first {
            ($at:literal, $lit:literal) => {
                concat!(
                    "vpminub {c}, {two}, ymmword ptr [{p} + ", $at, "]\n",
                    "vpminub {d}, {two}, ymmword ptr [{p} + ", $at, " + 1]\n",
                    "vpsllw {d}, {d}, 2\n",
                    "vpor {c}, {c}, {d}\n",
                    "vmovdqa ymmword ptr [{q} + ", $at, "], {c}\n",
                    // (a literal's own bits are 2)
                    "vpsllw {c}, {c}, 6\n",
                    "vpmovmskb {m:e}, {c}\n",
                    "mov dword ptr [{lit} + ", $lit, "], {m:e}\n",
                )
            };
        }
        asm!(
            ".p2align 5",
            "2:",
            first!("0", "0"),
            first!("32", "4"),
            first!("64", "8"),
            first!("96", "12"),
            "sub {p}, -128",
            "sub {q}, -128",
            "add {lit}, 16",
            "cmp {q}, {end}",
            "jb 2b",
            p = inout(reg) s => _, q = inout(reg) q => _, lit = inout(reg) lit => _, end = in(reg) q.add(32 * turns), m = out(reg) _,
            two = in(ymm_reg) two, c = out(ymm_reg) _, d = out(ymm_reg) _, options(nostack),
        );
        _mm256_store_si256(q.add(32 * turns).cast(), codes!(turns));
        // by such a byte: one more than the two symbols' rows; whether both are run symbols; 4 and 16 times their rows
        macro_rules! lanes {
            ($($x:expr),*) => { _mm256_broadcastsi128_si256(_mm_setr_epi8($($x),*)) };
        }
        let one = lanes!(4, 5, 1, 0, 6, 7, 1, 0, 2, 3, 1, 0, 0, 0, 0, 0);
        let both = lanes!(-1, -1, 0, 0, -1, -1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0);
        let four = lanes!(12, 16, 0, 0, 20, 24, 0, 0, 4, 8, 0, 0, 0, 0, 0, 0);
        let sixteen = lanes!(48, 64, 0, 0, 80, 96, 0, 0, 16, 32, 0, 0, 0, 0, 0, 0);
        // sixteen symbols: `$lit` their masks, `$x` and `$y` the symbols and the widths
        macro_rules! close_up {
            ($lit:expr, $x:literal, $y:literal) => {
                concat!(
                    "movzx {i:e}, byte ptr [{lit} + ", $lit, "]\n",
                    "movzx {j:e}, byte ptr [{lit} + ", $lit, " + 1]\n",
                    "vmovq {k:x}, qword ptr [{t} + 8*{i}]\n",
                    "vmovhps {k:x}, {k:x}, qword ptr [{t} + 8*{j} + 2048]\n",
                    "vpshufb {", $x, ":x}, {", $x, ":x}, {k:x}\n",
                    "vpshufb {", $y, ":x}, {", $y, ":x}, {k:x}\n",
                    "vmovq qword ptr [{to}], {", $x, ":x}\n",
                    "vmovq qword ptr [{to} + {apart}], {", $y, ":x}\n",
                    "add {to}, qword ptr [{t} + 8*{i} + 4096]\n",
                    "vmovhps qword ptr [{to}], {", $x, ":x}\n",
                    "vmovhps qword ptr [{to} + {apart}], {", $y, ":x}\n",
                    "add {to}, qword ptr [{t} + 8*{j} + 4096]\n",
                )
            };
        }
        // 32 symbols: `$at` their place, `$lit` that of their masks
        macro_rules! second {
            ($at:literal, $lit:literal) => {
                concat!(
                    "mov dword ptr [{lit} + ", $lit, " + {places}], {to:e}\n",
                    "vmovdqu {a}, ymmword ptr [{q} + ", $at, " + 1]\n",
                    "vmovdqu {c}, ymmword ptr [{q} + ", $at, " + 3]\n",
                    "vpshufb {e}, {sixteen}, ymmword ptr [{q} + ", $at, " + 5]\n",
                    "vpshufb {f}, {both}, {c}\n",
                    "vpand {e}, {e}, {f}\n",
                    "vpshufb {c}, {four}, {c}\n",
                    "vpaddb {e}, {e}, {c}\n",
                    "vpshufb {f}, {both}, {a}\n",
                    "vpand {e}, {e}, {f}\n",
                    "vpshufb {a}, {one}, {a}\n",
                    "vpaddb {a}, {a}, {e}\n",
                    "vpcmpgtb {e}, {a}, {big}\n",
                    "vpmovmskb {i:e}, {e}\n",
                    "mov dword ptr [{lit} + ", $lit, " + {far}], {i:e}\n",
                    "vmovdqu {c}, ymmword ptr [{p} + ", $at, "]\n",
                    "vpmaxub {top}, {top}, {c}\n",
                    "vmovdqu {f:x}, xmmword ptr [{p} + ", $at, " + 16]\n",
                    "vextracti128 {e:x}, {a}, 1\n",
                    close_up!($lit, "c", "a"),
                    close_up!(concat!($lit, " + 2"), "f", "e"),
                )
            };
        }
        let start = (*b).s.as_mut_ptr().add((*b).n);
        let end: *mut u8;
        asm!(
            ".p2align 5",
            "2:",
            second!("0", "0"),
            second!("32", "4"),
            "add {p}, 64",
            "add {q}, 64",
            "add {lit}, 8",
            "cmp {q}, {end}",
            "jb 2b",
            p = inout(reg) s => _, q = inout(reg) q => _, lit = inout(reg) lit => _, end = in(reg) q.add(32 * turns),
            to = inout(reg) start => end, t = in(reg) &TABLES, i = out(reg) _, j = out(reg) _,
            apart = const std::mem::offset_of!(Batch, w) - std::mem::offset_of!(Batch, s),
            far = const std::mem::offset_of!(State, far) - std::mem::offset_of!(State, lit),
            places = const std::mem::offset_of!(State, places) - std::mem::offset_of!(State, lit),
            one = in(ymm_reg) one, both = in(ymm_reg) both, four = in(ymm_reg) four, sixteen = in(ymm_reg) sixteen,
            big = in(ymm_reg) _mm256_set1_epi8(63), top = inout(ymm_reg) self.top,
            a = out(ymm_reg) _, c = out(ymm_reg) _, e = out(ymm_reg) _, f = out(ymm_reg) _, k = out(ymm_reg) _, options(nostack),
        );
        (*b).n = end.offset_from((*b).s.as_ptr()) as usize;

        // ---- runs of six run symbols or more
        let zero = _mm256_setzero_si256();
        let f = |k: usize| {
            let m = _mm256_and_si256(_mm256_load_si256((*st).far.as_ptr().add(8 * k).cast()), _mm256_load_si256(lit.add(8 * k).cast()));
            _mm256_cmpeq_epi32(m, zero)
        };
        let none = _mm256_packs_epi16(_mm256_packs_epi32(f(0), f(1)), _mm256_packs_epi32(f(2), f(3)));
        let none = _mm256_permutevar8x32_epi32(none, _mm256_setr_epi32(0, 4, 1, 5, 2, 6, 3, 7));
        let some = !_mm256_movemask_epi8(none) as u32 & (u32::MAX >> (32 - turns));
        if some != 0 {
            return self.far(b, s, some);
        }
        Some(())
    }

    /// The number of the literal that a chunk's `v`th 32 symbols begin with (the batch's arrays are shorter than 2^32)
    #[inline]
    unsafe fn place(&self, b: *const Batch, v: usize) -> usize {
        (*self.st).places[v].wrapping_sub((*b).s.as_ptr() as usize as u32) as usize
    }

    /// The runs of six run symbols or more in the 32s of symbols that `some` names: those of seven are over 127 rows, and are noted
    #[inline(never)]
    #[target_feature(enable = "avx2,bmi1,bmi2,lzcnt,popcnt")]
    unsafe fn far(&mut self, b: *mut Batch, s: *const u8, mut some: u32) -> Option<()> {
        let st = self.st;
        let one = _mm256_set1_epi8(1);
        let mut longs = (*b).longs;
        while some != 0 {
            let v = some.trailing_zeros() as usize;
            let lit = (*st).lit[v];
            let mut far = (*st).far[v] & lit;
            while far != 0 {
                let j = far.trailing_zeros();
                // (at most 31 + 1 + 32 bytes from the 32's first)
                let x = _mm256_loadu_si256(s.add(32 * v + j as usize + 1).cast());
                let k = (!_mm256_movemask_epi8(_mm256_cmpeq_epi8(_mm256_min_epu8(x, one), x)) as u32).trailing_zeros();
                if k > DIGITS {
                    return None;
                }
                let ones = _mm256_movemask_epi8(_mm256_cmpeq_epi8(x, one)) as u32;
                let rows = (1 << k) + (ones & ((1 << k) - 1));
                let i = self.place(b, v) as u32 + (lit & ((1 << j) - 1)).count_ones();
                // (written always, kept if it is one: which of the two is not foreseen)
                *(*b).long.as_mut_ptr().add(longs) = (i, rows);
                longs += usize::from(k > 6);
                self.big += rows as usize;
                far &= far - 1;
            }
            some &= some - 1;
        }
        (*b).longs = longs;
        (self.big <= self.max_len).then_some(())
    }

    /// The windows of a batch from `at` to `to`, their places known: records, and the list after them. `WOVEN`: and the next batch's
    /// trace, a pair of eights a window.
    #[inline]
    #[target_feature(enable = "avx2,bmi1,bmi2,lzcnt,popcnt")]
    unsafe fn windows<const TWO: bool, const WOVEN: bool>(&mut self, b: *mut Batch, to: usize, next: *mut Batch, at: &mut Place) {
        let (st, la) = (self.st, self.la);
        let long = (*b).long.as_mut_ptr();
        // no literal is this far
        *long.add((*b).longs) = (u32::MAX, 0);
        for k in at.k..to {
            part(13);
            let x = (*st).x[self.turn].as_mut_ptr();
            let y = (*st).x[1 - self.turn].as_mut_ptr();
            let w = (*b).w.as_ptr().add(W * k);
            self.stamp += 1;
            if self.stamp == 256 {
                (*st).m = [0; 256 + W + 32];
                self.stamp = 1;
            }
            spread((*st).ws.as_mut_ptr(), w);
            while ((*long.add(at.l)).0 as usize) < W * (k + 1) {
                let (i, rows) = *long.add(at.l);
                (*st).ws[spread_at(i as usize % W)] = rows << 8;
                at.l += 1;
            }
            let code = (*b).code.as_ptr().cast::<u8>().add(if TWO { 2 * W * k } else { W * k });
            let (rows, moves) = if WOVEN { PAIRS[k] } else { (0, 0) };
            let (rows, moves) = ((*next).v.as_mut_ptr().add(rows as usize), (*next).t.as_ptr().add(moves as usize));
            read::<TWO, WOVEN>(code, x, (*st).ws.as_ptr(), (*st).m.as_mut_ptr(), x.add(la), self.stamp as u8, rows, moves);
            part(14);
            // the window before's records, whose entries are out of the store queue
            if k > 0 {
                at.out = records(at.out, y.add(la), w.sub(W), long, &mut at.l1, W * (k - 1));
            }
            part(15);
            pack(x, y, (*st).m.as_ptr(), (la + W).next_multiple_of(32), self.stamp as u8);
            self.turn = 1 - self.turn;
        }
        at.k = to;
    }

    /// The last window's records
    #[inline]
    #[target_feature(enable = "avx2,bmi1,bmi2,lzcnt,popcnt")]
    unsafe fn last(&mut self, b: *mut Batch, at: &mut Place) -> *mut u16 {
        let e = (*self.st).x[1 - self.turn].as_ptr().add(self.la);
        records(at.out, e, (*b).w.as_ptr().add(W * (at.k - 1)), (*b).long.as_ptr(), &mut at.l1, W * (at.k - 1))
    }
}

/// Where the windows of a batch stand: the next window, its first long run, that of the next records, and where they go
struct Place {
    k: usize,
    l: usize,
    l1: usize,
    out: *mut u16,
}

/// The rows of the trace by eights, each after the moves of every eight before it, the nearest first: where they begin
static PAIRS: [(u16, u16); 28] = pairs();
const fn pairs() -> [(u16, u16); 28] {
    let mut p = [(0, 0); 28];
    let (mut n, mut i) = (0, 1);
    while i < 8 {
        let mut u = i;
        while u > 0 {
            u -= 1;
            p[n] = (256 * i as u16, 256 * u as u16);
            n += 1;
        }
        i += 1;
    }
    p
}

/// A window's records from its entries and widths
#[inline]
#[target_feature(enable = "avx2,bmi1,bmi2,lzcnt,popcnt")]
unsafe fn records(out: *mut u16, e: *const u32, w: *const u8, long: *const (u32, u32), l: &mut usize, from: usize) -> *mut u16 {
    let ff = _mm256_set1_epi32(255);
    // after the packs, 32-bit pieces: literals 0-3 8-11 16-19 24-27, then 4-7 12-15 20-23 28-31; wanted 0-7 16-23, 8-15 24-31
    let order = _mm256_setr_epi32(0, 4, 2, 6, 1, 5, 3, 7);
    for h in 0..2 {
        let g = |k: usize| _mm256_and_si256(ff, _mm256_load_si256(e.add(32 * h + 8 * k).cast()));
        let a = _mm256_packus_epi16(_mm256_packus_epi32(g(0), g(1)), _mm256_packus_epi32(g(2), g(3)));
        let a = _mm256_permutevar8x32_epi32(a, order);
        let w = _mm256_permute4x64_epi64::<0b11_01_10_00>(_mm256_load_si256(w.add(32 * h).cast()));
        _mm256_storeu_si256(out.add(32 * h).cast(), _mm256_unpacklo_epi8(w, a));
        _mm256_storeu_si256(out.add(32 * h + 16).cast(), _mm256_unpackhi_epi8(w, a));
    }
    if ((*long.add(*l)).0 as usize) < from + W {
        return in_pieces(out, long, l, from);
    }
    out.add(W)
}

/// A window with runs over 127 rows: each is given its pieces, and the records after it move on
#[inline(never)]
#[target_feature(enable = "avx2,bmi1,bmi2,lzcnt,popcnt")]
unsafe fn in_pieces(mut out: *mut u16, long: *const (u32, u32), l: &mut usize, from: usize) -> *mut u16 {
    let mut r = [0u16; 2 * W];
    std::ptr::copy_nonoverlapping(out, r.as_mut_ptr(), W);
    while ((*long.add(*l)).0 as usize) < from + W {
        let (i, rows) = *long.add(*l);
        let i = i as usize - from;
        // (`out` stands where the window's first record would, had it no long run before this one)
        let next = pieces(out.add(i), r[i] & 0xFF00, rows);
        for h in 0..4 {
            _mm256_storeu_si256(next.add(16 * h).cast(), _mm256_loadu_si256(r.as_ptr().add(i + 1 + 16 * h).cast()));
        }
        out = next.sub(i + 1);
        *l += 1;
    }
    out.add(W)
}

/// Where `spread` puts literal `i`'s width
const fn spread_at(i: usize) -> usize {
    (i & 32) + 8 * (i / 4 % 4) + 4 * (i / 16 % 2) + i % 4
}

/// Widths `<< 8`
#[inline]
#[target_feature(enable = "avx2,bmi1,bmi2,lzcnt,popcnt")]
unsafe fn spread(ws: *mut u32, w: *const u8) {
    for h in 0..2 {
        let x = _mm256_load_si256(w.add(32 * h).cast());
        for g in 0..4 {
            let g0 = 4 * g as i32;
            let k = _mm256_set1_epi32(0x8080_0080u32 as i32);
            let k = _mm256_add_epi32(k, _mm256_slli_epi32::<8>(_mm256_setr_epi32(g0, g0 + 1, g0 + 2, g0 + 3, g0, g0 + 1, g0 + 2, g0 + 3)));
            _mm256_store_si256(ws.add(32 * h + 8 * g).cast(), _mm256_shuffle_epi8(x, k));
        }
    }
}

// ---- transpositions

/// Four rounds of unpacks: byte `c` of lane-half row `k` to byte `k` of row `c`
macro_rules! turned {
    ($r:ident) => {
        for _ in 0..4 {
            let q = $r;
            for k in 0..8 {
                $r[2 * k] = _mm256_unpacklo_epi8(q[k], q[k + 8]);
                $r[2 * k + 1] = _mm256_unpackhi_epi8(q[k], q[k + 8]);
            }
        }
    };
}

/// Literal `i` of the 32 windows side by side, less a bias
#[target_feature(enable = "avx2,bmi1,bmi2,lzcnt,popcnt")]
unsafe fn rows_in<const TWO: bool>(b: *mut Batch) {
    // rank - 64, or rank ^ 0x80 (rank - 128)
    let bias = _mm256_set1_epi8(if TWO { 127 } else { -65 });
    let s = (*b).s.as_ptr();
    let t = (*b).t.as_mut_ptr();
    for c in 0..W / 16 {
        let mut r: [__m256i; 16] = std::array::from_fn(|k| {
            let p = s.add(W * k + 16 * c);
            _mm256_inserti128_si256::<1>(_mm256_castsi128_si256(_mm_load_si128(p.cast())), _mm_load_si128(p.add(16 * W).cast()))
        });
        turned!(r);
        for k in 0..16 {
            _mm256_store_si256(t.add(32 * (16 * c + k)).cast(), _mm256_add_epi8(bias, r[k]));
        }
    }
}

/// The places, window by window
#[target_feature(enable = "avx2,bmi1,bmi2,lzcnt,popcnt")]
unsafe fn rows_out<const TWO: bool>(b: *mut Batch, la: usize) {
    // place = la - 66 - v, or la - 130 - v and 64 more for ranks under 64 (`off`); its low byte
    let from = _mm256_set1_epi8((la as i32 - if TWO { 130 } else { 66 }) as u8 as i8);
    let (v, o) = ((*b).v.as_ptr(), (*b).off.as_ptr());
    let z = if TWO { (*b).t.as_mut_ptr() } else { (*b).code.as_mut_ptr().cast::<u8>() };
    for c in 0..W / 16 {
        let mut r: [__m256i; 16] = std::array::from_fn(|k| {
            let x = _mm256_sub_epi8(from, _mm256_load_si256(v.add(32 * (16 * c + k)).cast()));
            if TWO { _mm256_add_epi8(x, _mm256_load_si256(o.add(32 * (16 * c + k)).cast())) } else { x }
        });
        turned!(r);
        for k in 0..16 {
            let p = z.add(W * k + 16 * c);
            _mm_store_si128(p.cast(), _mm256_castsi256_si128(r[k]));
            _mm_store_si128(p.add(16 * W).cast(), _mm256_extracti128_si256::<1>(r[k]));
        }
    }
    if TWO {
        // A place of 256 or more is a literal's of the same window, so its rank is under 64 and its low byte too; and a
        // rank under 64 has no other place whose low byte is under 64.
        let (one, sixty_three) = (_mm256_set1_epi8(1), _mm256_set1_epi8(63));
        let s = (*b).s.as_ptr();
        let code = (*b).code.as_mut_ptr();
        for k in 0..BATCH / 32 {
            let z = _mm256_load_si256(z.add(32 * k).cast());
            let r = _mm256_sub_epi8(_mm256_load_si256(s.add(32 * k).cast()), one);
            let hi = _mm256_max_epu8(_mm256_max_epu8(r, z), sixty_three);
            let hi = _mm256_and_si256(one, _mm256_cmpeq_epi8(hi, sixty_three));
            _mm256_store_si256(code.add(32 * k).cast(), _mm256_unpacklo_epi8(z, hi));
            _mm256_store_si256(code.add(32 * k + 16).cast(), _mm256_unpackhi_epi8(z, hi));
        }
    }
}

/// The list position of each literal's byte before its window: back through the moves of the literals before it
#[target_feature(enable = "avx2,bmi1,bmi2,lzcnt,popcnt")]
unsafe fn trace<const TWO: bool, const WHOLE: bool>(b: *mut Batch) {
    let t = (*b).t.as_ptr().cast::<__m256i>();
    let v = (*b).v.as_mut_ptr().cast::<__m256i>();
    let o = (*b).off.as_mut_ptr().cast::<__m256i>();
    let less = _mm256_set1_epi8(-1);
    let sixty_four = _mm256_set1_epi8(64);
    for i in 0..W / 8 {
        let mut off = [_mm256_setzero_si256(); 8];
        let mut r: [__m256i; 8] = std::array::from_fn(|k| {
            let x = _mm256_load_si256(t.add(8 * i + k));
            if TWO {
                off[k] = _mm256_and_si256(sixty_four, _mm256_cmpgt_epi8(_mm256_set1_epi8(-64), x));
                _mm256_store_si256(o.add(8 * i + k), off[k]);
                _mm256_add_epi8(_mm256_add_epi8(x, less), off[k])
            } else {
                _mm256_add_epi8(x, less)
            }
        });
        macro_rules! step {
            ($u:expr, $from:expr) => {{
                let m = _mm256_load_si256(t.add($u));
                for k in $from..8 {
                    let m = if TWO { _mm256_adds_epi8(m, off[k]) } else { m };
                    r[k] = _mm256_add_epi8(r[k], _mm256_cmpgt_epi8(m, r[k]));
                }
            }};
        }
        step!(8 * i + 6, 7);
        step!(8 * i + 5, 6);
        step!(8 * i + 4, 5);
        step!(8 * i + 3, 4);
        step!(8 * i + 2, 3);
        step!(8 * i + 1, 2);
        step!(8 * i, 1);
        if WHOLE {
            for u in (0..8 * i).rev() {
                step!(u, 0);
            }
        }
        for k in 0..8 {
            _mm256_store_si256(v.add(8 * i + k), r[k]);
        }
    }
}

// ---- the loop over a window's literals

/// A literal: its place at `$c`, its width at `$w`, its new entry at `$i`; `$more` is what is woven in after it
macro_rules! literal {
    ($size:literal, $c:expr, $w:expr, $i:expr, $more:expr) => {
        concat!(
            "movzx {a:e}, ", $size, " ptr [{code} + ", $c, "]\n",
            "mov {e:e}, dword ptr [{x} + 4*{a}]\n",
            "add {e:e}, dword ptr [{ws} + ", $w, "]\n",
            "mov byte ptr [{m} + {a}], {stamp}\n",
            "mov dword ptr [{new} + ", $i, "], {e:e}\n",
            $more,
        )
    };
}
/// Eight literals: the number of their places' eight, of their widths' two fours, and their own; and what is woven in
macro_rules! eight {
    (1, $c:literal, $w0:literal, $w1:literal, $i:literal, $($m:expr),*) => { eight!(@ "byte", concat!("8*", $c), "1", $w0, $w1, $i, $($m),*) };
    (2, $c:literal, $w0:literal, $w1:literal, $i:literal, $($m:expr),*) => { eight!(@ "word", concat!("16*", $c), "2", $w0, $w1, $i, $($m),*) };
    (@ $size:literal, $c:expr, $by:literal, $w0:literal, $w1:literal, $i:literal, $m0:expr, $m1:expr, $m2:expr, $m3:expr, $m4:expr, $m5:expr, $m6:expr, $m7:expr) => {
        concat!(
            literal!($size, concat!($c, "+0*", $by, "-64"), concat!("16*", $w0, "+0-128"), concat!("32*", $i, "+0-128"), $m0),
            literal!($size, concat!($c, "+1*", $by, "-64"), concat!("16*", $w0, "+4-128"), concat!("32*", $i, "+4-128"), $m1),
            literal!($size, concat!($c, "+2*", $by, "-64"), concat!("16*", $w0, "+8-128"), concat!("32*", $i, "+8-128"), $m2),
            literal!($size, concat!($c, "+3*", $by, "-64"), concat!("16*", $w0, "+12-128"), concat!("32*", $i, "+12-128"), $m3),
            literal!($size, concat!($c, "+4*", $by, "-64"), concat!("16*", $w1, "+0-128"), concat!("32*", $i, "+16-128"), $m4),
            literal!($size, concat!($c, "+5*", $by, "-64"), concat!("16*", $w1, "+4-128"), concat!("32*", $i, "+20-128"), $m5),
            literal!($size, concat!($c, "+6*", $by, "-64"), concat!("16*", $w1, "+8-128"), concat!("32*", $i, "+24-128"), $m6),
            literal!($size, concat!($c, "+7*", $by, "-64"), concat!("16*", $w1, "+12-128"), concat!("32*", $i, "+28-128"), $m7),
        )
    };
}
/// One move of the next batch's trace over one row of eight, `ymm15` its rank
macro_rules! row1 {
    ($k:literal) => {
        concat!("vpcmpgtb ymm14, ymm15, ymm", $k, "\nvpaddb ymm", $k, ", ymm", $k, ", ymm14\n")
    };
}
macro_rules! row2 {
    ($k:literal, $off:expr) => {
        concat!("vpaddsb ymm14, ymm15, ", $off, "\nvpcmpgtb ymm14, ymm14, ymm", $k, "\nvpaddb ymm", $k, ", ymm", $k, ", ymm14\n")
    };
}
/// Eight literals with one move over eight rows: `$u` is the move, from the last of its eight to the first
macro_rules! woven {
    (1, $c:literal, $w0:literal, $w1:literal, $i:literal, $u:literal) => {
        concat!(
            "vmovdqa ymm15, ymmword ptr [{moves} + 32*", $u, "]\n",
            eight!(1, $c, $w0, $w1, $i, row1!("0"), row1!("1"), row1!("2"), row1!("3"), row1!("4"), row1!("5"), row1!("6"), row1!("7")),
        )
    };
    (2, $c:literal, $w0:literal, $w1:literal, $i:literal, $u:literal) => {
        concat!(
            "vmovdqa ymm15, ymmword ptr [{moves} + 32*", $u, "]\n",
            eight!(2, $c, $w0, $w1, $i, row2!("0", "ymm8"), row2!("1", "ymm9"), row2!("2", "ymm10"), row2!("3", "ymm11"), row2!("4", "ymm12"),
                row2!("5", "ymm13"), row2!("6", "ymmword ptr [{rows} + 32*6 + {off}]"), row2!("7", "ymmword ptr [{rows} + 32*7 + {off}]")),
        )
    };
}
macro_rules! rows_load {
    ($($k:literal),*) => { concat!($("vmovdqa ymm", $k, ", ymmword ptr [{rows} + 32*", $k, "]\n"),*) };
}
macro_rules! rows_store {
    ($($k:literal),*) => { concat!($("vmovdqa ymmword ptr [{rows} + 32*", $k, "], ymm", $k, "\n"),*) };
}

/// The window's literals: each one's entry read at its place, its rows added, the place marked dead, the entry written anew.
/// `WOVEN`: and the moves of eight literals, `moves`, undone for the eight rows at `rows`.
///
/// # Safety
/// Every place at `code` is under 256 + `W`; `x` and `m` have as many entries; `new` is `x` and the list's length, `W` entries
/// before the end of `x` or more.
#[inline]
#[target_feature(enable = "avx2,bmi1,bmi2,lzcnt,popcnt")]
#[allow(clippy::too_many_arguments)]
unsafe fn read<const TWO: bool, const WOVEN: bool>(code: *const u8, x: *mut u32, ws: *const u32, m: *mut u8, new: *mut u32, stamp: u8, rows: *mut u8, moves: *const u8) {
    // (the displacements are from the middle, so that each is a byte)
    match (TWO, WOVEN) {
        (true, false) => asm!(
            eight!(2, "0", "0", "2", "0", "", "", "", "", "", "", "", ""),
            eight!(2, "2", "4", "6", "1", "", "", "", "", "", "", "", ""),
            eight!(2, "1", "1", "3", "2", "", "", "", "", "", "", "", ""),
            eight!(2, "3", "5", "7", "3", "", "", "", "", "", "", "", ""),
            eight!(2, "4", "8", "10", "4", "", "", "", "", "", "", "", ""),
            eight!(2, "6", "12", "14", "5", "", "", "", "", "", "", "", ""),
            eight!(2, "5", "9", "11", "6", "", "", "", "", "", "", "", ""),
            eight!(2, "7", "13", "15", "7", "", "", "", "", "", "", "", ""),
            code = in(reg) code.add(64), x = in(reg) x, ws = in(reg) ws.add(32), m = in(reg) m, new = in(reg) new.add(32),
            stamp = in(reg_byte) stamp, a = out(reg) _, e = out(reg) _, options(nostack),
        ),
        (false, false) => asm!(
            eight!(1, "0", "0", "2", "0", "", "", "", "", "", "", "", ""),
            eight!(1, "1", "4", "6", "1", "", "", "", "", "", "", "", ""),
            eight!(1, "2", "1", "3", "2", "", "", "", "", "", "", "", ""),
            eight!(1, "3", "5", "7", "3", "", "", "", "", "", "", "", ""),
            eight!(1, "4", "8", "10", "4", "", "", "", "", "", "", "", ""),
            eight!(1, "5", "12", "14", "5", "", "", "", "", "", "", "", ""),
            eight!(1, "6", "9", "11", "6", "", "", "", "", "", "", "", ""),
            eight!(1, "7", "13", "15", "7", "", "", "", "", "", "", "", ""),
            code = in(reg) code.add(64), x = in(reg) x, ws = in(reg) ws.add(32), m = in(reg) m, new = in(reg) new.add(32),
            stamp = in(reg_byte) stamp, a = out(reg) _, e = out(reg) _, options(nostack),
        ),
        (true, true) => asm!(
            rows_load!("0", "1", "2", "3", "4", "5", "6", "7"),
            "vmovdqa ymm8, ymmword ptr [{rows} + 32*0 + {off}]",
            "vmovdqa ymm9, ymmword ptr [{rows} + 32*1 + {off}]",
            "vmovdqa ymm10, ymmword ptr [{rows} + 32*2 + {off}]",
            "vmovdqa ymm11, ymmword ptr [{rows} + 32*3 + {off}]",
            "vmovdqa ymm12, ymmword ptr [{rows} + 32*4 + {off}]",
            "vmovdqa ymm13, ymmword ptr [{rows} + 32*5 + {off}]",
            woven!(2, "0", "0", "2", "0", "7"),
            woven!(2, "2", "4", "6", "1", "6"),
            woven!(2, "1", "1", "3", "2", "5"),
            woven!(2, "3", "5", "7", "3", "4"),
            woven!(2, "4", "8", "10", "4", "3"),
            woven!(2, "6", "12", "14", "5", "2"),
            woven!(2, "5", "9", "11", "6", "1"),
            woven!(2, "7", "13", "15", "7", "0"),
            rows_store!("0", "1", "2", "3", "4", "5", "6", "7"),
            code = in(reg) code.add(64), x = in(reg) x, ws = in(reg) ws.add(32), m = in(reg) m, new = in(reg) new.add(32),
            stamp = in(reg_byte) stamp, a = out(reg) _, e = out(reg) _, rows = in(reg) rows, moves = in(reg) moves,
            off = const std::mem::offset_of!(Batch, off) - std::mem::offset_of!(Batch, v),
            out("ymm0") _, out("ymm1") _, out("ymm2") _, out("ymm3") _, out("ymm4") _, out("ymm5") _, out("ymm6") _, out("ymm7") _,
            out("ymm8") _, out("ymm9") _, out("ymm10") _, out("ymm11") _, out("ymm12") _, out("ymm13") _, out("ymm14") _, out("ymm15") _,
            options(nostack),
        ),
        (false, true) => asm!(
            rows_load!("0", "1", "2", "3", "4", "5", "6", "7"),
            woven!(1, "0", "0", "2", "0", "7"),
            woven!(1, "1", "4", "6", "1", "6"),
            woven!(1, "2", "1", "3", "2", "5"),
            woven!(1, "3", "5", "7", "3", "4"),
            woven!(1, "4", "8", "10", "4", "3"),
            woven!(1, "5", "12", "14", "5", "2"),
            woven!(1, "6", "9", "11", "6", "1"),
            woven!(1, "7", "13", "15", "7", "0"),
            rows_store!("0", "1", "2", "3", "4", "5", "6", "7"),
            code = in(reg) code.add(64), x = in(reg) x, ws = in(reg) ws.add(32), m = in(reg) m, new = in(reg) new.add(32),
            stamp = in(reg_byte) stamp, a = out(reg) _, e = out(reg) _, rows = in(reg) rows, moves = in(reg) moves,
            out("ymm0") _, out("ymm1") _, out("ymm2") _, out("ymm3") _, out("ymm4") _, out("ymm5") _, out("ymm6") _, out("ymm7") _,
            out("ymm14") _, out("ymm15") _,
            options(nostack),
        ),
    }
}

/// The entries not marked with the stamp, in order, of `n` from `x`, to `y`. `n` is a multiple of 32.
///
/// # Safety
/// `x` and `m` have `n` entries, `y` has room for as many. (Eight are stored at a time, where at most those tried before are.)
#[inline]
#[target_feature(enable = "avx2,bmi1,bmi2,lzcnt,popcnt")]
unsafe fn pack(x: *const u32, y: *mut u32, m: *const u8, n: usize, stamp: u8) {
    macro_rules! eight {
        ($a:literal, $at:expr) => {
            concat!(
                "vpbroadcastd {t}, dword ptr [{live} + 4*", $a, "]\n",
                "vpsrlvd {t}, {t}, {by}\n",
                "vpermd {t}, {t}, ymmword ptr [{x} + ", $at, "]\n",
                "vmovdqu ymmword ptr [{y}], {t}\n",
                "add {y}, qword ptr [{bytes} + 8*", $a, "]\n",
            )
        };
    }
    macro_rules! thirty_two {
        ($m:literal, $at:literal) => {
            concat!(
                "vpcmpeqb {t}, {st}, ymmword ptr [{m} + ", $m, "]\n",
                "vpmovmskb eax, {t}\n",
                "movzx ecx, al\n",
                eight!("rcx", concat!($at, " + 0")),
                "movzx ecx, ah\n",
                "shr eax, 16\n",
                eight!("rcx", concat!($at, " + 32")),
                "movzx ecx, al\n",
                "movzx eax, ah\n",
                eight!("rcx", concat!($at, " + 64")),
                eight!("rax", concat!($at, " + 96")),
            )
        };
    }
    asm!(
        "sub {n}, 64",
        "jb 3f",
        ".p2align 5",
        "2:",
        thirty_two!("0", "0 - 128"),
        thirty_two!("32", "128 - 128"),
        "add {x}, 256",
        "add {m}, 64",
        "sub {n}, 64",
        "jae 2b",
        "3:",
        "test {n:l}, 32",
        "jz 4f",
        thirty_two!("0", "0 - 128"),
        "4:",
        t = out(ymm_reg) _, st = in(ymm_reg) _mm256_set1_epi8(stamp as i8), by = in(ymm_reg) _mm256_setr_epi32(0, 3, 6, 9, 12, 15, 18, 21),
        live = in(reg) TABLES.live.as_ptr(), bytes = in(reg) TABLES.bytes.as_ptr(),
        x = inout(reg) x.add(32) => _, y = inout(reg) y => _, m = inout(reg) m => _, n = inout(reg) n => _,
        out("rax") _, out("rcx") _, options(nostack),
    );
}

/// Whether no two of the bytes in use are the same: the shipped front's `seq_is_injective`, which its caller asks after it
pub fn injective(b: &Block) -> bool {
    let used = usize::from(b.eob).saturating_sub(1);
    let mut seen = [false; 256];
    used <= 256 && b.seq[..used].iter().all(|&a| !std::mem::replace(&mut seen[usize::from(a)], true))
}
