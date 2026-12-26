//! The records front by traced windows (`README.md` has the design, the prices and what lost).
//!
//! What it leaves is what the shipped `front_avx2_u8` leaves: a record `byte << 8 | rows` for each run in order, runs over
//! 127 rows in pieces, each byte's rows, and the block's length. `None` leaves the block to the shipped front, whose
//! verdict stands: every damaged block, and what this kernel has no arithmetic for.
use std::arch::asm;
use std::arch::x86_64::*;
use std::ptr::addr_of_mut;

/// Literals a window, windows a batch
const W: usize = 64;
const LANES: usize = 32;
const BATCH: usize = W * LANES;
/// Symbols the structure pass takes at a time
const CHUNK: usize = 2048;
/// Bytes that pass may read past a chunk
const OVER: usize = 96;
/// Bytes between the two copies of the list
const OTHER: usize = 2048;
/// Pairs of eights of rows in a window
const PAIRS: usize = 28;
const _: () = assert!(256 + W + 8 <= OTHER / 4);
/// What is stored and loaded aligned
const _: () = {
    use std::mem::offset_of;
    assert!(offset_of!(State, m) % 32 == 0 && offset_of!(State, ws) % 32 == 0 && offset_of!(State, q) % 32 == 0 && offset_of!(State, far) % 32 == 0);
    assert!(offset_of!(State, lit) % 32 == 0 && offset_of!(Batch, w) % 32 == 0 && offset_of!(Batch, t) % 32 == 0 && offset_of!(Batch, v) % 32 == 0);
    assert!(offset_of!(Batch, off) % 32 == 0 && offset_of!(Batch, code) % 32 == 0);
};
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
    /// each literal's place: a byte (one class), or 16 bits (two), then of every 32 in the order 0-7, 16-23, 8-15, 24-31
    code: [u16; BATCH],
    /// the runs over 127 rows: the literal, the rows
    long: [(u32, u32); BATCH + CHUNK + 1],
    longs: usize,
    n: usize,
}

#[repr(C, align(4096))]
struct State {
    /// the list, oldest first, an entry `rows so far << 8 | byte`; 64 new entries after it; two copies used by turns, `OTHER`
    /// bytes apart so that one bit of an address tells them
    x: [[u32; OTHER / 4]; 2],
    /// keeps the marks and the widths off the first copy's lines modulo 4 KiB, where a load may wait for a store that is not its own
    gap: [u8; 1280],
    /// the places read in this window hold its stamp
    m: [u8; 256 + W + 32],
    /// a window's widths `<< 8`, in the order of `SPREAD`, half after half
    ws: [u32; W],
    /// what the turn of a window keeps out of its registers
    turn: Turn,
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

/// Four times the alphabet's places; the entries that `pack` reads; where the next records go; the literal to stop at; the next run
/// over 127 rows that has no records yet; where the next batch's pairs of eights are
#[repr(C, align(64))]
struct Turn {
    la4: usize,
    read: usize,
    out: *mut u16,
    end: usize,
    long: *const (u32, u32),
    pairs: [[*mut u8; 2]; PAIRS],
}
// SAFETY: the pointers are written before they are read in every call of `front`, which has the `Front` for itself: between calls they are
// only bytes.
unsafe impl Send for Turn {}
unsafe impl Sync for Turn {}

pub struct Front {
    st: Box<State>,
    pub runs: Vec<u16>,
    pub counts: [u32; 256],
}

/// A `State` of zeros, made where it stands: it is too large for the stack
fn zeroed() -> Box<State> {
    use std::alloc::{alloc_zeroed, handle_alloc_error, Layout};
    let layout = Layout::new::<State>();
    // SAFETY: the layout has a size; the memory is new, of a `State`'s layout from the global allocator, and zeros are a `State`, every
    // field being an integer, a pointer or an array of them
    unsafe {
        let p = alloc_zeroed(layout).cast::<State>();
        if p.is_null() {
            handle_alloc_error(layout);
        }
        Box::from_raw(p)
    }
}

impl Default for Front {
    fn default() -> Self {
        Front { st: zeroed(), runs: Vec::new(), counts: [0; 256] }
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
        let st: *mut State = &mut *self.st;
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
        (*st).turn.la4 = 4 * la;
        (*st).turn.read = (la + W).next_multiple_of(32);
        let mut work = Work { st, la, turn: 0, stamp: 0, big: open as usize, max_len: b.max_len, top: _mm256_setzero_si256(), over: [0; 256] };

        // ---- the batches
        let mut src = Source { syms: b.syms, pos256: b.pos256, at: 0 };
        let mut cur = addr_of_mut!((*st).batch).cast::<Batch>();
        let mut next = cur.add(1);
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
            work.begin(cur, out);
            if (*next).n > 0 {
                // The next batch's trace: what lies inside the eights of rows here, and the 28 pairs of eights in the loops over the
                // first 28 windows of this batch, which is full since another follows
                part(11);
                rows_in::<TWO>(next);
                part(12);
                if cfg!(feature = "plain") {
                    // (the price without the weaving)
                    trace::<TWO, true>(next);
                    work.windows::<TWO, false>(cur, 0, BATCH);
                } else {
                    trace::<TWO, false>(next);
                    (*st).turn.pairs = pairs(next);
                    work.windows::<TWO, true>(cur, 0, PAIRS * W);
                    work.windows::<TWO, false>(cur, PAIRS * W, BATCH);
                }
                part(11);
                rows_out::<TWO>(next, la);
            } else {
                work.windows::<TWO, false>(cur, 0, n.next_multiple_of(W));
            }
            part(16);
            out = work.last(cur, n.next_multiple_of(W));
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
        let n = work.rows(sum0) as usize + work.over.iter().map(|&n| n as usize).sum::<usize>();
        if n > b.max_len {
            return None;
        }
        self.counts = work.over;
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
    /// each byte's rows over the 127 that the list has of a run
    over: [u32; 256],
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
                // (one that is no 255, or not after the one before it, the shipped front does not meet)
                if *s.add(p) != 255 || rest.first().is_some_and(|&q| q as usize <= src.at + p) {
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
        // (from the whole `State` and the whole batch: the assembly goes from `lit` to `far` and `places`, from `s` to `w`)
        let (q, lit) = (addr_of_mut!((*st).q).cast::<u8>(), addr_of_mut!((*st).lit).cast::<u32>());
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
        let start = addr_of_mut!((*b).s).cast::<u8>().add((*b).n);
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
        let far = addr_of_mut!((*st).far).cast::<u32>();
        let mut some = 0u64;
        for k in 0..CHUNK / 1024 {
            let f = |j: usize| {
                let at = 32 * k + 8 * j;
                let m = _mm256_and_si256(_mm256_load_si256(far.add(at).cast()), _mm256_load_si256(lit.add(at).cast()));
                _mm256_store_si256(far.add(at).cast(), m);
                _mm256_cmpeq_epi32(m, zero)
            };
            let none = _mm256_packs_epi16(_mm256_packs_epi32(f(0), f(1)), _mm256_packs_epi32(f(2), f(3)));
            let none = _mm256_permutevar8x32_epi32(none, _mm256_setr_epi32(0, 4, 1, 5, 2, 6, 3, 7));
            some |= u64::from(!_mm256_movemask_epi8(none) as u32) << (32 * k);
        }
        some &= u64::MAX >> (64 - turns);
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
    unsafe fn far(&mut self, b: *mut Batch, s: *const u8, mut some: u64) -> Option<()> {
        let st = self.st;
        let one = _mm256_set1_epi8(1);
        let mut longs = (*b).longs;
        let mut v = some.trailing_zeros() as usize;
        let mut far = (*st).far[v];
        // (one loop, not one in another: how many a 32 has is not foreseen)
        while some != 0 {
            let j = far.trailing_zeros();
            // (at most 31 + 1 + 32 bytes from the 32's first)
            let x = _mm256_loadu_si256(s.add(32 * v + j as usize + 1).cast());
            let k = (!_mm256_movemask_epi8(_mm256_cmpeq_epi8(_mm256_min_epu8(x, one), x)) as u32).trailing_zeros();
            if k > DIGITS {
                return None;
            }
            let ones = _mm256_movemask_epi8(_mm256_cmpeq_epi8(x, one)) as u32;
            let rows = (1 << k) + (ones & ((1 << k) - 1));
            let i = self.place(b, v) as u32 + ((*st).lit[v] & ((1 << j) - 1)).count_ones();
            // (written always, kept if it is one: which of the two is not foreseen)
            *(*b).long.as_mut_ptr().add(longs) = (i, rows);
            (*b).w[i as usize] = rows.min(CAP) as u8;
            longs += usize::from(k > 6);
            self.big += rows as usize;
            // the next in this 32, or the first of the next that has one
            let rest = far & (far - 1);
            some = if rest == 0 { some & (some - 1) } else { some };
            v = some.trailing_zeros() as usize % 64;
            let first = (*st).far[v];
            far = if rest == 0 { first } else { rest };
        }
        (*b).longs = longs;
        (self.big <= self.max_len).then_some(())
    }

    /// What the turns of a batch's windows want ready
    #[inline]
    unsafe fn begin(&mut self, b: *mut Batch, out: *mut u16) {
        let st = self.st;
        // no literal is this far
        (*b).long[(*b).longs] = (u32::MAX, 0);
        (*st).turn.long = (*b).long.as_ptr();
        (*st).turn.out = out;
        if self.stamp + LANES as u32 > 255 {
            (*st).m = [0; 256 + W + 32];
            self.stamp = 0;
        }
    }

    /// The windows that hold the batch's literals from `i` to `end`, their places known: records, and the list after them. `WOVEN`:
    /// and the next batch's trace, a pair of eights a window.
    #[inline]
    #[target_feature(enable = "avx2,bmi1,bmi2,lzcnt,popcnt")]
    unsafe fn windows<const TWO: bool, const WOVEN: bool>(&mut self, b: *mut Batch, mut i: usize, end: usize) {
        part(13);
        let turn = addr_of_mut!((*self.st).turn);
        (*turn).end = end;
        while i < end {
            let i0 = i;
            i = turns::<TWO, WOVEN>(self.st, b, self.turn, self.stamp + 1, i);
            let done = (i - i0) / W;
            self.stamp += done as u32;
            self.turn ^= done & 1;
            // (it stops for a window whose records it has made as if no run were over 127 rows)
            if i >= 2 * W && ((*(*turn).long).0 as usize) < i - W {
                (*turn).out = self.in_pieces((*turn).out.sub(W), i - 2 * W);
            }
        }
    }

    /// The last window's records
    #[inline]
    #[target_feature(enable = "avx2,bmi1,bmi2,lzcnt,popcnt")]
    unsafe fn last(&mut self, b: *mut Batch, end: usize) -> *mut u16 {
        let turn = addr_of_mut!((*self.st).turn);
        let e = (*self.st).x[1 - self.turn].as_ptr().add(self.la);
        records((*turn).out, e, (*b).w.as_ptr().add(end - W));
        if ((*(*turn).long).0 as usize) < end {
            return self.in_pieces((*turn).out, end - W);
        }
        (*turn).out.add(W)
    }

    /// The records of the window from literal `from`, at `out`, with runs over 127 rows: each is given its pieces, and the records after
    /// it move on. The rows over 127 go to the byte's count here: only their sum is wanted, so they need not go through the list.
    #[inline(never)]
    #[target_feature(enable = "avx2,bmi1,bmi2,lzcnt,popcnt")]
    unsafe fn in_pieces(&mut self, mut out: *mut u16, from: usize) -> *mut u16 {
        let mut r = [0u16; 2 * W];
        std::ptr::copy_nonoverlapping(out, r.as_mut_ptr(), W);
        let mut long = (*self.st).turn.long;
        while ((*long).0 as usize) < from + W {
            let (i, rows) = *long;
            let i = i as usize - from;
            self.over[usize::from(r[i] >> 8)] += rows - CAP;
            // (`out` stands where the window's first record would, had it no long run before this one)
            let next = pieces(out.add(i), r[i] & 0xFF00, rows);
            for h in 0..4 {
                _mm256_storeu_si256(next.add(16 * h).cast(), _mm256_loadu_si256(r.as_ptr().add(i + 1 + 16 * h).cast()));
            }
            out = next.sub(i + 1);
            long = long.add(1);
        }
        (*self.st).turn.long = long;
        out.add(W)
    }
}

/// The rows of the trace by eights, each after the moves of every eight before it, the nearest first: where they begin
fn pairs(b: *mut Batch) -> [[*mut u8; 2]; PAIRS] {
    let mut p = [[std::ptr::null_mut(); 2]; PAIRS];
    let mut n = 0;
    for i in 1..W / 8 {
        for u in (0..i).rev() {
            // SAFETY: both are inside the batch's arrays
            p[n] = unsafe { [addr_of_mut!((*b).v).cast::<u8>().add(8 * LANES * i), addr_of_mut!((*b).t).cast::<u8>().add(8 * LANES * u)] };
            n += 1;
        }
    }
    p
}

#[repr(C, align(32))]
struct Lanes([u32; 8]);
static BYTE: Lanes = Lanes([255; 8]);
/// after the packs, 32-bit pieces: literals 0-3 8-11 16-19 24-27, then 4-7 12-15 20-23 28-31; wanted 0-7 16-23, 8-15 24-31
static ORDER: Lanes = Lanes([0, 4, 2, 6, 1, 5, 3, 7]);
/// where a place's three bits begin
static BITS: Lanes = Lanes([0, 3, 6, 9, 12, 15, 18, 21]);

/// A window's records from its entries and widths, as if no run were over 127 rows
#[inline]
#[target_feature(enable = "avx2,bmi1,bmi2,lzcnt,popcnt")]
unsafe fn records(out: *mut u16, e: *const u32, w: *const u8) {
    let ff = _mm256_load_si256(BYTE.0.as_ptr().cast());
    let order = _mm256_load_si256(ORDER.0.as_ptr().cast());
    for h in 0..2 {
        let g = |k: usize| _mm256_and_si256(ff, _mm256_load_si256(e.add(32 * h + 8 * k).cast()));
        let a = _mm256_packus_epi16(_mm256_packus_epi32(g(0), g(1)), _mm256_packus_epi32(g(2), g(3)));
        let a = _mm256_permutevar8x32_epi32(a, order);
        let w = _mm256_permute4x64_epi64::<0b11_01_10_00>(_mm256_load_si256(w.add(32 * h).cast()));
        _mm256_storeu_si256(out.add(32 * h).cast(), _mm256_unpacklo_epi8(w, a));
        _mm256_storeu_si256(out.add(32 * h + 16).cast(), _mm256_unpackhi_epi8(w, a));
    }
}

/// By shuffles in lanes from 32 widths, `<< 8`: literals 0-3 and 16-19, then 4-7 and 20-23, 8-11 and 24-27, 12-15 and 28-31
#[repr(C, align(32))]
struct Spread([[u8; 32]; 4]);
static SPREAD: Spread = Spread(spread());
const fn spread() -> [[u8; 32]; 4] {
    let mut s = [[0x80; 32]; 4];
    let mut k = 0;
    while k < 32 {
        s[k % 16 / 4][k / 16 * 16 + 4 * (k % 4) + 1] = k as u8 % 16;
        k += 1;
    }
    s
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
            "mov byte ptr [{m} + {a}], {stamp:l}\n",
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

/// What `eight!` weaves in when there is nothing
macro_rules! plain {
    ($n:tt, $c:literal, $w0:literal, $w1:literal, $i:literal) => { eight!($n, $c, $w0, $w1, $i, "", "", "", "", "", "", "", "") };
}
/// A window's widths, four from each lane of each half
macro_rules! spread {
    ($g:literal) => {
        concat!(
            "vmovdqa ymm2, ymmword ptr [rip + {spread} + 32*", $g, "]\n",
            "vpshufb ymm3, ymm0, ymm2\n",
            "vmovdqa ymmword ptr [{ws} + 32*", $g, " - 128], ymm3\n",
            "vpshufb ymm3, ymm1, ymm2\n",
            "vmovdqa ymmword ptr [{ws} + 32*", $g, "], ymm3\n",
        )
    };
}
/// Half a window's records
macro_rules! half {
    ($e:literal, $w:literal, $out:literal) => {
        concat!(
            "vpand ymm0, ymm3, ymmword ptr [{code} + ", $e, "]\n",
            "vpand ymm1, ymm3, ymmword ptr [{code} + ", $e, " + 32]\n",
            "vpackusdw ymm0, ymm0, ymm1\n",
            "vpand ymm1, ymm3, ymmword ptr [{code} + ", $e, " + 64]\n",
            "vpand ymm2, ymm3, ymmword ptr [{code} + ", $e, " + 96]\n",
            "vpackusdw ymm1, ymm1, ymm2\n",
            "vpermq ymm2, ymmword ptr [{b} + {i} + {w} - 64 + ", $w, "], 0xD8\n",
            "vpackuswb ymm0, ymm0, ymm1\n",
            "vpermd ymm0, ymm4, ymm0\n",
            "vpunpcklbw ymm1, ymm2, ymm0\n",
            "vmovdqu ymmword ptr [{ws} + ", $out, "], ymm1\n",
            "vpunpckhbw ymm0, ymm2, ymm0\n",
            "vmovdqu ymmword ptr [{ws} + ", $out, " + 32], ymm0\n",
        )
    };
}
/// Eight entries at `$at`, `$a` the dead ones among them: the others go to the end of the list, and as many as they are count
macro_rules! close_up_eight {
    ($a:literal, $at:expr) => {
        concat!(
            "vpbroadcastd ymm1, dword ptr [{moves} + 4*", $a, " + {live}]\n",
            "vpsrlvd ymm1, ymm1, ymm2\n",
            "vpermd ymm1, ymm1, ymmword ptr [{code} + ", $at, "]\n",
            "vmovdqu ymmword ptr [{ws}], ymm1\n",
            "add {ws}, qword ptr [{moves} + 8*", $a, " + {bytes}]\n",
        )
    };
}
macro_rules! close_up_32 {
    ($m:literal, $at:literal) => {
        concat!(
            "vpcmpeqb ymm1, ymm0, ymmword ptr [{new} + ", $m, "]\n",
            "vpmovmskb {a:e}, ymm1\n",
            "movzx {e:e}, {a:l}\n",
            close_up_eight!("{e}", concat!($at, " + 0")),
            "movzx {e:e}, {a:h}\n",
            "shr {a:e}, 16\n",
            close_up_eight!("{e}", concat!($at, " + 32")),
            "movzx {e:e}, {a:l}\n",
            "movzx {a:e}, {a:h}\n",
            close_up_eight!("{e}", concat!($at, " + 64")),
            close_up_eight!("{a}", concat!($at, " + 96")),
        )
    };
}
/// The windows' turns, `$body` the loop over a window's literals
macro_rules! turns {
    ($st:ident, $b:ident, $turn:ident, $stamp:ident, $i:ident, $by:literal, [$($body:expr),*]) => {
        asm!(
            "/* {pairs} and {off} are for the woven ones */",
            ".p2align 5",
            "2:",
            // -- the window's literals. (The displacements are from the middle, so that each is a byte.)
            concat!("lea {code}, [{b} + ", $by, "*{i} + {codes} + 64]"),
            "lea {ws}, [{m} + {widths} + 128]",
            "vmovdqa ymm0, ymmword ptr [{b} + {i} + {w}]",
            "vmovdqa ymm1, ymmword ptr [{b} + {i} + {w} + 32]",
            spread!("0"),
            spread!("1"),
            spread!("2"),
            spread!("3"),
            "mov {new}, qword ptr [{m} + {la4}]",
            "lea {new}, [{x} + {new} + 128]",
            $($body,)*
            // -- the window before's records, whose entries are out of the store queue
            "test {i}, {i}",
            "jz 3f",
            "mov {code}, {x}",
            "xor {code}, {other}",
            "add {code}, qword ptr [{m} + {la4}]",
            "mov {ws}, qword ptr [{m} + {out}]",
            "vmovdqa ymm3, ymmword ptr [rip + {byte}]",
            "vmovdqa ymm4, ymmword ptr [rip + {order}]",
            half!("0", "0", "0"),
            half!("128", "32", "64"),
            "sub {ws}, -128",
            "mov qword ptr [{m} + {out}], {ws}",
            "3:",
            // -- the entries whose places do not hold the stamp, in order, to the other copy
            "vmovd xmm0, {stamp:e}",
            "vpbroadcastb ymm0, xmm0",
            "vmovdqa ymm2, ymmword ptr [rip + {bits}]",
            "lea {moves}, [rip + {tables}]",
            "lea {code}, [{x} + 128]",
            "xor {x}, {other}",
            "mov {ws}, {x}",
            "mov {new}, {m}",
            "mov {rows}, qword ptr [{m} + {read}]",
            "sub {rows}, 64",
            "jb 5f",
            "4:",
            close_up_32!("0", "0 - 128"),
            close_up_32!("32", "128 - 128"),
            "add {code}, 256",
            "add {new}, 64",
            "sub {rows}, 64",
            "jae 4b",
            "5:",
            "test {rows:l}, 32",
            "jz 6f",
            close_up_32!("0", "0 - 128"),
            "6:",
            // -- a run over 127 rows among those records: out
            "inc {stamp:e}",
            "mov {a}, qword ptr [{m} + {long}]",
            "mov {e}, {i}",
            "add {i}, 64",
            "cmp dword ptr [{a}], {e:e}",
            "jb 7f",
            "cmp {i}, qword ptr [{m} + {end}]",
            "jb 2b",
            "7:",
            b = in(reg) $b, m = in(reg) addr_of_mut!((*$st).m), x = inout(reg) addr_of_mut!((*$st).x).cast::<u8>().add(OTHER * $turn) => _,
            stamp = inout(reg) $stamp => _, i = inout(reg) $i, code = out(reg) _, ws = out(reg) _, new = out(reg) _,
            rows = out(reg) _, moves = out(reg) _, a = out(reg_abcd) _, e = out(reg_abcd) _,
            other = const OTHER,
            codes = const std::mem::offset_of!(Batch, code),
            w = const std::mem::offset_of!(Batch, w),
            widths = const std::mem::offset_of!(State, ws) - std::mem::offset_of!(State, m),
            la4 = const at_turn(std::mem::offset_of!(Turn, la4)),
            read = const at_turn(std::mem::offset_of!(Turn, read)),
            out = const at_turn(std::mem::offset_of!(Turn, out)),
            end = const at_turn(std::mem::offset_of!(Turn, end)),
            long = const at_turn(std::mem::offset_of!(Turn, long)),
            pairs = const at_turn(std::mem::offset_of!(Turn, pairs)),
            off = const std::mem::offset_of!(Batch, off) - std::mem::offset_of!(Batch, v),
            live = const std::mem::offset_of!(Tables, live),
            bytes = const std::mem::offset_of!(Tables, bytes),
            spread = sym SPREAD, byte = sym BYTE, order = sym ORDER, bits = sym BITS, tables = sym TABLES,
            out("ymm0") _, out("ymm1") _, out("ymm2") _, out("ymm3") _, out("ymm4") _, out("ymm5") _, out("ymm6") _, out("ymm7") _,
            out("ymm8") _, out("ymm9") _, out("ymm10") _, out("ymm11") _, out("ymm12") _, out("ymm13") _, out("ymm14") _, out("ymm15") _,
            options(nostack),
        )
    };
}
const fn at_turn(field: usize) -> usize {
    std::mem::offset_of!(State, turn) - std::mem::offset_of!(State, m) + field
}
/// The pair of eights that a window has: its 16th of `i`
macro_rules! pair {
    () => {
        concat!(
            "mov {moves}, {i}\n",
            "shr {moves}, 2\n",
            "mov {rows}, qword ptr [{m} + {moves} + {pairs}]\n",
            "mov {moves}, qword ptr [{m} + {moves} + {pairs} + 8]\n",
        )
    };
}

/// Windows from literal `i` on, to the batch's `end` or to one after a window with a run over 127 rows; the next literal is returned.
/// A window's literals: each one's entry read at its place, its rows added, the place marked dead, the entry written anew after
/// the list. Then the window before's records, and the list packed into its other copy. `WOVEN`: and between the literals the moves
/// of eight of the next batch's, undone for eight of its rows.
///
/// # Safety
/// `i` and `turn.end` are multiples of 64, `i` under `end`, `end` at most `BATCH`; with `WOVEN` at most `64 * PAIRS`, and the pairs
/// point to 256 bytes each. `la` is at most 256, and 192 without `TWO`. Every place at `code` is under 256 + `W`: then what is read
/// and written at places is inside a copy of the list and the marks. The pack writes eight entries where at most those read before
/// it have gone, so none past `la + W` rounded up to 32. `turn.out` has room for 64 records a window, `turn.long` points to a list that
/// ends with a literal past all. `stamp` is under 256 for every window, and no mark holds one of theirs.
#[inline]
#[target_feature(enable = "avx2,bmi1,bmi2,lzcnt,popcnt")]
unsafe fn turns<const TWO: bool, const WOVEN: bool>(st: *mut State, b: *mut Batch, turn: usize, stamp: u32, mut i: usize) -> usize {
    match (TWO, WOVEN) {
        (false, false) => turns!(st, b, turn, stamp, i, "1", [
            plain!(1, "0", "0", "2", "0"), plain!(1, "1", "4", "6", "1"), plain!(1, "2", "1", "3", "2"), plain!(1, "3", "5", "7", "3"),
            plain!(1, "4", "8", "10", "4"), plain!(1, "5", "12", "14", "5"), plain!(1, "6", "9", "11", "6"), plain!(1, "7", "13", "15", "7")
        ]),
        (true, false) => turns!(st, b, turn, stamp, i, "2", [
            plain!(2, "0", "0", "2", "0"), plain!(2, "2", "4", "6", "1"), plain!(2, "1", "1", "3", "2"), plain!(2, "3", "5", "7", "3"),
            plain!(2, "4", "8", "10", "4"), plain!(2, "6", "12", "14", "5"), plain!(2, "5", "9", "11", "6"), plain!(2, "7", "13", "15", "7")
        ]),
        (false, true) => turns!(st, b, turn, stamp, i, "1", [
            pair!(),
            rows_load!("0", "1", "2", "3", "4", "5", "6", "7"),
            woven!(1, "0", "0", "2", "0", "7"), woven!(1, "1", "4", "6", "1", "6"), woven!(1, "2", "1", "3", "2", "5"), woven!(1, "3", "5", "7", "3", "4"),
            woven!(1, "4", "8", "10", "4", "3"), woven!(1, "5", "12", "14", "5", "2"), woven!(1, "6", "9", "11", "6", "1"), woven!(1, "7", "13", "15", "7", "0"),
            rows_store!("0", "1", "2", "3", "4", "5", "6", "7")
        ]),
        (true, true) => turns!(st, b, turn, stamp, i, "2", [
            pair!(),
            rows_load!("0", "1", "2", "3", "4", "5", "6", "7"),
            "vmovdqa ymm8, ymmword ptr [{rows} + 32*0 + {off}]",
            "vmovdqa ymm9, ymmword ptr [{rows} + 32*1 + {off}]",
            "vmovdqa ymm10, ymmword ptr [{rows} + 32*2 + {off}]",
            "vmovdqa ymm11, ymmword ptr [{rows} + 32*3 + {off}]",
            "vmovdqa ymm12, ymmword ptr [{rows} + 32*4 + {off}]",
            "vmovdqa ymm13, ymmword ptr [{rows} + 32*5 + {off}]",
            woven!(2, "0", "0", "2", "0", "7"), woven!(2, "2", "4", "6", "1", "6"), woven!(2, "1", "1", "3", "2", "5"), woven!(2, "3", "5", "7", "3", "4"),
            woven!(2, "4", "8", "10", "4", "3"), woven!(2, "6", "12", "14", "5", "2"), woven!(2, "5", "9", "11", "6", "1"), woven!(2, "7", "13", "15", "7", "0"),
            rows_store!("0", "1", "2", "3", "4", "5", "6", "7")
        ]),
    }
    i
}

/// Whether no two of the bytes in use are the same: the shipped front's `seq_is_injective`, which its caller asks after it
pub fn injective(b: &Block) -> bool {
    let used = usize::from(b.eob).saturating_sub(1);
    let mut seen = [false; 256];
    used <= 256 && b.seq[..used].iter().all(|&a| !std::mem::replace(&mut seen[usize::from(a)], true))
}
