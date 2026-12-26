"""Apply the compact dictionary to a tree: `apply.py TREE [nodedup] [layout-only]`."""
import re, sys
T = sys.argv[1]; dedup = 'nodedup' not in sys.argv
def rd(p): return open(f'{T}/src/{p}').read()
def wr(p, s): open(f'{T}/src/{p}', 'w').write(s)
def one(s, a, b, n=1):
    assert s.count(a) == n, (s.count(a), a)
    return s.replace(a, b)

# ---- interval_rle: every reader takes `offs, spelling`
p = 'open/interval_rle.rs'; s = rd(p)
s = one(s, '''    let l = lens[i];
    if l == LONG {
        long_word(&inline16[i], spelling)
    } else {
        &inline16[i][..usize::from(l)]
    }
''', '''    &spelling[offs[i] as usize..offs[i + 1] as usize]
''')
s = one(s, '''        let i = code as usize;
        let l = lens[i];
        if l == 2 {
''', '''        let w = word_slice(code, offs, spelling);
        if w.len() == 2 {
''')
s = one(s, '''        } else if l != LONG {
            i32::from(inline16[i][2]) - i32::from(a)
        } else {
            let w = long_word(&inline16[i], spelling);
            i32::from(w[2]) - i32::from(a)
''', '''        } else {
            i32::from(w[2]) - i32::from(a)
''')
s = one(s, '''            let l = lens[code as usize];
            if l == LONG {
                long_word(&inline16[code as usize], spelling).len()
            } else {
                usize::from(l)
            }
''', '''            word_slice(code, offs, spelling).len()
''')
s = re.sub(r"lens: &\[u8\],\s*inline16: &('a )?\[\[u8; INLINE\]\],", "offs: &[u32],", s)
s = re.sub(r"lens: &'a \[u8\],\s*inline: &'a \[\[u8; INLINE\]\],", "offs: &'a [u32],", s)
s = re.sub(r"\blens,\s*inline16,", "offs,", s)
s = re.sub(r"\blens,\s*inline: inline16,", "offs,", s)
s = re.sub(r"self\.lens,\s*self\.inline,", "self.offs,", s)
s, k = re.subn(r"let lens = &o\.lens\[\.\.\];\s*let inline16 = &o\.inline16\[\.\.\];", "let offs = &o.offsets[..];", s); assert k == 1
s = one(s, '&o.lens, &o.inline16, &o.spelling', '&o.offsets, &o.spelling')
s = one(s, 'let saved_codes = o.lens.len();', 'let saved_codes = o.offsets.len();')
s = one(s, 'if o.lens.len() >= stop {', 'if o.offsets.len() > stop {')
s = one(s, '''        o.lens.truncate(saved_codes);
        o.inline16.truncate(saved_codes);
''', '''        o.offsets.truncate(saved_codes);
''')
a = s.index('        let new_code = o.lens.len();'); b = s.index('        o.rle_meta.revert.push((x, e));')
new = '''        let new_code = o.offsets.len() - 1;
        o.spelling.extend_from_slice(&o.rle_meta.edit_buf);
        o.offsets.push(o.spelling.len() as u32);
''' if not dedup else '''        // (a long word the edit has made before is spelled once: most rows of a frequent run of
        // equal letters end in the same few words)
        let word = &o.rle_meta.edit_buf[..];
        let made = (elen > INLINE).then(|| &mut made[edit_hash(word) & (MADE - 1)]);
        let new_code = match made {
            Some(&mut c) if c != 0 && word_slice(c.into(), &o.offsets, &o.spelling) == word => {
                c.into()
            }
            made => {
                let c = o.offsets.len() - 1;
                o.spelling.extend_from_slice(word);
                o.offsets.push(o.spelling.len() as u32);
                if let Some(at) = made {
                    // `c < stop <= u16::MAX`
                    *at = c as u16;
                }
                c
            }
        };
'''
s = s[:a] + new + s[b:]
if dedup:
    s = one(s, '''    let mut i = 0usize;
    let nhits = o.rle_meta.hits.len();
''', '''    let mut made = [0u16; MADE];
    let mut i = 0usize;
    let nhits = o.rle_meta.hits.len();
''')
    s = one(s, '''/// Main entry point called from `Kernel::walk`''', '''/// Words the RLE1 edit remembers, one a hash
const MADE: usize = 512;

/// A hash of an edited word longer than `INLINE`, from its ends, its middle and its length
#[inline]
fn edit_hash(w: &[u8]) -> usize {
    let at = |i: usize| u64::from_le_bytes(w[i..i + 8].try_into().unwrap());
    let h = at(0).wrapping_mul(0xBF58_476D_1CE4_E5B9)
        ^ at(w.len() - 8)
            .rotate_left(29)
            .wrapping_mul(0x94D0_49BB_1331_11EB)
        ^ at(w.len() / 2 - 4).wrapping_mul(0xD6E8_FEB8_6659_FD93)
        ^ (w.len() as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15);
    (h ^ (h >> 30)) as usize
}

/// Main entry point called from `Kernel::walk`''')
s = s.replace('`inline16`, `lens`, `spelling` pristine', '`offsets`, `spelling` pristine')
s, k = re.subn(r"use super::\{long_slot, long_word, Kernel, INLINE, LONG\};", "use super::{Kernel, INLINE};", s); assert k == 1
wr(p, s)

# ---- the seal
p = 'open/endpoint/out_scratch_flat.rs'; s = rd(p)
f = s.index('fn induced_out_scratch_flat_with<'); g = s.index('/// Fused `elim -> seal + wire`')
h, m, t = s[:f], s[f:g], s[g:]
m = one(m, '''            edges,
            inline16,''', '''            edges,
            offsets,
            inline16,''')
m = one(m, '''        begin_inline_reset(if n >= 65_536 { 2048 } else { 0 }, inline16, lens);
''', '''        let reserve = if n >= 65_536 { 2048 } else { 0 };
        if collect_meta {
            begin_offsets(reserve, offsets, spelling);
        } else {
            begin_inline_reset(reserve, inline16, lens);
        }
''')
m = one(m, '''                    let code = lens.len() as u32;
                    if''', '''                    let code = if collect_meta {
                        offsets.len() as u32 - 1
                    } else {
                        lens.len() as u32
                    };
                    if''')
m = one(m, '''                    inline16.push(arr);
                    lens.push((wlen + 1) as u8);
''', '''                    if collect_meta {
                        // (one 16-byte store of a word of any length)
                        let end = spelling.len() + wlen + 1;
                        spelling.extend_from_slice(&arr);
                        spelling.truncate(end);
                        offsets.push(end as u32);
                    } else {
                        inline16.push(arr);
                        lens.push((wlen + 1) as u8);
                    }
''')
m = one(m, '''                        if old != 0
                            && lens[old] == LONG
                            && super::super::long_word(&inline16[old], spelling) == bytes
                        {
''', '''                        let same = old != 0
                            && if collect_meta {
                                &spelling[offsets[old] as usize..offsets[old + 1] as usize] == bytes
                            } else {
                                lens[old] == LONG
                                    && super::super::long_word(&inline16[old], spelling) == bytes
                            };
                        if same {
''')
m, k = re.subn(r'''let code = lens\.len\(\) as u32;
\s*inline16\s*\.push\(super::super::long_slot\(start as u32, spelling\.len\(\) as u32\)\);
\s*lens\.push\(LONG\);
''', '''let code = if collect_meta {
    offsets.push(spelling.len() as u32);
    offsets.len() as u32 - 2
} else {
    inline16.push(super::super::long_slot(start as u32, spelling.len() as u32));
    lens.push(LONG);
    lens.len() as u32 - 1
};
''', m); assert k == 2, k
h = one(h, '''#[inline(always)]
fn long_hash(''', '''/// An empty dictionary of the form an RLE1 edit works on: word `c` is
/// `spelling[offsets[c]..offsets[c + 1]]`, and the first 256 words are the bytes
fn begin_offsets(reserve: usize, offsets: &mut Vec<u32>, spelling: &mut Vec<u8>) {
    offsets.clear();
    offsets.reserve_exact(reserve + 1);
    offsets.extend(0..=256);
    spelling.clear();
    spelling.extend(0..=255u8);
}

#[inline(always)]
fn long_hash(''')
wr(p, h + m + t)

# ---- Kernel
p = 'open.rs'; s = rd(p)
f = s.index('    fn construct_ranks'); g = s.index('fn run_ranks', f)
c = s[f:g].replace('self.lens.len()', 'self.words()'); assert c.count('self.words()') == 2
s = s[:f] + c + s[g:]
i = s.index('        let wide = self.lens.len() - 1 > (u32::MAX >> bits) as usize;'); j = s.index('let xor = !lanes::fits(wide, self.lens.len(), m, bits);', i)
e = j + 60
s = s[:i] + s[i:e].replace('self.lens.len()', 'self.words()') + s[e:]
doc = s.index('    /// `front-ranks`: a Program\'s construction')
if '    /// Copy the front\'s strips' in s[:doc]: doc = s.index('    /// Copy the front\'s strips')
s = s[:doc] + '''    /// Words of the dictionary. A build that collected what an RLE1 edit needs left it as offsets.
    fn words(&self) -> usize {
        if self.rle_meta.valid {
            self.offsets.len() - 1
        } else {
            self.lens.len()
        }
    }

''' + s[doc:]
wr(p, s)

# ---- Program
p = 'open/out_tail_tour/program.rs'; s = rd(p)
s = one(s, '''#[cfg(any(test, not(feature = "spell-inline-long")))]
use super::super::long_word;
''', '')
s = one(s, '''#[cfg(any(test, not(feature = "spell-inline-long")))]
use super::LONG;
''', '')
s = one(s, '''    slots: Vec<[u8; INLINE]>,
    widths: Vec<u8>,
    long: Vec<u8>,
''', '''    dict: Dict,
''')
s = s.replace('o.lens.len() > stop as usize', 'o.offsets.len() > stop as usize + 1')
s = s.replace('(o.lens.len(), o.spelling.len())', '(o.offsets.len(), o.spelling.len())')
assert 'o.lens.len()' not in s
s = one(s, '''        std::mem::swap(&mut self.slots, &mut o.inline16);
        std::mem::swap(&mut self.widths, &mut o.lens);
        std::mem::swap(&mut self.long, &mut o.spelling);
''', '''        self.dict.take(&mut o.offsets, &mut o.spelling)?;
''')
s, k = re.subn(r'''&self\.slots,\s*&self\.widths,\s*&self\.long,''', '&self.dict,', s); assert k == 2, k
s, k = re.subn(r'use super::\{(\s*)page_start, ', r'use super::{\1page_start, Dict, ', s); assert k == 1
i = s.find('    #[cfg(not(feature = "spell-inline-long"))]\n    fn spell'); 
if i < 0: i = s.find('#[cfg(not(feature = "spell-inline-long"))]\n    #[inline')
print('plain speller at', i)
wr(p, s)
p = 'open/out_tail_tour/program.rs'; s = rd(p)
a = s.index('    #[cfg(not(feature = "spell-inline-long"))]\n    #[inline(never)]\n    fn spell'); b = s.index('        Some(d)\n    }\n', a) + len('        Some(d)\n    }\n')
s = s[:a] + '''    #[cfg(not(feature = "spell-inline-long"))]
    #[inline(never)]
    fn spell(&self, page: &[u8], dst: &mut [u8]) -> Option<usize> {
        self.dict.spell_tail(page, dst, 0)
    }
''' + s[b:]
s = s.replace(', INLINE, N,', ', N,') if s.count('INLINE') == 1 else s
wr(p, s)

p = 'open/out_tail_tour.rs'; s = rd(p)
a = s.index('/// Safe entry point for `Program::spell`'); b = s.index('impl Arena {\n    /// Walk the block through', a)
s = s[:a] + '''/// A program's dictionary: word `c` is `bytes[offs[c]..offs[c + 1]]`
///
/// Invariant (`take`, the one writer): `offs` never falls, and `INLINE` bytes follow the last word,
/// so `INLINE` bytes can be read from where any word starts.
#[derive(Default)]
pub(super) struct Dict {
    offs: Vec<u32>,
    bytes: Vec<u8>,
}

impl Dict {
    /// Takes the words over, and leaves the last job's allocations for the next to be built in.
    fn take(&mut self, offs: &mut Vec<u32>, bytes: &mut Vec<u8>) -> Option<()> {
        let end = u32::try_from(bytes.len()).ok()?;
        let falls = offs.windows(2).fold(false, |f, w| f | (w[0] > w[1]));
        if falls || offs.last() != Some(&end) {
            return None;
        }
        bytes.extend_from_slice(&[0; INLINE]);
        std::mem::swap(&mut self.offs, offs);
        std::mem::swap(&mut self.bytes, bytes);
        Some(())
    }

    fn word(&self, c: usize) -> &[u8] {
        &self.bytes[self.offs[c] as usize..self.offs[c + 1] as usize]
    }

    /// Spells `page` from `d` on with exact copies.
    fn spell_tail(&self, page: &[u8], dst: &mut [u8], mut d: usize) -> Option<usize> {
        for pair in page.chunks_exact(2) {
            let word = self.word(usize::from(u16::from_le_bytes([pair[0], pair[1]])));
            dst.get_mut(d..d + word.len())?.copy_from_slice(word);
            d += word.len();
        }
        Some(d)
    }
}

/// `spell_inline_long_body` for a `Dict`. A word of up to `INLINE` bytes is one copy of `INLINE`.
///
/// # Safety (B5)
/// - `start_wi <= cnt` and `page.len() == cnt * 2`.
/// - `out_ptr` points to `limit` writable bytes, disjoint from `page` and `dict`.
/// - `d + (cnt - start_wi) * INLINE <= limit`.
/// - every `u16` code `w` of `page` has `w + 1 < dict.offs.len()`. (By `Dict`'s invariant `INLINE`
///   bytes and the whole word are then readable where it starts.)
/// - If `AVX2`, the running CPU supports `avx2`.
#[cfg(feature = "spell-inline-long")]
#[inline(always)]
unsafe fn spell_dict_body<const AVX2: bool>(
    page: &[u8],
    start_wi: usize,
    cnt: usize,
    out_ptr: *mut u8,
    d: usize,
    dict: &Dict,
    limit: usize,
) -> ChunkHit {
    debug_assert!(start_wi <= cnt && page.len() == cnt * 2);
    debug_assert!(d + (cnt - start_wi) * INLINE <= limit);
    let p_base = page.as_ptr();
    let mut p_cur = p_base.add(start_wi * 2);
    let p_end = p_base.add(cnt * 2);
    let offs = dict.offs.as_ptr();
    let bytes = dict.bytes.as_ptr();
    let mut dst = out_ptr.add(d);

    #[cfg(all(target_arch = "x86_64", not(miri)))]
    core::arch::asm!(".p2align 6", options(nomem, nostack, preserves_flags));

    while p_cur < p_end {
        let w = usize::from(u16::from_le((p_cur as *const u16).read_unaligned()));
        debug_assert!(w + 1 < dict.offs.len());
        let from = *offs.add(w) as usize;
        let len = *offs.add(w + 1) as usize - from;
        if len <= INLINE {
            std::ptr::copy_nonoverlapping(bytes.add(from), dst, INLINE);
            dst = dst.add(len);
            p_cur = p_cur.add(2);
            continue;
        }
        let wi = (p_cur.offset_from(p_base) as usize) >> 1;
        let ld = dst.offset_from(out_ptr) as usize;
        let end = ld + len;
        if end + (cnt - wi - 1) * INLINE > limit {
            return ChunkHit::Long { wi, w, d: ld };
        }
        if AVX2 {
            #[cfg(target_arch = "x86_64")]
            copy_long_avx2_bl64(dst, bytes.add(from), len);
        } else {
            copy_long_portable(dst, bytes.add(from), len);
        }
        dst = out_ptr.add(end);
        p_cur = p_cur.add(2);
    }
    ChunkHit::Done(dst.offset_from(out_ptr) as usize)
}

/// # Safety
/// `spell_dict_body`'s, on a CPU with AVX2
#[cfg(all(feature = "spell-inline-long", target_arch = "x86_64"))]
#[target_feature(enable = "avx2")]
#[inline(never)]
unsafe fn spell_dict_avx2(
    page: &[u8],
    start_wi: usize,
    cnt: usize,
    out_ptr: *mut u8,
    d: usize,
    dict: &Dict,
    limit: usize,
) -> ChunkHit {
    spell_dict_body::<true>(page, start_wi, cnt, out_ptr, d, dict, limit)
}

/// Safe entry point for `Program::emit_pages` (`program.rs` keeps `#![forbid(unsafe_code)]`).
///
/// Precondition upheld by `Program::capture`: every `u16` code in `page` came from `o.edges`
/// and is below the number of words in `dict`.
#[cfg(feature = "spell-inline-long")]
#[inline]
pub(super) fn spell_program_page(
    page: &[u8],
    dst: &mut [u8],
    dict: &Dict,
    avx2: bool,
) -> Option<usize> {
    if page.len() % 2 != 0 {
        return None;
    }
    let (cnt, limit) = (page.len() / 2, dst.len());
    let (mut d, mut wi) = (0, 0);
    while wi < cnt && d + (cnt - wi) * INLINE <= limit {
        let out = dst.as_mut_ptr();
        // SAFETY: the loop's condition is the bound on `limit == dst.len()`, `page`, `dst` and
        // `dict` are disjoint borrows, and `Program::capture` verified every code.
        let hit = unsafe {
            match avx2 {
                #[cfg(target_arch = "x86_64")]
                true => spell_dict_avx2(page, wi, cnt, out, d, dict, limit),
                _ => spell_dict_body::<false>(page, wi, cnt, out, d, dict, limit),
            }
        };
        match hit {
            ChunkHit::Done(end) => return Some(end),
            ChunkHit::Long { wi: at, w, d: ld } => {
                let word = dict.word(w);
                dst.get_mut(ld..ld + word.len())?.copy_from_slice(word);
                d = ld + word.len();
                wi = at + 1;
            }
        }
    }
    dict.spell_tail(&page[wi * 2..], dst, d)
}

''' + s[b:]
wr(p, s)

p = 'open/out_tail_tour/program/checks.rs'; s = rd(p)
a = s.index('fn fixture()'); b = s.index('fn packed(words')
s = s[:a] + '''fn fixture() -> Program {
    let (mut offs, mut bytes) = (vec![0], Vec::new());
    let mut word = |len: usize, byte: u8| {
        bytes.resize(bytes.len() + len, byte);
        offs.push(bytes.len() as u32);
    };
    for byte in 0..=255 {
        word(1, byte);
    }
    for len in 0..=super::super::INLINE {
        word(len, len as u8 + 21);
    }
    for n in [17, 63, 491, 70_000] {
        word(n, 79);
    }
    let mut p = Program::default();
    p.dict.take(&mut offs, &mut bytes).unwrap();
    p
}

fn reference(p: &Program, codes: &[u16]) -> Vec<u8> {
    let mut out = Vec::new();
    for &w in codes {
        out.extend_from_slice(p.dict.word(usize::from(w)));
    }
    out
}

#[test]
fn a_dictionary_whose_offsets_fall_is_refused() {
    let mut d = Dict::default();
    for bad in [&[0u32, 4, 3][..], &[0, 1, 2], &[], &[5, 5]] {
        assert_eq!(d.take(&mut bad.to_vec(), &mut vec![7; 3]), None);
    }
    assert_eq!(d.take(&mut vec![0, 0, 3], &mut vec![7; 3]), Some(()));
    assert_eq!((d.word(0), d.word(1)), (&[][..], &[7, 7, 7][..]));
}

/// Every word length around the copies' steps, with and without room past the page's words, by
/// the vector and the portable loop
#[test]
#[cfg(feature = "spell-inline-long")]
fn miri_dictionary_words_at_every_boundary() {
    let (mut offs, mut bytes) = (vec![0], Vec::new());
    for len in 0..=130usize {
        bytes.extend((0..len).map(|i| (i * 31 + len) as u8));
        offs.push(bytes.len() as u32);
    }
    let mut d = Dict::default();
    d.take(&mut offs, &mut bytes).unwrap();
    for avx2 in [false, !cfg!(miri) && Kernels::detect().avx2] {
        for w in 0..=130u16 {
            let codes = [1, w, 16, w, 15, 130, w];
            let want: Vec<u8> = codes
                .iter()
                .flat_map(|&c| d.word(c.into()).to_vec())
                .collect();
            for room in [0, 1, 15, 16, 7 * 16, 400] {
                let page = packed(&codes).into_boxed_slice();
                let mut out = vec![0x55; want.len() + room].into_boxed_slice();
                assert_eq!(
                    super::super::spell_program_page(&page, &mut out, &d, avx2),
                    Some(want.len())
                );
                assert_eq!(&out[..want.len()], &want[..], "word {w} room {room}");
            }
            let mut short = vec![0x55; want.len() - 1].into_boxed_slice();
            assert_eq!(
                super::super::spell_program_page(&packed(&codes), &mut short, &d, avx2),
                None
            );
        }
    }
}

''' + s[b:]
s = s.replace('INLINE;', 'INLINE;')
wr(p, s)

p = 'open/direct_spell_tests.rs'; s = rd(p)
a = s.index("            let mut dst = vec![0xAAu8; want.len() + codes.len() * INLINE + 64];\n            let got_n =\n                out_tail_tour::spell_program_page(&exact"); b = s.index("            // Force early bailout on the second LONG word", a)
s = s[:a] + s[b:]
s = one(s, 'Verifies `spell_codes_fast` and `spell_program_page` across', 'Verifies `spell_codes_fast` across')
wr(p, s)
