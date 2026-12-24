//! literal-gap-packets probe. Research only: lives in a scratch copy, never in src/.
use super::*;
use std::arch::x86_64::*;

pub const STRIDE: usize = 264;
const LUT: [u64; 256] = {
    let mut t = [0u64; 256];
    let mut m = 0usize;
    while m < 256 {
        let (mut v, mut k, mut b) = (0u64, 0u32, 0u64);
        while b < 8 {
            if m >> b & 1 == 1 { v |= b << (8 * k); k += 1; }
            b += 1;
        }
        t[m] = v;
        m += 1;
    }
    t
};

#[derive(Default)]
pub struct Tape {
    arena: Arena,
    pub scratch: Vec<u8>,
    segs: Vec<(u16, u16, u16)>,
    pub pos: Vec<u8>,
    pub npos: Vec<u16>,
}
pub struct Blk {
    pub links: Vec<u32>, pub root: u32, pub bits: u32, pub stop: u32, pub n: usize,
    pub slots: Vec<[u8; INLINE]>, pub widths: Vec<u8>, pub long: Vec<u8>, pub len: usize,
}
const PAD: usize = 64;

/// stops of one flush: bit i set when code i is >= 256, plus the forced last one
#[inline]
#[target_feature(enable = "avx2")]
unsafe fn stops(b: *const u16, len: usize) -> u32 {
    let hi = _mm256_set1_epi16(0xFF00u16 as i16);
    let z = _mm256_setzero_si256();
    let a = _mm256_cmpeq_epi16(_mm256_and_si256(_mm256_loadu_si256(b as *const _), hi), z);
    let c = _mm256_cmpeq_epi16(_mm256_and_si256(_mm256_loadu_si256(b.add(16) as *const _), hi), z);
    let p = _mm256_permute4x64_epi64::<0xD8>(_mm256_packs_epi16(a, c));
    let m = !(_mm256_movemask_epi8(p) as u32);
    let keep = u32::MAX >> (32 - len as u32);
    (m & keep) | 1 << (len - 1)
}
#[inline]
#[target_feature(enable = "avx2,popcnt")]
unsafe fn put_stops(mut m: u32, tlen: usize, dst: *mut u8, mut c: usize) -> usize {
    let mut base = tlen as u64 * 0x0101_0101_0101_0101;
    for _ in 0..4 {
        let b = (m & 255) as usize;
        (dst.add(c) as *mut u64).write_unaligned(LUT[b].wrapping_add(base));
        c += (b as u32).count_ones() as usize;
        m >>= 8;
        base = base.wrapping_add(0x0808_0808_0808_0808);
    }
    c
}

/// one flush's stop work, outlined so the chase itself keeps its baseline code generation
#[target_feature(enable = "avx2,popcnt")]
#[inline(never)]
unsafe fn flush(b: *const u16, len: usize, tlen: usize, dst: *mut u8, c: usize) -> usize {
    put_stops(stops(b, len), tlen, dst, c)
}
#[target_feature(enable = "avx2,popcnt")]
#[inline(never)]
unsafe fn flush_mask(b: *const u16, len: usize, dst: *mut u32) { dst.write_unaligned(stops(b, len)) }

/// run_out_u16_v2_fast verbatim, plus the stop stream at each flush
#[inline(never)]
unsafe fn chase_c<const V: u8, const BITS: u32, const L: usize>(a: &mut Arena, npos: &mut Vec<u16>, posv: &mut [u8], links: &[u32], initial: &[u32; N], root: u32,
    stop: u32, n: usize, max_pages: usize, out: &mut [u8], seg_head: &mut [u16; N], seg_tail: &mut [u16; N], seg_tail_len: &mut [u16; N],
) -> Option<([usize; N], usize)> {
    let mask = (1u32 << BITS) - 1;
    let m = links.len();
    let links_ptr = links.as_ptr();
    let mut follower = [N; N];
    let mut owner: [usize; L] = std::array::from_fn(|k| k);
    let mut state: [u32; L] = std::array::from_fn(|k| initial[k]);
    let mut batch = [[0u16; QUANTUM]; L];
    let (mut next, mut complete, mut taken, mut num_pages) = (L, 0, 0, 0usize);
    let mut late = [[0usize; 3]; L];
    while complete < N {
        core::arch::asm!(".p2align 6", options(nomem, nostack, preserves_flags));
        #[allow(clippy::needless_range_loop)]
        for step in 0..QUANTUM {
            for lane in 0..L {
                let x = state[lane];
                batch[lane][step] = (x >> BITS) as u16;
                state[lane] = *links_ptr.add((x & mask) as usize);
            }
        }
        for lane in 0..L {
            let part = owner[lane];
            if part == N { continue; }
            let done = (state[lane] >> BITS) == stop;
            let len = if done { batch[lane].iter().position(|&x| x == stop as u16).unwrap_or(QUANTUM) } else { QUANTUM };
            taken += len;
            if taken > m || len == 0 { return None; }
            let mut tpage = seg_tail[part];
            let mut tlen = usize::from(seg_tail_len[part]);
            if tpage == NONE_PAGE || tlen == PAGE_CODES {
                if num_pages >= max_pages { return None; }
                let p = num_pages as u16;
                num_pages += 1;
                a.next_page.push(NONE_PAGE);
                npos.push(0);
                if tpage == NONE_PAGE { seg_head[part] = p; } else { a.next_page[usize::from(tpage)] = p; }
                seg_tail[part] = p;
                tpage = p;
                tlen = 0;
            }
            let base = page_start(n, tpage, U16_PAGE_BYTES) + tlen * 2;
            if len == QUANTUM {
                write_u16_quantum32_fast((&mut out[base..base + 64]).try_into().unwrap(), &batch[lane]);
            } else {
                write_u16_slice_le(&mut out[base..base + len * 2], &batch[lane][..len]);
            }
            if V == 1 {
                flush_mask(batch[lane].as_ptr(), len, posv.as_mut_ptr().add(usize::from(tpage) * STRIDE + (tlen >> 3)) as *mut u32);
            } else if V == 2 {
                let c = &mut npos[usize::from(tpage)];
                *c = flush(batch[lane].as_ptr(), len, tlen, posv.as_mut_ptr().add(usize::from(tpage) * STRIDE), usize::from(*c)) as u16;
            } else if V == 3 {
                // the stop work of this lane's previous flush, whose tape bytes have left the store buffer
                let [pp, pl, pn] = late[lane];
                if pn != 0 {
                    let c = &mut npos[pp];
                    *c = flush(out.as_ptr().add(page_start(n, pp as u16, U16_PAGE_BYTES) + pl * 2) as *const u16, pn, pl, posv.as_mut_ptr().add(pp * STRIDE), usize::from(*c)) as u16;
                }
                late[lane] = [usize::from(tpage), tlen, len];
            }
            seg_tail_len[part] = (tlen + len) as u16;
            if done {
                let x = (state[lane] & mask) as usize;
                let offset = (x + m - root as usize) % m;
                let id = (offset * N).div_ceil(m);
                if id >= N || id * m / N != offset { return None; }
                follower[part] = id;
                complete += 1;
                if next < N { owner[lane] = next; state[lane] = initial[next]; next += 1; } else { owner[lane] = N; }
            }
        }
    }
    if V == 3 {
        for [pp, pl, pn] in late {
            if pn != 0 {
                let c = &mut npos[pp];
                *c = flush(out.as_ptr().add(page_start(n, pp as u16, U16_PAGE_BYTES) + pl * 2) as *const u16, pn, pl, posv.as_mut_ptr().add(pp * STRIDE), usize::from(*c)) as u16;
            }
        }
    }
    if taken != m { return None; }
    Some((trace_cycle(&follower)?, num_pages))
}

impl Tape {
    fn size(&mut self, b: &Blk) -> usize {
        let pages = b.links.len() / PAGE_CODES + N + 2;
        if self.scratch.len() < pages * U16_PAGE_BYTES + PAD { self.scratch.resize(pages * U16_PAGE_BYTES + PAD, 0); }
        if self.pos.len() < pages * STRIDE + 8 { self.pos.resize(pages * STRIDE + 8, 0); }
        pages
    }
    /// shipped chase, as Program::record calls it
    #[inline(never)]
    pub fn chase_s(&mut self, b: &mut Blk) {
        let pages = self.size(b);
        let end = self.scratch.len() - PAD;
        let (path, _, h, t, u) = self.arena.chase_pages(&mut b.links, b.root, b.bits, b.stop, end, pages, &mut self.scratch[..end]).unwrap();
        self.segs.clear();
        self.segs.extend(path.map(|s| (h[s], t[s], u[s])));
    }
    #[inline(never)]
    pub fn chase_c<const V: u8>(&mut self, b: &mut Blk) {
        let pages = self.size(b);
        let end = self.scratch.len() - PAD;
        let m = b.links.len();
        self.arena.next_page.clear();
        self.npos.clear();
        let at: [usize; N] = std::array::from_fn(|i| (b.root as usize + i * m / N) % m);
        let initial: [u32; N] = std::array::from_fn(|i| std::mem::replace(&mut b.links[at[i]], (b.stop << b.bits) | at[i] as u32));
        let (mut h, mut t, mut u) = ([NONE_PAGE; N], [NONE_PAGE; N], [0u16; N]);
        macro_rules! go { ($b:literal, $l:literal) => { unsafe { chase_c::<V, $b, $l>(&mut self.arena, &mut self.npos, &mut self.pos, &b.links, &initial, b.root, b.stop, end, pages,
            &mut self.scratch[..end], &mut h, &mut t, &mut u) } } }
        let r = match b.bits { 17 => go!(17, 12), 18 => go!(18, 12), 16 => go!(16, 8), 19 => go!(19, 8), 20 => go!(20, 8), x => panic!("bits {x}") };
        for (a, e) in at.into_iter().zip(initial) { b.links[a] = e; }
        let (path, _) = r.unwrap();
        self.segs.clear();
        self.segs.extend(path.map(|s| (h[s], t[s], u[s])));
    }
    #[inline(always)]
    fn pages(&self, mut f: impl FnMut(usize, usize, usize)) {
        let end = self.scratch.len() - PAD;
        for &(first, last, count) in &self.segs {
            let mut p = first;
            loop {
                let w = if p == last { count as usize } else { PAGE_CODES };
                f(page_start(end, p, U16_PAGE_BYTES), w, usize::from(p));
                if p == last { break; }
                p = self.arena.next_page[usize::from(p)];
            }
        }
    }
    #[inline(never)]
    pub fn spell_s(&self, b: &Blk, dst: &mut [u8]) -> usize {
        let mut d = 0;
        self.pages(|s, w, _| d += spell_program_page(&self.scratch[s..s + 2 * w], &mut dst[d..], &b.slots, &b.widths, &b.long, true).unwrap());
        d
    }
    #[inline(never)]
    pub fn spell_c(&self, b: &Blk, dst: &mut [u8]) -> usize {
        let mut d = 0;
        self.pages(|s, w, p| {
            let c = usize::from(self.npos[p]);
            let wi = unsafe { packets(self.scratch.as_ptr().add(s), w, self.pos.as_ptr().add(p * STRIDE), c, dst, &mut d, &b.slots, &b.widths, &b.long) };
            if wi < w { d += spell_program_page(&self.scratch[s + 2 * wi..s + 2 * w], &mut dst[d..], &b.slots, &b.widths, &b.long, true).unwrap(); }
        });
        d
    }
    /// (codes, codes >= 256, stops)
    pub fn census(&self) -> [usize; 3] {
        let mut r = [0; 3];
        self.pages(|s, w, p| {
            r[0] += w;
            r[1] += self.scratch[s..s + 2 * w].chunks(2).filter(|c| c[1] != 0).count();
            r[2] += usize::from(self.npos[p]);
        });
        r
    }
}

#[inline]
#[target_feature(enable = "avx2")]
unsafe fn lits(src: *const u8, dst: *mut u8) {
    let v = _mm256_packus_epi16(_mm256_loadu_si256(src as *const _), _mm256_loadu_si256(src.add(32) as *const _));
    _mm256_storeu_si256(dst as *mut _, _mm256_permute4x64_epi64::<0xD8>(v));
}
/// Returns the first code not spelled (cnt when the page is complete); `d` is advanced to match.
#[target_feature(enable = "avx2")]
#[inline(never)]
unsafe fn packets(page: *const u8, cnt: usize, pos: *const u8, k: usize, out: &mut [u8], d: &mut usize, slots: &[[u8; INLINE]], widths: &[u8], long: &[u8]) -> usize {
    let limit = out.len();
    if *d + cnt * INLINE + 32 > limit { return 0; }
    let o = out.as_mut_ptr();
    let mut dst = o.add(*d);
    let (wp, sp) = (widths.as_ptr(), slots.as_ptr());
    lits(page, dst);
    let mut at = usize::from(*pos);
    dst = dst.add(at);
    let mut i = 1;
    core::arch::asm!(".p2align 6", options(nomem, nostack, preserves_flags));
    loop {
        let src = page.add(2 * at);
        let w = usize::from((src as *const u16).read_unaligned());
        let len = *wp.add(w);
        if len != LONG {
            std::ptr::copy_nonoverlapping(sp.add(w) as *const u8, dst, INLINE);
            dst = dst.add(usize::from(len));
        } else {
            let v = long_word(&*sp.add(w), long);
            let end = dst.offset_from(o) as usize + v.len();
            if end + (cnt - at - 1) * INLINE + 32 > limit {
                *d = dst.offset_from(o) as usize;
                return at;
            }
            copy_long_avx2_bl64(dst, v.as_ptr(), v.len());
            dst = o.add(end);
        }
        if i == k { break; }
        lits(src.add(2), dst);
        let nx = usize::from(*pos.add(i));
        dst = dst.add(nx - at - 1);
        at = nx;
        i += 1;
    }
    *d = dst.offset_from(o) as usize;
    cnt
}

pub static ARM: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
pub static HITS: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);

/// `Arena::chase_pages` plus the stop stream; `None` exactly where the shipped chase refuses
#[allow(clippy::too_many_arguments)]
pub(super) fn chase_pages_lgp(a: &mut Arena, npos: &mut Vec<u16>, pos: &mut Vec<u8>, links: &mut [u32], root: u32, bits: u32, stop: u32,
    n: usize, max_pages: usize, out: &mut [u8]) -> Option<([usize; N], usize, [u16; N], [u16; N], [u16; N])> {
    if pos.len() < max_pages * STRIDE + 8 { pos.resize(max_pages * STRIDE + 8, 0); }
    let m = links.len();
    a.next_page.clear();
    npos.clear();
    let at: [usize; N] = std::array::from_fn(|i| (root as usize + i * m / N) % m);
    let initial: [u32; N] = std::array::from_fn(|i| std::mem::replace(&mut links[at[i]], (stop << bits) | at[i] as u32));
    let (mut h, mut t, mut u) = ([NONE_PAGE; N], [NONE_PAGE; N], [0u16; N]);
    macro_rules! go { ($b:literal) => { unsafe { chase_c::<2, $b, 12>(a, npos, pos, links, &initial, root, stop, n, max_pages, out, &mut h, &mut t, &mut u) } } }
    let r = if bits == 17 { go!(17) } else { go!(18) };
    for (a, e) in at.into_iter().zip(initial) { links[a] = e; }
    let (path, pages) = r?;
    Some((path, pages, h, t, u))
}
#[allow(clippy::too_many_arguments)]
#[inline]
pub(super) fn page_lgp(scratch: &[u8], s: usize, w: usize, pos: &[u8], c: usize, dst: &mut [u8], d: &mut usize, slots: &[[u8; INLINE]], widths: &[u8], long: &[u8]) -> usize {
    assert!(s + 2 * w + PAD <= scratch.len() && c > 0 && c <= pos.len());
    unsafe { packets(scratch.as_ptr().add(s), w, pos.as_ptr(), c, dst, d, slots, widths, long) }
}
