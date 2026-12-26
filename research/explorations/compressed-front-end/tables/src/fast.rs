//! The builder: the root from a table of suffixes, that table's narrow levels from its widest (`README.md` has the idea;
//! the invariants of the unsafe code are beside it).
use crate::{Layout, Lens, Tab, BLOCK, FILL, GUARD, LONGEST, ROOT, SPARE};
use std::arch::x86_64::*;

/// Scratch for one table at a time, and the proof that the processor has AVX2, BMI1, BMI2 and LZCNT
pub struct Maker(Box<Scratch>);

/// The three suffix tables hold all their levels, that of `j` bits from entry `2^j` on. `third[2^j + u]`: the symbol that
/// the pattern `u` of `j` bits begins with, as an entry's third; 0 if none fits. `alone`: the same, as an entry's
/// second. `two`: the one or two symbols, as an entry's second and third.
#[repr(C, align(64))]
struct Scratch {
    /// each symbol's code length, 0 past the alphabet
    lens: [u8; 288],
    guard5: [u32; GUARD],
    /// the cells of the symbols in canonical order, then 16 of length 31
    keys: [u16; 336],
    guard6: [u32; GUARD],
    /// each short code as the first, second or third of an entry, in canonical order
    own: [[u32; 304 + GUARD]; 3],
    guard0: [u32; GUARD],
    third: [u32; 512 + BLOCK],
    guard1: [u32; GUARD],
    alone: [u32; 1024 + BLOCK],
    guard2: [u32; GUARD],
    two: [u32; 1024 + BLOCK],
    guard3: [u32; GUARD],
    /// an over-subscribed set as it was (`cut`)
    was: Canon,
    guard4: [u32; GUARD],
}

/// A set in canonical order. `at[l]`: the codes shorter than `l`; `past[l + 1]`: the pattern of `l` bits past the codes of `l` bits
#[derive(Clone, Copy)]
struct Canon {
    at: [u32; 32],
    past: [u32; 33],
    keys: [u16; 288],
}

/// Where a table goes. Whatever is written past an end is written before what may stand there: first `root`, then `sub`,
/// then the rest.
///
/// For [`Maker::parts`]: `root` has room for `ROOT + BLOCK` entries and `sub` for `FIRST_CELL + CELLS + SPARE` cells;
/// `lens` for 256 bytes; if `Layout::ARRAYS` asks for them, `limit` and `base` for 24 entries and `perm` for the alphabet
/// rounded up to 16. `lens`, but nothing else, may lie behind the root's end.
#[derive(Clone, Copy)]
pub struct Parts {
    pub root: *mut u32,
    pub sub: *mut u16,
    pub lens: *mut u8,
    pub limit: *mut i32,
    pub base: *mut i32,
    pub perm: *mut u16,
}

/// What the builder says of a table
#[derive(Clone, Copy)]
pub struct Made {
    /// the shortest code
    pub min: u32,
    /// cells of long codes
    pub cells: u32,
}

/// Byte 31 is 1: read from byte `l` on, byte `31 - l` is
#[repr(C, align(64))]
struct Hot([u8; 64]);
static HOT: Hot = Hot({
    let mut a = [0; 64];
    a[31] = 1;
    a
});

/// Read from byte `32 - n` on, the first `n` bytes are ones
#[repr(C, align(64))]
struct Mask([u8; 64]);
static MASK: Mask = Mask({
    let mut a = [0; 64];
    let mut i = 0;
    while i < 32 {
        a[i] = 0xff;
        i += 1;
    }
    a
});

/// The level that entry `8 i` of a suffix table belongs to
#[repr(C, align(64))]
struct Bits([u32; 64]);
static BITS: Bits = Bits({
    let mut a = [0; 64];
    let mut i = 1usize;
    while i < 64 {
        a[i] = 3 + i.ilog2();
        i += 1;
    }
    a
});

impl Maker {
    pub fn new() -> Option<Maker> {
        let ok = is_x86_feature_detected!("avx2") && is_x86_feature_detected!("bmi1") && is_x86_feature_detected!("bmi2") && is_x86_feature_detected!("lzcnt");
        ok.then(|| {
            Maker(Box::new(Scratch {
                lens: [0; 288],
                guard5: [FILL; GUARD],
                keys: [0; 336],
                guard6: [FILL; GUARD],
                own: [std::array::from_fn(|i| if i < 304 { 0 } else { FILL }); 3],
                guard0: [FILL; GUARD],
                third: [0; 512 + BLOCK],
                guard1: [FILL; GUARD],
                alone: [0; 1024 + BLOCK],
                guard2: [FILL; GUARD],
                two: [0; 1024 + BLOCK],
                guard3: [FILL; GUARD],
                was: Canon { at: [0; 32], past: [0; 33], keys: [0; 288] },
                guard4: [FILL; GUARD],
            }))
        })
    }

    /// The table of `alpha` symbols (3 to 258, the last the end symbol) with code lengths `lens`, with entries of up to two
    /// symbols if `pairs` and up to three if `triples` too. Every set of lengths of 1 to 20 is taken, complete or not; another length
    /// panics.
    pub fn build<L: Layout>(&mut self, t: &mut Tab<L>, lens: &Lens, alpha: usize, pairs: bool, triples: bool) {
        self.build_by::<L, false>(t, lens, alpha, pairs, triples);
    }

    #[inline(always)]
    pub(crate) fn build_by<L: Layout, const LEVELS: bool>(&mut self, t: &mut Tab<L>, lens: &Lens, alpha: usize, pairs: bool, triples: bool) {
        // SAFETY: a `Tab` has the room that `Parts` asks for (`Tab::parts`)
        let m = unsafe { self.parts_by::<L, LEVELS>(t.parts(), lens, alpha, pairs, triples) }.expect("lengths of 1 to 20");
        (t.cells, t.min, t.alpha) = (m.cells, m.min, alpha as u32);
    }

    /// The same to any place. `None`, and nothing written, if a length is outside 1 to 20.
    ///
    /// # Safety
    /// `Parts` says what must be writable.
    pub unsafe fn parts<L: Layout>(&mut self, p: Parts, lens: &Lens, alpha: usize, pairs: bool, triples: bool) -> Option<Made> {
        self.parts_by::<L, false>(p, lens, alpha, pairs, triples)
    }

    #[inline(always)]
    unsafe fn parts_by<L: Layout, const LEVELS: bool>(&mut self, p: Parts, lens: &Lens, alpha: usize, pairs: bool, triples: bool) -> Option<Made> {
        assert!((3..=258).contains(&alpha));
        // the features were found when `self` was made
        build::<L, LEVELS>(p, &mut self.0, lens, alpha, pairs, triples)
    }

    /// Whether nothing was written between the tables
    pub fn sound(&self) -> bool {
        let z = &self.0;
        let own = z.own.iter().all(|o| o[304..].iter().all(|&x| x == FILL));
        own && [&z.guard0, &z.guard1, &z.guard2, &z.guard3, &z.guard4, &z.guard5, &z.guard6].iter().all(|g| g.iter().all(|&x| x == FILL))
    }

    /// For a run under memcheck: all scratch undefined, and what lies between its fields out of bounds
    #[cfg(feature = "guard")]
    pub fn forget(&mut self) {
        let z = &mut *self.0;
        let all: *const Scratch = z;
        crate::memcheck::noaccess(all.cast(), std::mem::size_of::<Scratch>());
        let undefined = |p: *const u32, n: usize| crate::memcheck::undefined(p.cast(), 4 * n);
        undefined((&raw const z.lens).cast(), 288 / 4);
        undefined((&raw const z.keys).cast(), 336 / 2);
        for k in 0..3 {
            undefined((&raw const z.own[k]).cast(), 304);
        }
        undefined((&raw const z.third).cast(), 512 + BLOCK);
        undefined((&raw const z.alone).cast(), 1024 + BLOCK);
        undefined((&raw const z.two).cast(), 1024 + BLOCK);
        undefined((&raw const z.was).cast(), std::mem::size_of::<Canon>() / 4);
    }
}

/// Cuts an over-subscribed set to the codes that a decoder reaches. At the length that has more codes than patterns are left, the
/// first ones take these and the rest are never read, nor is any longer code. So what is left is a complete set, and `c` becomes that:
/// the lost codes stand past its end with a length that no level reaches. The lengths, limits and order that are
/// written out are those of the whole set, which is returned.
///
/// SAFETY: `keys` holds `alpha` cells, at most 258; `c.at[21]` is `alpha`
#[cold]
#[inline(never)]
unsafe fn cut<'a>(was: &'a mut Canon, at: &mut [u32; 32], past: &mut [u32; 33], keys: *mut u16, odd: &mut [Odd; 2], max: &mut u32) -> &'a Canon {
    (was.at, was.past) = (*at, *past);
    std::ptr::copy_nonoverlapping(keys, was.keys.as_mut_ptr(), 288);
    let (mut places, mut code) = (0, 0);
    for l in 1..=LONGEST {
        let n = (was.at[l + 1] - was.at[l]).min((1 << l) - 2 * code);
        at[l] = places;
        places += n;
        code = 2 * code + n;
        past[l + 1] = code;
        if n > 0 {
            *max = l as u32;
        }
    }
    let alpha = std::mem::replace(&mut at[LONGEST + 1], places);
    std::slice::from_raw_parts_mut(keys, alpha as usize)[places as usize..].fill(31);
    odd.iter_mut().filter(|o| o.place >= places as usize).for_each(|o| o.len = 32);
    was
}

/// One level: the patterns of `bits` bits, each code in canonical order given its span of `2^(bits - length)` entries.
/// An entry is the code's own part, `own[i]`, plus the entry of the bits left over from `rest`'s level for that many;
/// `alone`, if `BOTH`, gets the own part only. Returns where the codes of at most `bits` bits end.
///
/// Trip counts that change from code to code are what costs here, so a span of 16 to `N` entries is written as `N` and
/// one of up to 8 as 8: the next code covers the overshoot.
///
/// SAFETY: `to` (and `alone`) has room for `2^bits` entries and `N` more; `rest[2^j..2^(j+1)]` holds level `j` for every
/// `j <= bits - min` and `rest` is readable for `2^(bits - min + 1) + N` entries; `at[l]` is the number of codes shorter
/// than `l`; `own` holds 4 entries past the codes of at most `bits` bits, and every entry's low five bits are its
/// code's length, or more than `bits` past those codes. The codes' spans ascend and tile, the set not being
/// over-subscribed, so no span ends past `2^bits`.
#[inline(always)]
unsafe fn level<const N: usize, const BOTH: bool>(to: *mut u32, alone: *mut u32, bits: u32, own: *const u32, at: *const u32, rest: *const u32) -> usize {
    let put = |p: usize, from: usize, k: __m256i, n: usize| {
        let mut u = 0;
        while u < n {
            let x = _mm256_add_epi32(k, _mm256_loadu_si256(rest.add(from + u).cast()));
            _mm256_storeu_si256(to.add(p + u).cast(), x);
            if BOTH {
                _mm256_storeu_si256(alone.add(p + u).cast(), k);
            }
            u += 8;
        }
    };
    let code = |i: usize| (_mm256_set1_epi32(*own.add(i).cast()), ((1u32 << bits) >> (*own.add(i) & 31)) as usize);
    let (mut p, mut i) = (0usize, 0usize);
    // spans of more than `N`
    let most = N.trailing_zeros();
    let end = if bits > most { *at.add((bits - most) as usize) as usize } else { 0 };
    while i < end {
        let (k, span) = code(i);
        let mut u = 0;
        while u < span {
            put(p + u, span + u, k, N);
            u += N;
        }
        (p, i) = (p + span, i + 1);
    }
    // of 16 to `N`
    let end = if bits > 3 { *at.add(bits as usize - 3) as usize } else { 0 };
    while i < end {
        let (k, span) = code(i);
        put(p, span, k, N);
        (p, i) = (p + span, i + 1);
    }
    // of up to 8. A code longer than `bits` moves nothing, so four at a time
    let end = *at.add(bits as usize + 1) as usize;
    while i < end {
        for q in i..i + 4 {
            let (k, span) = code(q);
            put(p, span, k, 8);
            p += span;
        }
        i += 4;
    }
    p
}

/// The levels under `bits`: a pattern of `j` bits is every other one of `j + 1`. In `one`, of one symbol an entry, a
/// symbol whose code is longer than `j` goes. In `two` (if `BOTH`) an entry longer than `j` becomes `one`'s.
///
/// SAFETY: entries `2^bits..2^(bits+1)` of `one` (and `two`) are filled; `bits` is 4 to 9
#[inline(always)]
unsafe fn halve<const BOTH: bool>(one: *mut u32, two: *mut u32, bits: u32) {
    let low = _mm256_set1_epi32(31);
    // the even entries of 16
    let even = |from: *const u32| {
        let x = _mm256_shuffle_ps(_mm256_loadu_ps(from.cast()), _mm256_loadu_ps(from.add(8).cast()), 0x88);
        _mm256_permute4x64_epi64(_mm256_castps_si256(x), 0b1101_1000)
    };
    // one loop over all levels of 8 entries and more, from the top down: entries 2u.. are done before u..
    let mut u = (1usize << bits) - 8;
    loop {
        let most = _mm256_set1_epi32(*BITS.0.as_ptr().add(u / 8).cast());
        let x = even(one.add(2 * u));
        let x = _mm256_andnot_si256(_mm256_cmpgt_epi32(_mm256_and_si256(x, low), most), x);
        _mm256_storeu_si256(one.add(u).cast(), x);
        if BOTH {
            let y = even(two.add(2 * u));
            let over = _mm256_cmpgt_epi32(_mm256_and_si256(y, low), most);
            _mm256_storeu_si256(two.add(u).cast(), _mm256_blendv_epi8(y, x, over));
        }
        u -= 8;
        if u == 0 {
            break;
        }
    }
    // the levels of four, two and one entries
    let low = _mm256_castsi256_si128(low);
    for (n, most) in [(4usize, 2), (2, 1), (1, 0)] {
        let most = _mm_set1_epi32(most);
        let even = |from: *const u32| _mm_castps_si128(_mm_shuffle_ps(_mm_loadu_ps(from.cast()), _mm_loadu_ps(from.add(4).cast()), 0x88));
        let keep = |to: *mut u32, x: __m128i| match n {
            4 => _mm_storeu_si128(to.cast(), x),
            2 => _mm_storel_epi64(to.cast(), x),
            _ => *to = _mm_cvtsi128_si32(x) as u32,
        };
        let x = even(one.add(2 * n));
        let x = _mm_andnot_si128(_mm_cmpgt_epi32(_mm_and_si128(x, low), most), x);
        keep(one.add(n), x);
        if BOTH {
            let y = even(two.add(2 * n));
            let over = _mm_cmpgt_epi32(_mm_and_si128(y, low), most);
            keep(two.add(n), _mm_blendv_epi8(y, x, over));
        }
    }
}

/// Zeros from `p` to `end`, at least 16 of them
///
/// SAFETY: room for 16 entries from `p` and for 7 past `end`
#[inline(always)]
unsafe fn zeros(mut p: *mut u32, end: *mut u32) {
    let z = _mm256_setzero_si256();
    _mm256_storeu_si256(p.cast(), z);
    _mm256_storeu_si256(p.add(8).cast(), z);
    p = p.add(16);
    while p < end {
        _mm256_storeu_si256(p.cast(), z);
        p = p.add(8);
    }
}

/// `n` cells of `k`
///
/// SAFETY: room for `n` rounded up to 16, and for 16
#[inline(always)]
unsafe fn fill(to: *mut u16, k: u16, n: usize) {
    let v = _mm256_set1_epi16(k as i16);
    let mut q = 0;
    loop {
        _mm256_storeu_si256(to.add(q).cast(), v);
        q += 16;
        if q >= n {
            break;
        }
    }
}

/// The end symbol or 256: its code, the code's length (32: there is no such symbol), its place in canonical order
#[derive(Clone, Copy)]
struct Odd {
    code: u32,
    len: u32,
    place: usize,
    end: bool,
}

/// Zeros over their spans in the level of `bits` bits at `table`
///
/// SAFETY: the level is there; the codes are in range for their lengths
#[cold]
#[inline(never)]
unsafe fn strike(table: *mut u32, bits: u32, odd: &[Odd; 2]) {
    for o in odd.iter().filter(|o| o.len <= bits) {
        let span = 1usize << (bits - o.len);
        std::slice::from_raw_parts_mut(table.add(o.code as usize * span), span).fill(0);
    }
}

/// SAFETY: as for [`Maker::parts`]; `alpha` is 3 to 258 and the processor has the features
#[inline]
#[target_feature(enable = "avx2,bmi1,bmi2,lzcnt")]
unsafe fn build<L: Layout, const LEVELS: bool>(t: Parts, z: &mut Scratch, lens: &Lens, alpha: usize, pairs: bool, triples: bool) -> Option<Made> {
    const {
        assert!(L::SYMBOL & 31 == 0 && L::HIGH & 31 == 0 && L::STEP % 32 == 0);
        assert!(L::PLACE[0] >= 0 && L::PLACE[1] >= 0 && L::PLACE[2] >= 0);
        assert!(match L::PAIRS {
            Some((a, b)) => a <= L::FIRST_CELL && b <= L::FIRST_CELL && a + 2 <= L::FIRST_CELL && b + 2 <= L::FIRST_CELL,
            None => true,
        });
    }
    let zero = _mm256_setzero_si256();
    // ---- the lengths, those past the alphabet as 0
    let v = alpha.div_ceil(32);
    let len = z.lens.as_mut_ptr();
    let mut any = zero;
    for i in 0..v {
        let mut x = _mm256_load_si256(lens.0.as_ptr().add(32 * i).cast());
        if i + 1 == v {
            x = _mm256_and_si256(x, _mm256_loadu_si256(MASK.0.as_ptr().add(32 * v - alpha).cast()));
        }
        any = _mm256_or_si256(any, x);
        _mm256_storeu_si256(len.add(32 * i).cast(), x);
    }
    for i in v..9 {
        _mm256_storeu_si256(len.add(32 * i).cast(), zero);
    }
    if _mm256_testz_si256(any, _mm256_set1_epi8(!31)) == 0 {
        return None;
    }

    // ---- codes of each length: byte 31 - l counts those of l bits, at most 129 in each of two vectors
    let (mut a, mut b) = (zero, zero);
    let mut i = 0;
    while i < alpha {
        // (in an odd alphabet the last read is a 0 past it)
        a = _mm256_add_epi8(a, _mm256_loadu_si256(HOT.0.as_ptr().add(*len.add(i) as usize).cast()));
        b = _mm256_add_epi8(b, _mm256_loadu_si256(HOT.0.as_ptr().add(*len.add(i + 1) as usize).cast()));
        i += 2;
    }
    let mut counts = [zero; 2];
    _mm256_store_si256(&mut counts[0], a);
    _mm256_store_si256(&mut counts[1], b);
    let counts: *const u8 = counts.as_ptr().cast();
    let some = !(_mm256_movemask_epi8(_mm256_cmpeq_epi8(_mm256_or_si256(a, b), zero)) as u32) & 0x7fff_ffff;
    // (if `some` is 0 every length is 0, which the number of places tells below)
    let (min, longest) = (some.leading_zeros(), 31u32.wrapping_sub(some.trailing_zeros()));
    // the longest that the levels need: less if the codes or the room end before it
    let mut max = longest;

    // ---- first place and last code of each length
    let mut at = [0u32; 32]; // codes shorter than l
    let mut past = [0u32; 33]; // at l + 1: the pattern of l bits past the codes of l bits
    let (mut places, mut code) = (0u32, 0u32);
    for l in 1..=LONGEST {
        let n = u32::from(*counts.add(31 - l)) + u32::from(*counts.add(63 - l));
        at[l] = places;
        places += n;
        code = 2 * code + n;
        past[l + 1] = code;
    }
    at[LONGEST + 1] = places;
    // a length of 0 or over 20
    if places != alpha as u32 {
        return None;
    }

    // ---- canonical order, from both ends of the alphabet
    let keys = z.keys.as_mut_ptr();
    // past the codes: a length that no level reaches
    _mm256_storeu_si256(keys.add(alpha).cast(), _mm256_set1_epi16(31));
    {
        // A place is read, used and stepped: a chain through memory for the symbols of one length, and half the alphabet
        // or more may have one length. So two chains, one from each end.
        //
        // SAFETY of the places: every length is 1 to 20 and the counts are of these very lengths, so each length's
        // places run from `at[l]` up and from `at[l + 1]` down and stay between them. In an odd alphabet both ends come
        // to the middle symbol, and to the same place for it.
        let (mut lo, mut hi) = ([0u32; 24], [0u32; 24]);
        std::ptr::copy_nonoverlapping(at.as_ptr(), lo.as_mut_ptr(), 24);
        std::ptr::copy_nonoverlapping(at.as_ptr().add(1), hi.as_mut_ptr(), 24);
        let (lo, hi) = (lo.as_mut_ptr(), hi.as_mut_ptr());
        let (mut f, mut g) = (len, len.add(alpha - 1));
        let first = u32::from(L::cell(0, 0));
        let (mut j, mut k) = (first, first + (alpha as u32 - 1) * L::STEP);
        while f <= g {
            let (a, b) = (*f as usize, *g as usize);
            let (x, y) = (*lo.add(a) as usize, *hi.add(b) as usize - 1);
            *keys.add(x) = (j + a as u32) as u16;
            *keys.add(y) = (k + b as u32) as u16;
            *lo.add(a) = x as u32 + 1;
            *hi.add(b) = y as u32;
            (f, g) = (f.add(1), g.sub(1));
            (j, k) = (j + L::STEP, k.wrapping_sub(L::STEP));
        }
    }

    // ---- the end symbol and 256 are the last codes of their lengths, and no suffix's symbols
    let l = *len.add(alpha - 1) as usize;
    let end = Odd { code: past[l + 1] - 1, len: l as u32, place: at[l + 1] as usize - 1, end: true };
    let mut odd = [end, Odd { len: 32, end: false, ..end }];
    if alpha == 258 {
        let l = *len.add(256) as usize;
        let back = u32::from(l as u32 == end.len);
        odd[1] = Odd { code: past[l + 1] - 1 - back, len: l as u32, place: (at[l + 1] - 1 - back) as usize, end: false };
        if L::MARKED {
            *keys.add(odd[1].place) = L::special(false, l as u32);
        }
    }
    if L::MARKED {
        *keys.add(end.place) = L::special(true, end.len);
    }
    let mut whole = (at.as_ptr(), past.as_ptr(), keys.cast_const());
    if code > 1 << LONGEST {
        // more codes than patterns
        let was = cut(&mut z.was, &mut at, &mut past, keys, &mut odd, &mut max);
        whole = (was.at.as_ptr(), was.past.as_ptr(), was.keys.as_ptr());
    }
    let short = odd[0].len.min(odd[1].len) <= 10;

    let mut filled = 0usize;
    if min <= 10 {
        // ---- each short code as the first, second and third of an entry
        let own = [z.own[0].as_mut_ptr(), z.own[1].as_mut_ptr(), z.own[2].as_mut_ptr()];
        let (symbol, high) = (_mm256_set1_epi32(L::SYMBOL as i32), _mm256_set1_epi32(L::HIGH as i32));
        let place = L::PLACE.map(|n| _mm_cvtsi32_si128(n));
        let mut i = 0;
        while i < at[11] as usize + 4 {
            let k = _mm256_cvtepu16_epi32(_mm_loadu_si128(keys.add(i).cast()));
            let s = _mm256_and_si256(k, symbol);
            let l = _mm256_or_si256(_mm256_andnot_si256(symbol, k), high);
            for (own, place) in own.iter().zip(place) {
                _mm256_storeu_si256(own.add(i).cast(), _mm256_or_si256(l, _mm256_sll_epi32(s, place)));
            }
            i += 8;
        }

        let (third, alone, two) = (z.third.as_mut_ptr(), z.alone.as_mut_ptr(), z.two.as_mut_ptr());
        if pairs && 2 * min <= 10 {
            // ---- `third`: the codes in the widest level, the narrower ones by halving
            if triples && 3 * min <= 10 {
                let bits = 10 - 2 * min;
                let to = third.add(1 << bits);
                let n = at[bits as usize + 1] as usize;
                let (mut p, mut i) = (0, 0);
                if min == 1 {
                    // spans of 16 to 128
                    while i < at[5] as usize {
                        let k = _mm256_set1_epi32(*own[2].add(i).cast());
                        let end = p + (256 >> (*own[2].add(i) & 31));
                        while p < end {
                            _mm256_storeu_si256(to.add(p).cast(), k);
                            _mm256_storeu_si256(to.add(p + 8).cast(), k);
                            p += 16;
                        }
                        i += 1;
                    }
                }
                // of up to 16; a code that is too long moves nothing
                while i < n {
                    for q in i..i + 4 {
                        let k = _mm256_set1_epi32(*own[2].add(q).cast());
                        _mm256_storeu_si256(to.add(p).cast(), k);
                        _mm256_storeu_si256(to.add(p + 8).cast(), k);
                        p += (1usize << bits) >> (*own[2].add(q) & 31);
                    }
                    i += 4;
                }
                zeros(to.add(p), to.add(1 << bits));
                if short {
                    strike(to, bits, &odd);
                }
                halve::<false>(third, third, bits);
            } else {
                zeros(third, third.add(2 << (10 - 2 * min)));
            }

            // ---- `two` and `alone`: the same way
            let bits = 10 - min;
            if LEVELS {
                zeros(two, two.add(32));
                for bits in min..=bits {
                    // (narrow levels first: a level's overshoot lies in the next one's place)
                    let to = two.add(1 << bits);
                    let p = level::<32, false>(to, to, bits, own[1], at.as_ptr(), third);
                    zeros(to.add(p), to.add(1 << bits));
                    if short {
                        strike(to, bits, &odd);
                    }
                }
            } else {
                let (to, single) = (two.add(1 << bits), alone.add(1 << bits));
                let p = level::<32, true>(to, single, bits, own[1], at.as_ptr(), third);
                zeros(to.add(p), to.add(1 << bits));
                zeros(single.add(p), single.add(1 << bits));
                if short {
                    // (`halve` never takes one of these from `alone`: their entries in `two` are 0, so not too long)
                    strike(to, bits, &odd);
                }
                halve::<true>(alone, two, bits);
            }
        } else {
            zeros(two, two.add(2 << (10 - min)));
        }

        // ---- the root
        filled = level::<BLOCK, false>(t.root, t.root, 10, own[0], at.as_ptr(), two);
        if short {
            for o in odd.iter().filter(|o| o.len <= 10) {
                let span = 1usize << (10 - o.len);
                let e = if o.end { L::end(o.len) } else { L::s256(o.len) };
                std::slice::from_raw_parts_mut(t.root.add(o.code as usize * span), span).fill(e);
            }
        }
    }

    // ---- patterns past the short codes
    let mut w = filled;
    let mut used = 0usize;
    let mut o = 0usize; // cells written
    let sub = t.sub.add(L::FIRST_CELL);
    if max > 10 {
        let ramp = _mm256_setr_epi32(0, 1, 2, 3, 4, 5, 6, 7);
        let swap = _mm256_broadcastsi128_si256(_mm_setr_epi8(3, 2, 1, 0, 7, 6, 5, 4, 11, 10, 9, 8, 15, 14, 13, 12));
        let mut i = at[11] as usize; // the next code
        let mut from = past[11] << 10; // where the codes of the length start, in codes of 20 bits
        let mut l = 11;
        while l <= max as usize {
            let to = past[l + 1] << (20 - l);
            // up to root entry `r` the longest code has `l` bits. If that is no entry, nothing moves until a later length
            let mut r = (to + if l == max as usize { 1023 } else { 0 } >> 10) as usize;
            let d = l as u32 - 10;
            let mut next = used + ((r - w) << d);
            if next > L::CELLS {
                // no room for all of these, and none for the later ones, which want as much or more
                r = w + ((L::CELLS - used) >> d);
                next = used + ((r - w) << d);
                max = l as u32;
            }
            // SAFETY of the pointers: `w` and `r` are at most 1024, so at most 8 entries are written past the root
            let step = L::plain_pointer(0, 1).wrapping_sub(L::plain_pointer(0, 0)) << d;
            let mut e = _mm256_add_epi32(_mm256_set1_epi32(L::plain_pointer(d, used as u32) as i32), _mm256_mullo_epi32(ramp, _mm256_set1_epi32(step as i32)));
            let mut k = w;
            loop {
                let e8 = if L::SWAP { _mm256_shuffle_epi8(e, swap) } else { e };
                _mm256_storeu_si256(t.root.add(k).cast(), e8);
                k += 8;
                if k >= r {
                    break;
                }
                e = _mm256_add_epi32(e, _mm256_set1_epi32(8 * step as i32));
            }
            // SAFETY of the cells: the codes under these entries have `next - used` cells together, so `o` ends at `next`
            // at most, which is within `CELLS`; a store reaches 48 cells on. `keys` is read up to 48 past the alphabet.
            //
            // shorter codes under the first of these entries: mostly none to two
            let stop = if r == w { i } else { at[l] as usize };
            for _ in 0..2 {
                let k = *keys.add(i);
                let go = usize::from(i < stop);
                let n = go << ((l as u32).wrapping_sub(u32::from(k)) & 31);
                fill(sub.add(o), k, n);
                (i, o) = (i + go, o + n);
            }
            while i < stop {
                let k = *keys.add(i);
                let n = 1usize << (l as u32 - u32::from(k & 31));
                fill(sub.add(o), k, n);
                (i, o) = (i + 1, o + n);
            }
            // a cell a code
            let n = if r == w { 0 } else { ((r as u32) << 10).min(to) - from >> (20 - l) } as usize;
            let mut q = 0;
            loop {
                for v in 0..3 {
                    let x = _mm256_loadu_si256(keys.add(i + q + 16 * v).cast());
                    _mm256_storeu_si256(sub.add(o + q + 16 * v).cast(), x);
                }
                q += 48;
                if q >= n {
                    break;
                }
            }
            (i, o) = (i + n, o + n);
            (w, used, from) = (r, next, to);
            l += 1;
        }
    }
    const { assert!(SPARE >= 48 && ROOT == 1024) };
    if o < used {
        // patterns under the last entry that no code has
        fill(sub.add(o), L::NO_CELL, used - o);
    }
    if L::BARE {
        // a cell without a symbol (bit 6 clear) had its length in byte 0 only for the loop above
        let (mut q, high) = (0, _mm256_set1_epi16(!0xff));
        while q < used {
            let x = _mm256_loadu_si256(sub.add(q).cast());
            let whole = _mm256_or_si256(_mm256_srai_epi16(_mm256_slli_epi16(x, 9), 15), high);
            _mm256_storeu_si256(sub.add(q).cast(), _mm256_and_si256(x, whole));
            q += 16;
        }
    }
    if w < ROOT {
        std::slice::from_raw_parts_mut(t.root.add(w), ROOT - w).fill(if max > 10 { L::NONE } else { L::BAD });
    }

    // ---- what goes with the table, after all that is written past an end
    if L::MARKED {
        std::slice::from_raw_parts_mut(t.sub, L::FIRST_CELL).fill(0);
        if let (Some((a, b)), true) = (L::PAIRS, short) {
            for o in odd.iter().filter(|o| o.len <= 10) {
                let at = t.sub.add(if o.end { a } else { b });
                (*at, *at.add(1)) = (L::bare(L::special(o.end, o.len)), L::bare(L::special(o.end, o.len)));
            }
        }
    }
    for i in 0..8 {
        _mm256_storeu_si256(t.lens.add(32 * i).cast(), _mm256_loadu_si256(len.add(32 * i).cast()));
    }
    if let Some((outside, count)) = L::ARRAYS {
        let (lo, hi) = (_mm256_set1_epi32(min as i32), _mm256_set1_epi32(longest as i32));
        let (none, all) = (_mm256_set1_epi32(outside), _mm256_set1_epi32(if count { alpha as i32 } else { 0 }));
        let mut l = _mm256_setr_epi32(0, 1, 2, 3, 4, 5, 6, 7);
        let (at, past, keys) = whole;
        for i in 0..3 {
            let read = |x: *const u32| _mm256_loadu_si256(x.add(8 * i).cast());
            let (before, end, at) = (read(past), read(past.add(1)), read(at));
            let base = _mm256_sub_epi32(_mm256_add_epi32(before, before), at);
            let limit = _mm256_add_epi32(end, _mm256_set1_epi32(-1));
            let (less, more) = (_mm256_cmpgt_epi32(lo, l), _mm256_cmpgt_epi32(l, hi));
            _mm256_storeu_si256(t.limit.add(8 * i).cast(), _mm256_blendv_epi8(limit, none, _mm256_or_si256(less, more)));
            _mm256_storeu_si256(t.base.add(8 * i).cast(), _mm256_blendv_epi8(base, all, more));
            l = _mm256_add_epi32(l, _mm256_set1_epi32(8));
        }
        let shift = _mm_cvtsi32_si128(L::SYMBOL.trailing_zeros() as i32);
        for i in 0..alpha.div_ceil(16) {
            let x = _mm256_loadu_si256(keys.add(16 * i).cast());
            _mm256_storeu_si256(t.perm.add(16 * i).cast(), _mm256_srl_epi16(x, shift));
        }
        *t.perm.add(end.place) = alpha as u16 - 1;
        if alpha == 258 {
            *t.perm.add(odd[1].place) = 256;
        }
    }
    Some(Made { min, cells: used as u32 })
}
