//! Bounded 3-part Family J check (`Psi_m` near-sortedness & wiring order) on all 233 Open Wikidata blocks:
//!   Part 1: Exact descent & F-bucket / band / band_a boundary decomposition of `Psi_m`.
//!   Part 2: Block 0 trace (first 20 bands in `a`-order and `dst`-order) + 233-block order/cache-line accounting.
//!   Part 3: Micro-kernel timing of ascending-order `edges` stores (chase links & word codes unchanged):
//!     - W0_a_order:            today's `a`-order `wire_contig_avx2` (seq `flatq16`, band-contig `edges`).
//!     - W1_dst_free:           `dst`-order `wire_contig_avx2` on pre-sorted bands (FREE ordering ceiling).
//!     - W2_dst_paid_sort:      `dst`-order `wire_contig_avx2` paying radix counting sort of bands into `dst`-order.
//!     - W3_side0_tag_side1_seq: 1-pass side-0 node tag + side-1 (`bottom`-order) seq `edges` wiring.
//! Exact 233/233 bit-for-bit `edges[0..m]` parity verified across W0/W1/W2/W3 before timing.

use std::fs;
use std::hint::black_box;
use std::time::Instant;

const BLOCK_MAGIC: u64 = 0x3141_5926_5359;
const END_MAGIC: u64 = 0x1772_4538_5090;
const FLAT_MASK: u32 = (1 << 19) - 1;
const FLAT_ESC: usize = (1 << 13) - 1;
const INLINE: usize = 16;
const LIMIT: usize = 16;
const LONG: u8 = 255;

struct BitReader<'a> { data: &'a [u8], pos: usize, buf: u64, bits: u32 }
impl<'a> BitReader<'a> {
    fn new(data: &'a [u8], bit_pos: usize) -> Self {
        let mut br = Self { data, pos: bit_pos / 8, buf: 0, bits: 0 };
        let skip = (bit_pos % 8) as u32;
        if skip > 0 { br.read(skip); }
        br
    }
    fn refill(&mut self) {
        while self.bits <= 56 && self.pos < self.data.len() {
            self.buf = (self.buf << 8) | self.data[self.pos] as u64;
            self.pos += 1; self.bits += 8;
        }
    }
    fn read(&mut self, n: u32) -> u64 {
        if n == 0 { return 0; }
        if self.bits < n { self.refill(); }
        if self.bits < n {
            let need = n - self.bits;
            let val = if self.bits == 0 { 0 } else { self.buf << need };
            self.bits = 0; self.buf = 0;
            return val & (1u64.checked_shl(n).unwrap_or(0)).wrapping_sub(1);
        }
        self.bits -= n;
        let mask = if n == 64 { !0 } else { (1u64 << n) - 1 };
        (self.buf >> self.bits) & mask
    }
    fn bit_pos(&self) -> usize { self.pos * 8 - self.bits as usize }
}

struct HuffTable { min_len: usize, max_len: usize, base: [u32; 22], limit: [u32; 22], perm: Vec<u16>, fast: Vec<u32> }
impl HuffTable {
    fn from_lengths(lengths: &[u8]) -> Self {
        let (mut min_len, mut max_len) = (25usize, 0usize);
        let mut counts = [0u32; 22];
        for &l in lengths { let lu = l as usize; min_len = min_len.min(lu); max_len = max_len.max(lu); counts[lu] += 1; }
        let (mut base, mut limit) = ([0u32; 22], [0u32; 22]);
        let mut code = 0u32;
        for l in 1..=20 { base[l] = code; limit[l] = code + counts[l]; code = (code + counts[l]) << 1; }
        let mut perm = vec![0u16; lengths.len()];
        let mut off = [0usize; 22]; let mut cur = 0usize;
        for l in min_len..=max_len { off[l] = cur; cur += counts[l] as usize; }
        for (sym, &l) in lengths.iter().enumerate() { let lu = l as usize; perm[off[lu]] = sym as u16; off[lu] += 1; }
        let mut fast = vec![0u32; 1024];
        for l in min_len..=max_len.min(10) {
            let sh = 10 - l;
            for i in 0..counts[l] {
                let c = base[l] + i;
                let sym = perm[(off[l] - counts[l] as usize) + i as usize];
                let e = ((sym as u32) << 8) | (l as u32);
                for slot in &mut fast[(c << sh) as usize..((c + 1) << sh) as usize] { *slot = e; }
            }
        }
        Self { min_len, max_len, base, limit, perm, fast }
    }
    fn decode(&self, br: &mut BitReader) -> u16 {
        if br.bits < 10 { br.refill(); }
        if br.bits >= 10 {
            let e = self.fast[((br.buf >> (br.bits - 10)) & 1023) as usize];
            if e != 0 { br.bits -= e & 0xff; return (e >> 8) as u16; }
        }
        let (mut code, mut idx, mut l) = (0u32, 0usize, 0usize);
        loop {
            l += 1; code = (code << 1) | br.read(1) as u32;
            if l >= self.min_len && code < self.limit[l] { return self.perm[idx + (code - self.base[l]) as usize]; }
            if l <= self.max_len { idx += (self.limit[l] - self.base[l]) as usize; }
        }
    }
}

#[derive(Clone, Copy)]
struct Band {
    a: u8,
    dst: u32,
    span: u32,
    q_off: u32,
    hi: u32, // (code << bits) | (epoch << 16)
    code: u32,
}

struct Block {
    n: usize,
    m: usize,
    ns: usize,
    bits: u32,
    thin: [u32; 256],
    live: Vec<u32>,
    slice_code: Vec<u32>, // sealed word code per (ch, node) slice — exact match to bands even when a node splits across two letters
    flatq16: Vec<u16>,
    flatq32: Vec<u32>,
    flatq_off: [usize; 256],
    f_kept: Vec<u8>,
    _l_kept: Vec<u8>,
    bands_a: Vec<Band>,
    bands_dst: Vec<Band>,
}

fn long_hash(bytes: &[u8]) -> u64 {
    let part = |i: usize| u64::from_le_bytes(bytes[i..i + 8].try_into().unwrap());
    let low = part(0);
    let high = part(bytes.len() - 8);
    let middle = part(bytes.len() / 2 - 4);
    let h = low.wrapping_mul(0xBF58_476D_1CE4_E5B9)
        ^ high.rotate_left(29).wrapping_mul(0x94D0_49BB_1331_11EB)
        ^ middle.wrapping_mul(0xD6E8_FEB8_6659_FD93)
        ^ (bytes.len() as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15);
    h ^ (h >> 30)
}
fn long_slot(s: u32, e: u32) -> [u8; 16] {
    let mut o = [0u8; 16];
    o[0..4].copy_from_slice(&s.to_le_bytes());
    o[4..8].copy_from_slice(&e.to_le_bytes());
    o
}
fn long_word<'a>(slot: &[u8; 16], long: &'a [u8]) -> &'a [u8] {
    let s = u32::from_le_bytes([slot[0], slot[1], slot[2], slot[3]]) as usize;
    let e = u32::from_le_bytes([slot[4], slot[5], slot[6], slot[7]]) as usize;
    &long[s..e]
}

fn load_blocks(path: &str) -> Vec<Block> {
    let data = fs::read(path).expect("read");
    let mut out = Vec::new();
    let mut off = 0usize;
    while off + 10 <= data.len() {
        if &data[off..off + 3] != b"BZh" || !(b'1'..=b'9').contains(&data[off + 3]) { break; }
        let mut br = BitReader::new(&data, (off + 4) * 8);
        loop {
            let magic = br.read(48);
            if magic == END_MAGIC || magic != BLOCK_MAGIC { break; }
            let _ = br.read(32 + 1 + 24);
            let in16 = br.read(16) as u16;
            let mut s2u = Vec::new();
            for i in 0..16 {
                if (in16 & (1 << (15 - i))) != 0 {
                    let sub = br.read(16) as u16;
                    for j in 0..16 { if (sub & (1 << (15 - j))) != 0 { s2u.push((i * 16 + j) as u8); } }
                }
            }
            let alpha = s2u.len() + 2;
            let eob = (alpha - 1) as u16;
            let ng = br.read(3) as usize;
            let ns_sel = br.read(15) as usize;
            let mut gm = [0u8, 1, 2, 3, 4, 5];
            let mut sels = Vec::with_capacity(ns_sel);
            for _ in 0..ns_sel {
                let mut j = 0usize; while br.read(1) == 1 { j += 1; }
                let v = gm[j]; for k in (1..=j).rev() { gm[k] = gm[k - 1]; } gm[0] = v; sels.push(v);
            }
            let mut tbls = Vec::with_capacity(ng);
            for _ in 0..ng {
                let mut curr = br.read(5) as i32;
                let mut lens = vec![0u8; alpha];
                for l in &mut lens {
                    while br.read(1) == 1 { if br.read(1) == 0 { curr += 1; } else { curr -= 1; } }
                    *l = curr as u8;
                }
                tbls.push(HuffTable::from_lengths(&lens));
            }
            let mut mtf = s2u.clone();
            let mut runs: Vec<(u8, u32)> = Vec::new();
            let (mut acc, mut sh, mut si, mut left, mut g) = (0u32, 0u32, 0usize, 0usize, 0u8);
            let push_r = |runs: &mut Vec<(u8, u32)>, c: u8, w: u32| {
                if w == 0 { return; }
                if let Some(last) = runs.last_mut() { if last.0 == c { last.1 += w; return; } }
                runs.push((c, w));
            };
            loop {
                if left == 0 { g = sels[si]; si += 1; left = 50; }
                left -= 1;
                let s = tbls[g as usize].decode(&mut br);
                if s == eob { if acc > 0 { push_r(&mut runs, mtf[0], acc); } break; }
                if s == 0 { acc += 1 << sh; sh += 1; }
                else if s == 1 { acc += 2 << sh; sh += 1; }
                else {
                    if acc > 0 { push_r(&mut runs, mtf[0], acc); acc = 0; sh = 0; }
                    let idx = (s - 1) as usize;
                    let c = mtf[idx];
                    mtf[..=idx].rotate_right(1);
                    push_r(&mut runs, c, 1);
                }
            }
            let n: usize = runs.iter().map(|&(_, w)| w as usize).sum();
            if n < 8192 { continue; }
            let mut counts = [0usize; 256];
            let mut thin = [0u32; 256];
            let mut seen = [0usize; 256];
            let mut strips: Vec<(u8, usize, usize, usize)> = Vec::new();
            let mut pos = 0usize;
            for &(c, w) in &runs {
                let wu = w as usize;
                counts[c as usize] += wu;
                if wu > LIMIT { strips.push((c, pos, seen[c as usize], wu)); }
                else { thin[c as usize] += w; }
                seen[c as usize] += wu;
                pos += wu;
            }
            let mut base = [0usize; 256]; let mut ba = 0usize;
            for c in 0..256 { base[c] = ba; ba += counts[c]; }
            for s in &mut strips { s.2 += base[s.0 as usize]; }
            let m: usize = thin.iter().map(|&x| x as usize).sum();
            let bits = (usize::BITS - (m - 1).leading_zeros()).max(1);

            let mut flatq_off = [0usize; 256]; let mut cur = [0usize; 256]; let mut fq = 0usize;
            for c in 0..256 { flatq_off[c] = fq; cur[c] = fq; fq += thin[c] as usize; }
            let mut flatq16 = vec![0u16; fq + 32];
            let mut flatq32 = vec![0u32; fq + 32];
            let mut l_kept = Vec::with_capacity(m);
            let mut r = 0usize;
            for &(c, w) in &runs {
                let wu = w as usize;
                if wu <= LIMIT {
                    let cp = cur[c as usize];
                    for d in 0..wu {
                        flatq16[cp + d] = (r + d) as u16;
                        flatq32[cp + d] = (r + d) as u32;
                        l_kept.push(c);
                    }
                    cur[c as usize] = cp + wu;
                    r += wu;
                }
            }
            assert_eq!(r, m);
            let mut f_kept = l_kept.clone();
            f_kept.sort_unstable();

            let ns = strips.len();
            let mut a = vec![0u32; (3 * ns + 8) * 4];
            let mut nodes = 1u32;
            let mk = |a: &mut [u32], nodes: &mut u32, w: u32, word: u32| -> u32 {
                let id = *nodes; *nodes += 1; let at = id as usize * 4;
                a[at] = 0; a[at + 1] = 0; a[at + 2] = w; a[at + 3] = word; id
            };
            let set_n = |a: &mut [u32], id: u32, side: usize, v: u32| { let p = id as usize * 4 + side; a[p] = (a[p] & 0xFFFF) | (v << 16); };
            let set_p = |a: &mut [u32], id: u32, side: usize, v: u32| { let p = id as usize * 4 + side; a[p] = (a[p] & !0xFFFF) | v; };
            let append = |a: &mut [u32], list: &mut (u32, u32), id: u32, side: usize| {
                if list.1 == 0 { list.0 = id; } else { set_n(a, list.1, side, id); set_p(a, id, side, list.1); }
                list.1 = id;
            };
            for &(c, _f, _t, w) in &strips { mk(&mut a, &mut nodes, w as u32, (1u32 << 19) | c as u32); }
            let (mut o0, mut o1, mut t0, mut t1) = ((0, 0), (0, 0), (0, 0), (0, 0));
            let mut x = 0usize;
            for (idx, &(_c, frm, _t, w)) in strips.iter().enumerate() {
                let sid = (idx + 1) as u32;
                if x < frm { let gid = mk(&mut a, &mut nodes, (frm - x) as u32, 0); append(&mut a, &mut o0, gid, 0); append(&mut a, &mut t1, gid, 1); }
                append(&mut a, &mut o0, sid, 0); x = frm + w;
            }
            if x < n { let gid = mk(&mut a, &mut nodes, (n - x) as u32, 0); append(&mut a, &mut o0, gid, 0); append(&mut a, &mut t1, gid, 1); }
            let mut ord: Vec<usize> = (0..ns).collect();
            ord.sort_by_key(|&i| strips[i].2);
            let mut x = 0usize;
            for idx in ord {
                let sid = (idx + 1) as u32; let (to, w) = (strips[idx].2, strips[idx].3);
                if x < to { let gid = mk(&mut a, &mut nodes, (to - x) as u32, 0); append(&mut a, &mut o1, gid, 1); append(&mut a, &mut t0, gid, 0); }
                append(&mut a, &mut o1, sid, 1); x = to + w;
            }
            if x < n { let gid = mk(&mut a, &mut nodes, (n - x) as u32, 0); append(&mut a, &mut o1, gid, 1); append(&mut a, &mut t0, gid, 0); }
            let join = |a: &mut [u32], t: (u32, u32), o: (u32, u32), side: usize| {
                let (h, tl) = if t.0 == 0 { o } else if o.0 == 0 { t } else { set_n(a, t.1, side, o.0); set_p(a, o.0, side, t.1); (t.0, o.1) };
                set_n(a, 0, side, h); set_p(a, 0, side, tl);
            };
            join(&mut a, t0, o0, 0); join(&mut a, t1, o1, 1);
            a.truncate(nodes as usize * 4);
            let mut tape = vec![0u8; 512 * 1024];
            for c in 0..256 { tape[c] = c as u8; }
            let mut stop = 256usize;
            let mut left_n = n as u32;
            let get_n = |a: &[u32], id: u32, s: usize| -> u32 { a[id as usize * 4 + s] >> 16 };
            let get_p = |a: &[u32], id: u32, s: usize| -> u32 { a[id as usize * 4 + s] & 0xFFFF };
            let mut x = get_p(&a, 0, 0); let mut y = get_p(&a, 0, 1);
            while left_n != 0 {
                let aw = a[x as usize * 4 + 2]; let bw = a[y as usize * 4 + 2];
                left_n -= aw.min(bw);
                let wx = a[x as usize * 4 + 3]; let wy = a[y as usize * 4 + 3];
                let nw = if wx == 0 { wy } else if wy == 0 { wx } else {
                    let (mut lx, pa) = ((wx >> 19) as usize, (wx & FLAT_MASK) as usize);
                    if lx >= FLAT_ESC { lx = u32::from_le_bytes(tape[pa - 4..pa].try_into().unwrap()) as usize; }
                    let (mut ly, pb) = ((wy >> 19) as usize, (wy & FLAT_MASK) as usize);
                    if ly >= FLAT_ESC { ly = u32::from_le_bytes(tape[pb - 4..pb].try_into().unwrap()) as usize; }
                    let tl = lx + ly;
                    let pfx = if tl >= FLAT_ESC { 4 } else { 0 };
                    let p = stop + pfx;
                    if p + tl + 32 > tape.len() { tape.resize(tape.len() * 2, 0); }
                    if pfx != 0 { tape[p - 4..p].copy_from_slice(&(tl as u32).to_le_bytes()); }
                    tape.copy_within(pa..pa + lx, p);
                    tape.copy_within(pb..pb + ly, p + lx);
                    stop = p + tl;
                    ((tl.min(FLAT_ESC) as u32) << 19) | (p as u32)
                };
                if aw < bw {
                    let px = get_p(&a, x, 0); set_n(&mut a, px, 0, 0);
                    let ny = get_n(&a, y, 0);
                    set_p(&mut a, x, 0, y); set_n(&mut a, x, 0, ny); set_n(&mut a, y, 0, x);
                    if ny != 0 { set_p(&mut a, ny, 0, x); }
                    a[y as usize * 4 + 2] = bw - aw; a[x as usize * 4 + 3] = nw;
                    if ny != 0 { x = px; }
                } else if aw > bw {
                    let py = get_p(&a, y, 1); set_n(&mut a, py, 1, 0);
                    let nx = get_n(&a, x, 1);
                    set_p(&mut a, y, 1, x); set_n(&mut a, y, 1, nx); set_n(&mut a, x, 1, y);
                    if nx != 0 { set_p(&mut a, nx, 1, y); }
                    a[x as usize * 4 + 2] = aw - bw; a[y as usize * 4 + 3] = nw;
                    if nx != 0 { y = py; }
                } else {
                    let px = get_p(&a, x, 0); set_n(&mut a, px, 0, 0);
                    let (py0, ny0) = (get_p(&a, y, 0), get_n(&a, y, 0));
                    set_p(&mut a, x, 0, py0); set_n(&mut a, x, 0, ny0); set_n(&mut a, py0, 0, x);
                    if ny0 != 0 { set_p(&mut a, ny0, 0, x); }
                    let py1 = get_p(&a, y, 1); set_n(&mut a, py1, 1, 0);
                    a[x as usize * 4 + 3] = nw;
                    if ny0 != 0 { x = px; }
                    y = py1;
                }
            }
            tape.truncate(stop + 32);
            let mut id = get_n(&a, 0, 1);
            let mut lo = 0u32;
            while id != 0 {
                let next = get_n(&a, id, 1);
                a[id as usize * 4 + 1] = lo;
                lo += a[id as usize * 4 + 2];
                id = next;
            }
            assert_eq!(lo as usize, m);

            // Seal bands (splitting at 65536-rank epoch boundaries inside flatq so each sub-band has constant `hi`)
            let mut lt = [0u32; 1024];
            let mut inline16 = vec![[0u8; 16]; 256];
            for b in 0..256 { inline16[b][0] = b as u8; }
            let mut lens = vec![1u8; 256];
            let mut spelling = Vec::new();
            let mut bands_a = Vec::new();
            let mut slice_code = Vec::new();

            let mut id = get_n(&a, 0, 0);
            let mut in_node = 0u32;
            let mut k = 0u32;
            for ch in 0..256usize {
                let end = k + thin[ch];
                let mut q_idx = flatq_off[ch];
                while k < end {
                    let nw = a[id as usize * 4 + 2];
                    let wd = a[id as usize * 4 + 3];
                    let w = (end - k).min(nw - in_node);
                    let dst = a[id as usize * 4 + 1] + in_node;
                    let code = if wd == 0 {
                        ch as u32
                    } else {
                        let pa = (wd & FLAT_MASK) as usize;
                        let mut wlen = (wd >> 19) as usize;
                        if wlen >= FLAT_ESC { wlen = u32::from_le_bytes(tape[pa - 4..pa].try_into().unwrap()) as usize; }
                        if wlen < INLINE {
                            let mut arr: [u8; 16] = tape[pa..pa + 16].try_into().unwrap();
                            arr[wlen] = ch as u8;
                            let c = lens.len() as u32;
                            inline16.push(arr); lens.push((wlen + 1) as u8); c
                        } else {
                            let start = spelling.len();
                            spelling.extend_from_slice(&tape[pa..pa + wlen]);
                            spelling.push(ch as u8);
                            let bytes = &spelling[start..];
                            let idx = long_hash(bytes) as usize & 1023;
                            let old = lt[idx] as usize;
                            if old != 0 && lens[old] == LONG && long_word(&inline16[old], &spelling) == bytes {
                                spelling.truncate(start); old as u32
                            } else {
                                let c = lens.len() as u32;
                                inline16.push(long_slot(start as u32, spelling.len() as u32));
                                lens.push(LONG); lt[idx] = c; c
                            }
                        }
                    };
                    slice_code.push(code);
                    // Split only if flatq32 epoch changes inside `[q_idx..q_idx+w]`
                    let mut rem = w;
                    let mut sub_off = 0u32;
                    while rem > 0 {
                        let r0 = flatq32[q_idx + sub_off as usize];
                        let ep = r0 >> 16;
                        let mut run = 1u32;
                        while run < rem && (flatq32[q_idx + (sub_off + run) as usize] >> 16) == ep {
                            run += 1;
                        }
                        bands_a.push(Band {
                            a: ch as u8,
                            dst: dst + sub_off,
                            span: run,
                            q_off: (q_idx + sub_off as usize) as u32,
                            hi: (code << bits) | (ep << 16),
                            code,
                        });
                        sub_off += run;
                        rem -= run;
                    }
                    q_idx += w as usize;
                    in_node += w;
                    k += w;
                    if in_node == nw { id = get_n(&a, id, 0); in_node = 0; }
                }
            }
            let mut bands_dst = bands_a.clone();
            bands_dst.sort_unstable_by_key(|b| b.dst);
            out.push(Block { n, m, ns, bits, thin, live: a, slice_code, flatq16, flatq32, flatq_off, f_kept, _l_kept: l_kept, bands_a, bands_dst });
        }
        let end_bit = br.bit_pos() + 32;
        off = (end_bit + 7) / 8;
        while off + 4 <= data.len() && &data[off..off + 3] != b"BZh" { off += 1; }
    }
    out
}

#[repr(align(32))]
struct WireMask8([[i32; 8]; 9]);
static WIRE_MASK8: WireMask8 = WireMask8([
    [0, 0, 0, 0, 0, 0, 0, 0],
    [-1, 0, 0, 0, 0, 0, 0, 0],
    [-1, -1, 0, 0, 0, 0, 0, 0],
    [-1, -1, -1, 0, 0, 0, 0, 0],
    [-1, -1, -1, -1, 0, 0, 0, 0],
    [-1, -1, -1, -1, -1, 0, 0, 0],
    [-1, -1, -1, -1, -1, -1, 0, 0],
    [-1, -1, -1, -1, -1, -1, -1, 0],
    [-1, -1, -1, -1, -1, -1, -1, -1],
]);

#[target_feature(enable = "avx2")]
#[inline]
unsafe fn wire_contig_avx2(edges: &mut [u32], cur: &[u16], dst: usize, span: usize, hi: u32) {
    use std::arch::x86_64::*;
    let edges_len = edges.len();
    let hi_v = _mm256_set1_epi32(hi as i32);
    let src_ptr = cur.as_ptr();
    let dst_ptr = edges.as_mut_ptr().add(dst);
    if span <= 16 {
        if cur.len() >= 16 && dst + 16 <= edges_len {
            let s0 = _mm_loadu_si128(src_ptr as *const __m128i);
            let s1 = _mm_loadu_si128(src_ptr.add(8) as *const __m128i);
            let v0 = _mm256_or_si256(_mm256_cvtepu16_epi32(s0), hi_v);
            let v1 = _mm256_or_si256(_mm256_cvtepu16_epi32(s1), hi_v);
            let m0 = _mm256_loadu_si256(WIRE_MASK8.0.as_ptr().add(span.min(8)) as *const __m256i);
            let m1 = _mm256_loadu_si256(WIRE_MASK8.0.as_ptr().add(span.saturating_sub(8)) as *const __m256i);
            let dp = dst_ptr as *mut i32;
            _mm256_maskstore_epi32(dp, m0, v0);
            _mm256_maskstore_epi32(dp.add(8), m1, v1);
        } else if span >= 8 {
            let s0 = _mm_loadu_si128(src_ptr as *const __m128i);
            let s1 = _mm_loadu_si128(src_ptr.add(span - 8) as *const __m128i);
            _mm256_storeu_si256(dst_ptr as *mut __m256i, _mm256_or_si256(_mm256_cvtepu16_epi32(s0), hi_v));
            _mm256_storeu_si256(dst_ptr.add(span - 8) as *mut __m256i, _mm256_or_si256(_mm256_cvtepu16_epi32(s1), hi_v));
        } else if cur.len() >= 8 && dst + 8 <= edges_len {
            let s = _mm_loadu_si128(src_ptr as *const __m128i);
            let v = _mm256_or_si256(_mm256_cvtepu16_epi32(s), hi_v);
            let m = _mm256_loadu_si256(WIRE_MASK8.0.as_ptr().add(span) as *const __m256i);
            _mm256_maskstore_epi32(dst_ptr as *mut i32, m, v);
        } else {
            for j in 0..span { *dst_ptr.add(j) = hi | (*src_ptr.add(j) as u32); }
        }
    } else {
        let mut i = 0usize;
        let limit = span - 16;
        while i <= limit {
            let s0 = _mm_loadu_si128(src_ptr.add(i) as *const __m128i);
            let s1 = _mm_loadu_si128(src_ptr.add(i + 8) as *const __m128i);
            _mm256_storeu_si256(dst_ptr.add(i) as *mut __m256i, _mm256_or_si256(_mm256_cvtepu16_epi32(s0), hi_v));
            _mm256_storeu_si256(dst_ptr.add(i + 8) as *mut __m256i, _mm256_or_si256(_mm256_cvtepu16_epi32(s1), hi_v));
            i += 16;
        }
        let s0 = _mm_loadu_si128(src_ptr.add(span - 16) as *const __m128i);
        let s1 = _mm_loadu_si128(src_ptr.add(span - 8) as *const __m128i);
        _mm256_storeu_si256(dst_ptr.add(span - 16) as *mut __m256i, _mm256_or_si256(_mm256_cvtepu16_epi32(s0), hi_v));
        _mm256_storeu_si256(dst_ptr.add(span - 8) as *mut __m256i, _mm256_or_si256(_mm256_cvtepu16_epi32(s1), hi_v));
    }
}

#[target_feature(enable = "avx2")]
#[inline(never)]
unsafe fn w0_a_order(b: &Block, edges: &mut [u32]) {
    for bd in &b.bands_a {
        wire_contig_avx2(edges, &b.flatq16[bd.q_off as usize..], bd.dst as usize, bd.span as usize, bd.hi);
    }
}

#[target_feature(enable = "avx2")]
#[inline(never)]
unsafe fn w1_dst_free(b: &Block, edges: &mut [u32]) {
    for bd in &b.bands_dst {
        wire_contig_avx2(edges, &b.flatq16[bd.q_off as usize..], bd.dst as usize, bd.span as usize, bd.hi);
    }
}

// W2: Pay an exact 2-pass radix/counting sort (256 buckets on dst >> 10 or 1024 buckets on dst >> 10)
// to order bands_a into ascending dst order before wiring. Note: Open's side-0 bands can overlap
// arbitrary cache lines, so sorting by dst >> 10 (1 KiB buckets) + insertion sort within bucket.
#[target_feature(enable = "avx2")]
#[inline(never)]
unsafe fn w2_dst_paid_sort(b: &Block, edges: &mut [u32], scratch: &mut Vec<Band>, cnt: &mut Vec<u32>, cur: &mut Vec<u32>) {
    let nb = b.bands_a.len();
    let shift = 8u32;
    let buckets = (b.m >> shift) + 1;
    cnt.clear(); cnt.resize(buckets, 0);
    for bd in &b.bands_a { cnt[(bd.dst >> shift) as usize] += 1; }
    cur.clear(); cur.resize(buckets, 0);
    let mut sum = 0u32;
    for i in 0..buckets { cur[i] = sum; sum += cnt[i]; }
    let starts = cur.clone();
    scratch.clear(); scratch.resize(nb, b.bands_a[0]);
    for &bd in &b.bands_a {
        let bk = (bd.dst >> shift) as usize;
        let idx = cur[bk] as usize;
        cur[bk] += 1;
        scratch[idx] = bd;
    }
    // Insertion sort within each small bucket (usually 1-4 entries)
    for i in 0..buckets {
        let lo = starts[i] as usize;
        let hi = cur[i] as usize;
        for j in (lo + 1)..hi {
            let key = scratch[j];
            let mut p = j;
            while p > lo && scratch[p - 1].dst > key.dst {
                scratch[p] = scratch[p - 1];
                p -= 1;
            }
            scratch[p] = key;
        }
    }
    for bd in scratch.iter() {
        wire_contig_avx2(edges, &b.flatq16[bd.q_off as usize..], bd.dst as usize, bd.span as usize, bd.hi);
    }
}

// W3: 1-pass side-0 tag (`head[node]` -> linked list of `(q_off, span, hi)` sub-bands) + side-1 bottom-order seq wire.
#[derive(Clone, Copy)]
struct TagEntry { q_off: u32, span: u32, hi: u32, next: u32 }

#[target_feature(enable = "avx2")]
#[inline(never)]
unsafe fn w3_side0_tag_side1_seq(
    b: &Block,
    edges: &mut [u32],
    head: &mut Vec<u32>,
    tail: &mut Vec<u32>,
    entries: &mut Vec<TagEntry>,
) {
    let nodes = b.live.len() / 4;
    head.clear(); head.resize(nodes, u32::MAX);
    tail.clear(); tail.resize(nodes, u32::MAX);
    entries.clear();
    let get_n = |id: u32, s: usize| -> u32 { b.live[id as usize * 4 + s] >> 16 };
    let mut id = get_n(0, 0);
    let mut in_node = 0u32;
    let mut k = 0u32;
    let mut si = 0usize;
    for ch in 0..256usize {
        let end = k + b.thin[ch];
        let mut q_idx = b.flatq_off[ch];
        while k < end {
            let nw = b.live[id as usize * 4 + 2];
            let w = (end - k).min(nw - in_node);
            let code = b.slice_code[si];
            si += 1;
            let mut rem = w;
            let mut sub_off = 0u32;
            while rem > 0 {
                let r0 = b.flatq32[q_idx + sub_off as usize];
                let ep = r0 >> 16;
                let mut run = 1u32;
                while run < rem && (b.flatq32[q_idx + (sub_off + run) as usize] >> 16) == ep {
                    run += 1;
                }
                let idx = entries.len() as u32;
                entries.push(TagEntry {
                    q_off: (q_idx + sub_off as usize) as u32,
                    span: run,
                    hi: (code << b.bits) | (ep << 16),
                    next: u32::MAX,
                });
                let ni = id as usize;
                if head[ni] == u32::MAX { head[ni] = idx; }
                else { entries[tail[ni] as usize].next = idx; }
                tail[ni] = idx;
                sub_off += run;
                rem -= run;
            }
            q_idx += w as usize;
            in_node += w;
            k += w;
            if in_node == nw { id = get_n(id, 0); in_node = 0; }
        }
    }
    // Side-1 bottom order: strictly ascending `dst` 0 -> m!
    let mut id1 = get_n(0, 1);
    let mut dst = 0usize;
    while id1 != 0 {
        let mut e = head[id1 as usize];
        while e != u32::MAX {
            let te = entries[e as usize];
            wire_contig_avx2(edges, &b.flatq16[te.q_off as usize..], dst, te.span as usize, te.hi);
            dst += te.span as usize;
            e = te.next;
        }
        id1 = get_n(id1, 1);
    }
    debug_assert_eq!(dst, b.m);
}

fn main() {
    let blocks = load_blocks("target/corpora/wikidata.bz2");
    assert_eq!(blocks.len(), 233);

    // ===== PART 1: Exact Psi_m Descent & Bucket-Boundary Decomposition =====
    let mut total_m = 0u64;
    let mut total_psi_pieces = 0u64;
    let mut total_des = 0u64;
    let mut f_bounds = 0u64;
    let mut des_at_f = 0u64;
    let mut des_in_f_band_bnd = 0u64;
    let mut des_in_f_in_band = 0u64;
    let mut des_at_band_a = 0u64;
    let mut des_same_band_a = 0u64;
    let mut total_band_bnds = 0u64;
    let mut total_band_a_bnds = 0u64;

    // ===== PART 2: Order & Cache-Line Accounting =====
    let mut span_hist = [0u64; 6]; // 1, 2..=4, 5..=8, 9..=16, 17..=64, >64
    let mut span_rows = [0u64; 6];
    let mut a_same_contig = 0u64;
    let mut a_same_fwd_gap = 0u64;
    let mut a_same_bwd = 0u64;
    let mut dst_a_switches = 0u64;
    let mut dst_same_a_contig_q = 0u64;
    let mut dst_same_a_jump_q = 0u64;
    let mut a_cl_touches = 0u64;
    let mut a_cl_unique = 0u64;
    let mut dst_cl_touches = 0u64;
    let mut dst_cl_unique = 0u64;
    let mut total_bands = 0u64;

    for (bi, b) in blocks.iter().enumerate() {
        let m = b.m;
        total_m += m as u64;
        total_bands += b.bands_a.len() as u64;
        let mut psi = vec![0u32; m];
        let mut bid = vec![0u32; m];
        let mut ba = vec![0u8; m];
        for (i, bd) in b.bands_a.iter().enumerate() {
            let d = bd.dst as usize;
            let sp = bd.span as usize;
            let qo = bd.q_off as usize;
            for j in 0..sp {
                psi[d + j] = b.flatq32[qo + j];
                bid[d + j] = i as u32;
                ba[d + j] = bd.a;
            }
            let bucket = match sp {
                1 => 0, 2..=4 => 1, 5..=8 => 2, 9..=16 => 3, 17..=64 => 4, _ => 5,
            };
            span_hist[bucket] += 1;
            span_rows[bucket] += sp as u64;
        }
        let mut pieces = 1u64;
        for r in 0..m - 1 {
            if psi[r + 1] != psi[r] + 1 { pieces += 1; }
            let f_chg = b.f_kept[r] != b.f_kept[r + 1];
            let b_chg = bid[r] != bid[r + 1];
            let ba_chg = ba[r] != ba[r + 1];
            if f_chg { f_bounds += 1; }
            if b_chg { total_band_bnds += 1; }
            if ba_chg { total_band_a_bnds += 1; }
            if psi[r + 1] < psi[r] {
                total_des += 1;
                if f_chg { des_at_f += 1; }
                else if b_chg { des_in_f_band_bnd += 1; }
                else { des_in_f_in_band += 1; }
                if ba_chg { des_at_band_a += 1; }
                else { des_same_band_a += 1; }
            }
        }
        total_psi_pieces += pieces;

        // `a`-order band transitions + 64B edges cache-line touches (16 u32s per CL)
        let ncl = (m + 15) / 16;
        let mut seen_cl = vec![false; ncl];
        let mut prev_cl = usize::MAX;
        for i in 0..b.bands_a.len() {
            let bd = b.bands_a[i];
            if i > 0 {
                let pb = b.bands_a[i - 1];
                if pb.a == bd.a {
                    if bd.dst == pb.dst + pb.span { a_same_contig += 1; }
                    else if bd.dst > pb.dst + pb.span { a_same_fwd_gap += 1; }
                    else { a_same_bwd += 1; }
                }
            }
            let c0 = (bd.dst as usize) / 16;
            let c1 = (bd.dst as usize + bd.span as usize - 1) / 16;
            for c in c0..=c1 {
                if c != prev_cl { a_cl_touches += 1; prev_cl = c; }
                if !seen_cl[c] { seen_cl[c] = true; a_cl_unique += 1; }
            }
        }
        seen_cl.fill(false);
        prev_cl = usize::MAX;
        for i in 0..b.bands_dst.len() {
            let bd = b.bands_dst[i];
            if i > 0 {
                let pb = b.bands_dst[i - 1];
                if pb.a != bd.a { dst_a_switches += 1; }
                else if bd.q_off == pb.q_off + pb.span { dst_same_a_contig_q += 1; }
                else { dst_same_a_jump_q += 1; }
            }
            let c0 = (bd.dst as usize) / 16;
            let c1 = (bd.dst as usize + bd.span as usize - 1) / 16;
            for c in c0..=c1 {
                if c != prev_cl { dst_cl_touches += 1; prev_cl = c; }
                if !seen_cl[c] { seen_cl[c] = true; dst_cl_unique += 1; }
            }
        }

        if bi == 0 {
            println!("=== PART 2: BLOCK 0 TRACE (n={}, m={}, ns={}, sub_bands={}) ===", b.n, b.m, b.ns, b.bands_a.len());
            println!("  First 20 bands in `a`-order (a, dst, span, q_off, code, dst_jump):");
            for i in 0..20.min(b.bands_a.len()) {
                let bd = b.bands_a[i];
                let jmp = if i == 0 { 0i64 } else { bd.dst as i64 - (b.bands_a[i - 1].dst + b.bands_a[i - 1].span) as i64 };
                println!("    [{:2}] a={:3} ({:?}) dst={:6} span={:4} q_off={:6} code={:4} dst_jump={:+}",
                    i, bd.a, bd.a as char, bd.dst, bd.span, bd.q_off, bd.code, jmp);
            }
            println!("  First 20 bands in `dst`-order (dst, span, a, q_off, code, q_jump):");
            for i in 0..20.min(b.bands_dst.len()) {
                let bd = b.bands_dst[i];
                let qj = if i == 0 || b.bands_dst[i - 1].a != bd.a { 0i64 } else { bd.q_off as i64 - (b.bands_dst[i - 1].q_off + b.bands_dst[i - 1].span) as i64 };
                println!("    [{:2}] dst={:6} span={:4} a={:3} ({:?}) q_off={:6} code={:4} q_jump={:+}",
                    i, bd.dst, bd.span, bd.a, bd.a as char, bd.q_off, bd.code, qj);
            }
        }
    }

    println!("\n=== PART 1: EXACT Psi_m DESCENT & BUCKET-BOUNDARY DECOMPOSITION (233 Open blocks) ===");
    println!("  m={}  psi_m_pieces={} ({:.2} rows/piece)  total_sub_bands={}", total_m, total_psi_pieces, total_m as f64 / total_psi_pieces as f64, total_bands);
    println!("  des(Psi_m)={} ({:.3}% of m, mean rising stretch {:.2} rows)", total_des, 100.0 * total_des as f64 / total_m as f64, total_m as f64 / (total_des + 233) as f64);
    println!("  F_kept bucket boundaries: {}  (des AT F_kept bnd: {} = {:.2}% of des)", f_bounds, des_at_f, 100.0 * des_at_f as f64 / total_des as f64);
    println!("  Inside same F_kept bucket: des AT band bnd: {} ({:.2}% of des) | des INSIDE band: {}", des_in_f_band_bnd, 100.0 * des_in_f_band_bnd as f64 / total_des as f64, des_in_f_in_band);
    println!("  Band boundaries: {} | band_a boundaries: {}", total_band_bnds, total_band_a_bnds);
    println!("  des AT band_a bnd: {} ({:.2}% of des) | des SAME band_a (diff band): {} ({:.2}% of des)",
        des_at_band_a, 100.0 * des_at_band_a as f64 / total_des as f64,
        des_same_band_a, 100.0 * des_same_band_a as f64 / total_des as f64);

    println!("\n=== PART 2: 233-BLOCK WIRING ORDER & CACHE-LINE ACCOUNTING ===");
    let labels = ["1", "2..=4", "5..=8", "9..=16", "17..=64", ">64"];
    for i in 0..6 {
        println!("  span {:7}: {:8} bands ({:5.2}%)  {:10} rows ({:5.2}%)",
            labels[i], span_hist[i], 100.0 * span_hist[i] as f64 / total_bands as f64,
            span_rows[i], 100.0 * span_rows[i] as f64 / total_m as f64);
    }
    let a_same_tot = a_same_contig + a_same_fwd_gap + a_same_bwd;
    println!("  `a`-order same-`a` band transitions ({}): contig={} ({:.2}%), fwd_gap={} ({:.2}%), bwd={} ({:.2}%)",
        a_same_tot, a_same_contig, 100.0 * a_same_contig as f64 / a_same_tot as f64,
        a_same_fwd_gap, 100.0 * a_same_fwd_gap as f64 / a_same_tot as f64,
        a_same_bwd, 100.0 * a_same_bwd as f64 / a_same_tot as f64);
    println!("  `dst`-order transitions: a_switches={} ({:.2}% of bands), same-a contig_q={}, same-a jump_q={}",
        dst_a_switches, 100.0 * dst_a_switches as f64 / total_bands as f64, dst_same_a_contig_q, dst_same_a_jump_q);
    println!("  64B `edges` CL touches: a-order={} (unique={}, {:.3}x retouch) | dst-order={} (unique={}, {:.3}x)",
        a_cl_touches, a_cl_unique, a_cl_touches as f64 / a_cl_unique as f64,
        dst_cl_touches, dst_cl_unique, dst_cl_touches as f64 / dst_cl_unique as f64);

    // ===== PART 3: Micro-Kernel Timing (W0..W3, exact 233/233 parity first) =====
    let max_m = blocks.iter().map(|b| b.m).max().unwrap();
    let mut e_ref = vec![0u32; max_m + 32];
    let mut e_tst = vec![0u32; max_m + 32];
    let mut sb = Vec::new();
    let mut cnt = Vec::new();
    let mut cur = Vec::new();
    let mut head = Vec::new();
    let mut tail = Vec::new();
    let mut entries = Vec::new();

    for (bi, b) in blocks.iter().enumerate() {
        unsafe { w0_a_order(b, &mut e_ref[..b.m]); }
        unsafe { w1_dst_free(b, &mut e_tst[..b.m]); }
        assert_eq!(&e_tst[..b.m], &e_ref[..b.m], "W1 mismatch blk {bi}");
        unsafe { w2_dst_paid_sort(b, &mut e_tst[..b.m], &mut sb, &mut cnt, &mut cur); }
        assert_eq!(&e_tst[..b.m], &e_ref[..b.m], "W2 mismatch blk {bi}");
        unsafe { w3_side0_tag_side1_seq(b, &mut e_tst[..b.m], &mut head, &mut tail, &mut entries); }
        assert_eq!(&e_tst[..b.m], &e_ref[..b.m], "W3 mismatch blk {bi}");
    }
    println!("\n=== PART 3: PARITY OK 233/233 x 4 arms (W0, W1, W2, W3) ===");

    let rounds = 15;
    let mut times: [Vec<f64>; 4] = Default::default();
    for r in 0..rounds {
        for off in 0..4 {
            let arm = (r + off) % 4;
            let t0 = Instant::now();
            let mut acc = 0u32;
            for b in &blocks {
                let sl = &mut e_tst[..b.m];
                match arm {
                    0 => unsafe { w0_a_order(black_box(b), sl); },
                    1 => unsafe { w1_dst_free(black_box(b), sl); },
                    2 => unsafe { w2_dst_paid_sort(black_box(b), sl, &mut sb, &mut cnt, &mut cur); },
                    _ => unsafe { w3_side0_tag_side1_seq(black_box(b), sl, &mut head, &mut tail, &mut entries); },
                }
                acc ^= sl[0] ^ sl[b.m - 1];
            }
            black_box(acc);
            times[arm].push(t0.elapsed().as_secs_f64() * 1000.0);
        }
    }
    for v in &mut times { v.sort_by(|x, y| x.total_cmp(y)); }
    let names = ["W0_a_order", "W1_dst_free", "W2_dst_paid_sort", "W3_s0tag_s1seq"];
    let base = times[0][rounds / 2];
    for i in 0..4 {
        let med = times[i][rounds / 2];
        println!("  {:18} | {:6.2} ms | {:.3}x vs W0 ({:+.2} ms) | {:.3} ns/row",
            names[i], med, med / base, med - base, med * 1e6 / total_m as f64);
    }
}
