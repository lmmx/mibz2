//! Isolated micro-kernel for Family F2 (Direct-to-Page const-BITS Chase + G5 Evacuation Cost):
//!   - F0_batch12:      Production #3772 run_out_u16_const_bits<BITS, 12> (batch[12][32] + copy)
//!   - F2_direct12:     Direct-to-page 12-lane const-BITS (no batch[12][32] stack buffer or copy)
//!   - F2_direct10:     Direct-to-page 10-lane const-BITS
//!   - F2_direct8:      Direct-to-page 8-lane const-BITS
//!   - F2_direct12_flat: Direct-to-page 12-lane into dedicated flat u16 page pool (no evac needed)
//!   - evac_30pct:      Standalone cost of evacuate_to_edges_u16 (30.6% of codes copied/block)
//!
//! Exact 233/233 Open Wikidata (path, tour_codes) parity verified before timing.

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

#[allow(dead_code)]
#[derive(Clone, Copy)]
struct Band {
    a: u8,
    dst: u32,
    span: u32,
    q_off: u32,
    hi: u32, // (code << bits) | (epoch << 16)
    code: u32,
}

#[allow(dead_code)]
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


const N: usize = 96;
const QUANTUM: usize = 32;
const PAGE_CODES: usize = 256;
const U16_PAGE_BYTES: usize = PAGE_CODES * 2;
const NONE_PAGE: u16 = u16::MAX;

#[inline(always)]
fn page_start(n: usize, page_id: u16, page_bytes: usize) -> usize {
    n - (usize::from(page_id) + 1) * page_bytes
}

#[inline(always)]
fn write_u16_quantum32_fast(dst: &mut [u8; 64], src: &[u16; QUANTUM]) {
    unsafe { std::ptr::copy_nonoverlapping(src.as_ptr() as *const u8, dst.as_mut_ptr(), 64); }
}

fn trace_cycle(follower: &[usize; N]) -> Option<[usize; N]> {
    let mut path = [0usize; N];
    let mut visited = [false; N];
    let mut part = 0usize;
    for x in &mut path {
        if *visited.get(part)? { return None; }
        visited[part] = true;
        *x = part;
        part = follower[part];
    }
    (part == 0).then_some(path)
}

struct ChaseBlock {
    n: usize,
    m: usize,
    bits: u32,
    stop: u32,
    root: u32,
    edges: Vec<u32>,
}

struct TourScratch {
    next_page: Vec<u16>,
    out: Vec<u8>,
    flat_u16: Vec<u16>,
    evac_dst: Vec<u8>,
    seg_head: [u16; N],
    seg_tail: [u16; N],
    seg_tail_len: [u16; N],
}

impl TourScratch {
    fn new(max_n: usize, max_pages: usize) -> Self {
        Self {
            next_page: Vec::with_capacity(max_pages + 16),
            out: vec![0u8; max_n + 64],
            flat_u16: vec![0u16; (max_pages + 16) * PAGE_CODES],
            evac_dst: vec![0u8; max_pages * U16_PAGE_BYTES],
            seg_head: [NONE_PAGE; N],
            seg_tail: [NONE_PAGE; N],
            seg_tail_len: [0u16; N],
        }
    }
}

#[inline(never)]
unsafe fn run_f0_batch<const BITS: u32, const L: usize>(
    links: &mut [u32],
    root: u32,
    stop: u32,
    n: usize,
    max_pages: usize,
    sc: &mut TourScratch,
) -> ([usize; N], usize) {
    let m = links.len();
    let at: [usize; N] = std::array::from_fn(|i| (root as usize + i * m / N) % m);
    let initial: [u32; N] = std::array::from_fn(|i| {
        let a = at[i];
        std::mem::replace(&mut links[a], (stop << BITS) | a as u32)
    });
    let mask: u32 = (1u32 << BITS) - 1;
    let links_ptr = links.as_ptr();
    sc.next_page.clear();
    sc.seg_head = [NONE_PAGE; N];
    sc.seg_tail = [NONE_PAGE; N];
    sc.seg_tail_len = [0u16; N];

    let mut follower = [N; N];
    let mut owner: [usize; L] = std::array::from_fn(|k| k);
    let mut state: [u32; L] = std::array::from_fn(|k| initial[k]);
    let mut batch = [[0u16; QUANTUM]; L];
    let mut next = L;
    let mut complete = 0;
    let mut taken = 0;
    let mut num_pages = 0usize;

    while complete < N {
        core::arch::asm!(".p2align 6", options(nomem, nostack, preserves_flags));
        for step in 0..QUANTUM {
            for lane in 0..L {
                let x = state[lane];
                batch[lane][step] = (x >> BITS) as u16;
                let idx = (x & mask) as usize;
                state[lane] = *links_ptr.add(idx);
            }
        }
        for lane in 0..L {
            let part = owner[lane];
            if part == N { continue; }
            let done = (state[lane] >> BITS) == stop;
            let len = if done {
                batch[lane].iter().position(|&x| x == stop as u16).unwrap_or(QUANTUM)
            } else { QUANTUM };
            taken += len;
            let mut tpage = sc.seg_tail[part];
            let mut tlen = usize::from(sc.seg_tail_len[part]);
            if tpage == NONE_PAGE || tlen == PAGE_CODES {
                let p = num_pages as u16;
                num_pages += 1;
                sc.next_page.push(NONE_PAGE);
                if tpage == NONE_PAGE { sc.seg_head[part] = p; }
                else { sc.next_page[usize::from(tpage)] = p; }
                sc.seg_tail[part] = p;
                tpage = p;
                tlen = 0;
            }
            let base = page_start(n, tpage, U16_PAGE_BYTES) + tlen * 2;
            if len == QUANTUM {
                write_u16_quantum32_fast((&mut sc.out[base..base + 64]).try_into().unwrap(), &batch[lane]);
            } else {
                let dst = &mut sc.out[base..base + len * 2];
                for (ch, &v) in dst.chunks_exact_mut(2).zip(batch[lane][..len].iter()) {
                    let b = v.to_le_bytes(); ch[0] = b[0]; ch[1] = b[1];
                }
            }
            sc.seg_tail_len[part] = (tlen + len) as u16;
            if done {
                let x = (state[lane] & mask) as usize;
                let offset = (x + m - root as usize) % m;
                let id = (offset * N).div_ceil(m);
                follower[part] = id;
                complete += 1;
                if next < N { owner[lane] = next; state[lane] = initial[next]; next += 1; }
                else { owner[lane] = N; }
            }
        }
    }
    for (a, e) in at.into_iter().zip(initial) { links[a] = e; }
    assert_eq!(taken, m);
    assert!(num_pages <= max_pages);
    (trace_cycle(&follower).expect("cycle"), num_pages)
}

#[inline(never)]
unsafe fn run_f2_direct<const BITS: u32, const L: usize, const FLAT: bool>(
    links: &mut [u32],
    root: u32,
    stop: u32,
    n: usize,
    max_pages: usize,
    sc: &mut TourScratch,
) -> ([usize; N], usize) {
    let m = links.len();
    let at: [usize; N] = std::array::from_fn(|i| (root as usize + i * m / N) % m);
    let initial: [u32; N] = std::array::from_fn(|i| {
        let a = at[i];
        std::mem::replace(&mut links[a], (stop << BITS) | a as u32)
    });
    let mask: u32 = (1u32 << BITS) - 1;
    let links_ptr = links.as_ptr();
    sc.next_page.clear();
    sc.seg_head = [NONE_PAGE; N];
    sc.seg_tail = [NONE_PAGE; N];
    sc.seg_tail_len = [0u16; N];

    let out_base = sc.out.as_mut_ptr();
    let flat_base = sc.flat_u16.as_mut_ptr();
    let mut num_pages = 0usize;
    let mut alloc_page = |part: usize, sc: &mut TourScratch| -> *mut u16 {
        let p = num_pages as u16;
        num_pages += 1;
        sc.next_page.push(NONE_PAGE);
        let prev = sc.seg_tail[part];
        if prev == NONE_PAGE { sc.seg_head[part] = p; }
        else { sc.next_page[usize::from(prev)] = p; }
        sc.seg_tail[part] = p;
        sc.seg_tail_len[part] = 0;
        if FLAT {
            flat_base.add(usize::from(p) * PAGE_CODES)
        } else {
            out_base.add(page_start(n, p, U16_PAGE_BYTES)) as *mut u16
        }
    };

    let mut follower = [N; N];
    let mut owner: [usize; L] = std::array::from_fn(|k| k);
    let mut state: [u32; L] = std::array::from_fn(|k| initial[k]);
    let mut dst: [*mut u16; L] = std::array::from_fn(|k| alloc_page(k, sc));
    let mut next = L;
    let mut complete = 0;
    let mut taken = 0;

    while complete < N {
        core::arch::asm!(".p2align 6", options(nomem, nostack, preserves_flags));
        for step in 0..QUANTUM {
            for lane in 0..L {
                let x = state[lane];
                *dst[lane].add(step) = (x >> BITS) as u16;
                let idx = (x & mask) as usize;
                state[lane] = *links_ptr.add(idx);
            }
        }
        for lane in 0..L {
            let part = owner[lane];
            if part == N { continue; }
            let done = (state[lane] >> BITS) == stop;
            let base = dst[lane];
            let len = if done {
                let mut found = QUANTUM;
                for s in 0..QUANTUM {
                    if *base.add(s) == stop as u16 { found = s; break; }
                }
                found
            } else { QUANTUM };
            taken += len;
            let new_tlen = usize::from(sc.seg_tail_len[part]) + len;
            sc.seg_tail_len[part] = new_tlen as u16;
            if done {
                let x = (state[lane] & mask) as usize;
                let offset = (x + m - root as usize) % m;
                let id = (offset * N).div_ceil(m);
                follower[part] = id;
                complete += 1;
                if next < N {
                    owner[lane] = next;
                    state[lane] = initial[next];
                    dst[lane] = alloc_page(next, sc);
                    next += 1;
                } else {
                    owner[lane] = N;
                    // Inactive lane safely overwrites its own last unused page tail? NO, point to dead scratch!
                    dst[lane] = flat_base.add(max_pages * PAGE_CODES);
                }
            } else if new_tlen == PAGE_CODES {
                dst[lane] = alloc_page(part, sc);
            } else {
                dst[lane] = base.add(QUANTUM);
            }
        }
    }
    for (a, e) in at.into_iter().zip(initial) { links[a] = e; }
    assert_eq!(taken, m);
    assert!(num_pages <= max_pages);
    (trace_cycle(&follower).expect("cycle"), num_pages)
}

#[inline(never)]
fn run_evac_30pct(
    b: &ChaseBlock,
    path: &[usize; N],
    next_page: &[u16],
    seg_head: &[u16; N],
    seg_tail: &[u16; N],
    seg_tail_len: &[u16; N],
    out: &[u8],
    evac_dst: &mut [u8],
) -> usize {
    // Evacuate the final 30.6% of segments (matching measured Wikidata evacuation fraction).
    let start_idx = ((N as f64) * 0.694).round() as usize;
    let mut bpos = 0usize;
    for &seg in &path[start_idx..] {
        let mut p = seg_head[seg];
        while p != NONE_PAGE {
            let cnt = if p == seg_tail[seg] { usize::from(seg_tail_len[seg]) } else { PAGE_CODES };
            let base = page_start(b.n, p, U16_PAGE_BYTES);
            let bytes = cnt * 2;
            evac_dst[bpos..bpos + bytes].copy_from_slice(&out[base..base + bytes]);
            bpos += bytes;
            p = next_page[usize::from(p)];
        }
    }
    bpos
}

fn collect_codes(n: usize, path: &[usize; N], sc: &TourScratch, flat: bool) -> Vec<u16> {
    let mut out = Vec::new();
    for &seg in path {
        let mut p = sc.seg_head[seg];
        while p != NONE_PAGE {
            let cnt = if p == sc.seg_tail[seg] { usize::from(sc.seg_tail_len[seg]) } else { PAGE_CODES };
            if flat {
                let s = usize::from(p) * PAGE_CODES;
                out.extend_from_slice(&sc.flat_u16[s..s + cnt]);
            } else {
                let base = page_start(n, p, U16_PAGE_BYTES);
                for j in 0..cnt {
                    out.push(u16::from_le_bytes([sc.out[base + j * 2], sc.out[base + j * 2 + 1]]));
                }
            }
            p = sc.next_page[usize::from(p)];
        }
    }
    out
}

fn dispatch_f0(b: &mut ChaseBlock, max_pages: usize, sc: &mut TourScratch) -> ([usize; N], usize) {
    unsafe {
        match b.bits {
            17 => run_f0_batch::<17, 12>(&mut b.edges, b.root, b.stop, b.n, max_pages, sc),
            18 => run_f0_batch::<18, 12>(&mut b.edges, b.root, b.stop, b.n, max_pages, sc),
            16 => run_f0_batch::<16, 12>(&mut b.edges, b.root, b.stop, b.n, max_pages, sc),
            _ => panic!("unexpected bits {}", b.bits),
        }
    }
}

fn dispatch_f2<const L: usize, const FLAT: bool>(b: &mut ChaseBlock, max_pages: usize, sc: &mut TourScratch) -> ([usize; N], usize) {
    unsafe {
        match b.bits {
            17 => run_f2_direct::<17, L, FLAT>(&mut b.edges, b.root, b.stop, b.n, max_pages, sc),
            18 => run_f2_direct::<18, L, FLAT>(&mut b.edges, b.root, b.stop, b.n, max_pages, sc),
            16 => run_f2_direct::<16, L, FLAT>(&mut b.edges, b.root, b.stop, b.n, max_pages, sc),
            _ => panic!("unexpected bits {}", b.bits),
        }
    }
}

struct EvacMeta {
    next_page: Vec<u16>,
    seg_head: [u16; N],
    seg_tail: [u16; N],
    seg_tail_len: [u16; N],
}

fn main() {
    let raw_blocks = load_blocks("target/corpora/wikidata.bz2");
    assert_eq!(raw_blocks.len(), 233);
    let mut blocks: Vec<ChaseBlock> = Vec::with_capacity(233);
    let mut total_m = 0u64;
    let mut max_n = 0usize;
    let mut max_pages_all = 0usize;
    for b in raw_blocks {
        let mut edges = vec![0u32; b.m + 32];
        unsafe { w0_a_order(&b, &mut edges[..b.m]); }
        edges.truncate(b.m);
        let max_code = edges.iter().map(|&e| e >> b.bits).max().unwrap_or(0);
        let stop = max_code + 1;
        assert!(stop < (1u32 << (32 - b.bits)), "stop overflow bits={} max_code={}", b.bits, max_code);
        assert!(stop <= u16::MAX as u32, "stop > u16::MAX");
        let mp = b.m.div_ceil(PAGE_CODES) + N + 4;
        max_n = max_n.max(b.n);
        max_pages_all = max_pages_all.max(mp);
        total_m += b.m as u64;
        blocks.push(ChaseBlock { n: b.n, m: b.m, bits: b.bits, stop, root: 0, edges });
    }
    let mut sc = TourScratch::new(max_n, max_pages_all);
    let mut paths: Vec<[usize; N]> = Vec::with_capacity(233);
    let mut metas: Vec<EvacMeta> = Vec::with_capacity(233);

    // Exact 233/233 parity check across all 5 arms
    for (bi, b) in blocks.iter_mut().enumerate() {
        let mp = b.m.div_ceil(PAGE_CODES) + N + 4;
        let (p0, _np0) = dispatch_f0(b, mp, &mut sc);
        let ref_codes = collect_codes(b.n, &p0, &sc, false);
        paths.push(p0);
        metas.push(EvacMeta {
            next_page: sc.next_page.clone(),
            seg_head: sc.seg_head,
            seg_tail: sc.seg_tail,
            seg_tail_len: sc.seg_tail_len,
        });
        let (p1, _) = dispatch_f2::<12, false>(b, mp, &mut sc);
        assert_eq!(p1, p0, "F2_d12 path blk {bi}");
        assert_eq!(collect_codes(b.n, &p1, &sc, false), ref_codes, "F2_d12 codes blk {bi}");
        let (p2, _) = dispatch_f2::<10, false>(b, mp, &mut sc);
        assert_eq!(p2, p0, "F2_d10 path blk {bi}");
        assert_eq!(collect_codes(b.n, &p2, &sc, false), ref_codes, "F2_d10 codes blk {bi}");
        let (p3, _) = dispatch_f2::<8, false>(b, mp, &mut sc);
        assert_eq!(p3, p0, "F2_d8 path blk {bi}");
        assert_eq!(collect_codes(b.n, &p3, &sc, false), ref_codes, "F2_d8 codes blk {bi}");
        let (p4, _) = dispatch_f2::<12, true>(b, mp, &mut sc);
        assert_eq!(p4, p0, "F2_d12_flat path blk {bi}");
        assert_eq!(collect_codes(b.n, &p4, &sc, true), ref_codes, "F2_d12_flat codes blk {bi}");
    }
    println!("=== k_chase_direct: PARITY OK 233/233 x 5 arms (m={total_m}) ===");

    let rounds = 15;
    let mut times: [Vec<f64>; 6] = Default::default();
    for rd in 0..rounds {
        for off in 0..6 {
            let arm = (rd + off) % 6;
            let t0 = Instant::now();
            let mut acc = 0usize;
            for (bi, b) in blocks.iter_mut().enumerate() {
                let mp = b.m.div_ceil(PAGE_CODES) + N + 4;
                match arm {
                    0 => { acc ^= dispatch_f0(black_box(b), mp, &mut sc).1; }
                    1 => { acc ^= dispatch_f2::<12, false>(black_box(b), mp, &mut sc).1; }
                    2 => { acc ^= dispatch_f2::<10, false>(black_box(b), mp, &mut sc).1; }
                    3 => { acc ^= dispatch_f2::<8, false>(black_box(b), mp, &mut sc).1; }
                    4 => { acc ^= dispatch_f2::<12, true>(black_box(b), mp, &mut sc).1; }
                    _ => {
                        let m = &metas[bi];
                        acc ^= run_evac_30pct(black_box(b), &paths[bi], &m.next_page, &m.seg_head, &m.seg_tail, &m.seg_tail_len, &sc.out, &mut sc.evac_dst);
                    }
                }
            }
            black_box(acc);
            times[arm].push(t0.elapsed().as_secs_f64() * 1000.0);
        }
    }
    for v in &mut times { v.sort_by(|x, y| x.total_cmp(y)); }
    let base = times[0][rounds / 2];
    let names = ["F0_batch12", "F2_direct12", "F2_direct10", "F2_direct8", "F2_direct12_flat", "evac_30pct"];
    for i in 0..6 {
        let med = times[i][rounds / 2];
        println!("  {:18} | {:6.2} ms | {:.3}x vs F0 ({:+.2} ms) | {:.3} ns/row",
            names[i], med, med / base, med - base, med * 1e6 / total_m as f64);
    }
}
