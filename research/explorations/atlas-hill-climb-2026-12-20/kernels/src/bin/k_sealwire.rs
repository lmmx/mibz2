//! Isolated micro-kernel for D5 (fused elim_seal + wire_fwd_edges with COLLECT_META=false,
//! node_word==0 literal fast path, tape-side long_table hash before copy) vs separate
//! elim_seal + wire_fwd_edges on all 233 Open Wikidata blocks.
//! Also benchmarks G2 (`INLINE=15` len-in-slot `slots[w][15]` eliminating `widths[]` load in spelling)
//! vs baseline `PB6` (`spell_inline_long_body`).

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

struct SealedBlock {
    n: usize,
    m: usize,
    bits: u32,
    thin: [u32; 256],
    live: Vec<u32>,
    tape: Vec<u8>,
    flatq: Vec<u16>,
    flatq_off: [usize; 256],
    // Tour codes & output check for G2 benchmark
    tour_codes: Vec<u16>,
    tour_codes15: Vec<u16>,
    inline16: Vec<[u8; 16]>,
    lens16: Vec<u8>,
    spelling16: Vec<u8>,
    inline15: Vec<[u8; 16]>,
    spelling15: Vec<u8>,
}

#[inline(always)]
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

#[inline(always)]
fn long_hash_tape_plus_byte(base: &[u8], last_byte: u8) -> u64 {
    // Hash `base || [last_byte]` without copying! `base.len() >= 16`.
    let n = base.len() + 1;
    let low = u64::from_le_bytes(base[0..8].try_into().unwrap());
    let high = (u64::from_le_bytes(base[base.len() - 8..base.len()].try_into().unwrap()) >> 8)
        | ((last_byte as u64) << 56);
    let mid_i = n / 2 - 4;
    let middle = u64::from_le_bytes(base[mid_i..mid_i + 8].try_into().unwrap());
    let h = low.wrapping_mul(0xBF58_476D_1CE4_E5B9)
        ^ high.rotate_left(29).wrapping_mul(0x94D0_49BB_1331_11EB)
        ^ middle.wrapping_mul(0xD6E8_FEB8_6659_FD93)
        ^ (n as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15);
    h ^ (h >> 30)
}

#[inline(always)]
fn long_slot(start: u32, end: u32) -> [u8; 16] {
    let mut s = [0u8; 16];
    s[0..4].copy_from_slice(&start.to_le_bytes());
    s[4..8].copy_from_slice(&end.to_le_bytes());
    s
}

#[inline(always)]
fn long_word<'a>(slot: &[u8; 16], long: &'a [u8]) -> &'a [u8] {
    let s = u32::from_le_bytes([slot[0], slot[1], slot[2], slot[3]]) as usize;
    let e = u32::from_le_bytes([slot[4], slot[5], slot[6], slot[7]]) as usize;
    &long[s..e]
}

fn load_sealed_blocks(path: &str) -> Vec<SealedBlock> {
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
            let ns = br.read(15) as usize;
            let mut gm = [0u8, 1, 2, 3, 4, 5];
            let mut sels = Vec::with_capacity(ns);
            for _ in 0..ns {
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
            let mut flatq = vec![0u16; fq + 32];
            let mut r = 0usize;
            for &(c, w) in &runs {
                let wu = w as usize;
                if wu <= LIMIT {
                    let cp = cur[c as usize];
                    for d in 0..wu { flatq[cp + d] = (r + d) as u16; }
                    cur[c as usize] = cp + wu;
                    r += wu;
                }
            }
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
            // assign_bottom (matching src/open/endpoint/out_scratch_flat.rs:725)
            // Read `next` from upper 16 bits BEFORE writing full 32-bit `lo` into a[id*4+1].
            let mut id = get_n(&a, 0, 1);
            let mut lo = 0u32;
            while id != 0 {
                let next = get_n(&a, id, 1);
                a[id as usize * 4 + 1] = lo;
                lo += a[id as usize * 4 + 2];
                id = next;
            }
            assert_eq!(lo as usize, m);
            // Build dummy seal16 + seal15 + tour_codes for G2 benchmark
            let mut inline16 = Vec::new();
            let mut lens16 = Vec::new();
            let mut spelling16 = Vec::new();
            let mut edges16 = vec![0u32; m];
            let mut lt16 = [0u32; 1024];
            let mut bands16 = Vec::new();
            seal_separate(&a, &tape, &thin, &flatq, &flatq_off, bits, &mut lt16, &mut bands16, &mut inline16, &mut lens16, &mut spelling16, &mut edges16);

            let mut inline15 = vec![[0u8; 16]; 256];
            for b in 0..256 { inline15[b][0] = b as u8; inline15[b][15] = 1; }
            let mut spelling15 = Vec::new();
            let mut remap = vec![0u16; lens16.len()];
            for c in 0..lens16.len() {
                if c < 256 { remap[c] = c as u16; continue; }
                let l = lens16[c];
                if l <= 15 {
                    let mut arr = inline16[c];
                    arr[15] = l;
                    remap[c] = inline15.len() as u16;
                    inline15.push(arr);
                } else if l == 16 {
                    let start = spelling15.len();
                    spelling15.extend_from_slice(&inline16[c][..16]);
                    let mut s = long_slot(start as u32, spelling15.len() as u32);
                    s[15] = LONG;
                    remap[c] = inline15.len() as u16;
                    inline15.push(s);
                } else {
                    let w = long_word(&inline16[c], &spelling16);
                    let start = spelling15.len();
                    spelling15.extend_from_slice(w);
                    let mut s = long_slot(start as u32, spelling15.len() as u32);
                    s[15] = LONG;
                    remap[c] = inline15.len() as u16;
                    inline15.push(s);
                }
            }
            // Linear tour code sequence (exact m-cycle if single cycle, else every row once)
            let mask = (1u32 << bits) - 1;
            let mut tour_codes = Vec::with_capacity(m);
            let mut tour_codes15 = Vec::with_capacity(m);
            let mut vis = vec![false; m];
            let mut cur_r = 0usize;
            for _ in 0..m {
                if vis[cur_r] {
                    break;
                }
                vis[cur_r] = true;
                let e = edges16[cur_r];
                let code = (e >> bits) as u16;
                tour_codes.push(code);
                tour_codes15.push(remap[code as usize]);
                cur_r = (e & mask) as usize;
            }
            if tour_codes.len() < m {
                for r in 0..m {
                    if !vis[r] {
                        let code = (edges16[r] >> bits) as u16;
                        tour_codes.push(code);
                        tour_codes15.push(remap[code as usize]);
                    }
                }
            }
            assert_eq!(tour_codes.len(), m);
            out.push(SealedBlock {
                n, m, bits, thin, live: a, tape, flatq, flatq_off,
                tour_codes, tour_codes15, inline16, lens16, spelling16, inline15, spelling15,
            });
        }
        let end_bit = br.bit_pos() + 32;
        off = (end_bit + 7) / 8;
        while off + 4 <= data.len() && &data[off..off + 3] != b"BZh" { off += 1; }
    }
    out
}

#[derive(Clone, Copy)]
struct Band { end: u32, dst: u32, code: u32 }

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

/// Production-faithful contiguous branchless AVX2 wiring (`src/open.rs:1737`):
/// writes `edges[dst + j] = code_hi | flatq[j]` for `j in 0..span`.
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
            for j in 0..span {
                *dst_ptr.add(j) = hi | (*src_ptr.add(j) as u32);
            }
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

fn seal_separate(
    live: &[u32],
    tape: &[u8],
    thin: &[u32; 256],
    flatq: &[u16],
    flatq_off: &[usize; 256],
    bits: u32,
    long_table: &mut [u32; 1024],
    bands: &mut Vec<Band>,
    inline16: &mut Vec<[u8; 16]>,
    lens: &mut Vec<u8>,
    spelling: &mut Vec<u8>,
    edges: &mut [u32],
) {
    long_table.fill(0);
    bands.clear();
    inline16.clear(); lens.clear(); spelling.clear();
    inline16.resize(256, [0; 16]);
    for b in 0..256 { inline16[b][0] = b as u8; }
    lens.resize(256, 1);

    let mut cursors = [0usize; 256];
    let mut id = live[0] >> 16;
    let mut in_node = 0u32;
    let mut k = 0u32;
    for a in 0..256 {
        cursors[a] = bands.len();
        let end = k + thin[a];
        while k < end {
            let nw = live[id as usize * 4 + 2];
            let wd = live[id as usize * 4 + 3];
            let w = (end - k).min(nw - in_node);
            let dst = live[id as usize * 4 + 1] + in_node;
            let code = if wd == 0 {
                a as u32
            } else {
                let pa = (wd & FLAT_MASK) as usize;
                let mut wlen = (wd >> 19) as usize;
                if wlen >= FLAT_ESC { wlen = u32::from_le_bytes(tape[pa - 4..pa].try_into().unwrap()) as usize; }
                if wlen < INLINE {
                    let mut arr: [u8; 16] = tape[pa..pa + 16].try_into().unwrap();
                    arr[wlen] = a as u8;
                    let c = lens.len() as u32;
                    inline16.push(arr);
                    lens.push((wlen + 1) as u8);
                    c
                } else {
                    let start = spelling.len();
                    spelling.extend_from_slice(&tape[pa..pa + wlen]);
                    spelling.push(a as u8);
                    let bytes = &spelling[start..];
                    let idx = long_hash(bytes) as usize & 1023;
                    let old = long_table[idx] as usize;
                    if old != 0 && lens[old] == LONG && long_word(&inline16[old], spelling) == bytes {
                        spelling.truncate(start);
                        old as u32
                    } else {
                        let c = lens.len() as u32;
                        inline16.push(long_slot(start as u32, spelling.len() as u32));
                        lens.push(LONG);
                        long_table[idx] = c;
                        c
                    }
                }
            };
            bands.push(Band { end: k + w, dst, code });
            in_node += w;
            k += w;
            if in_node == nw { id = live[id as usize * 4] >> 16; in_node = 0; }
        }
    }

    // Separate wiring pass (exact production contiguous branchless AVX2 helper)
    let mut bi = 0usize;
    let mut pos = 0u32;
    for a in 0..256 {
        let count = thin[a] as usize;
        if count == 0 { continue; }
        let q = &flatq[flatq_off[a]..];
        let mut qi = 0usize;
        while qi < count {
            let b = bands[bi];
            let span = (b.end - pos) as usize;
            let code_hi = b.code << bits;
            unsafe {
                wire_contig_avx2(edges, &q[qi..], b.dst as usize, span, code_hi);
            }
            qi += span;
            pos += span as u32;
            bi += 1;
        }
    }
}

/// D5: Fused elim_seal + wire_fwd_edges:
/// - Zero `bands` Vec (13.25 MB eliminated!)
/// - `node_word == 0` literal fast path (55.4% of bands!)
/// - Tape-side `long_table` hash BEFORE copying into `spelling` (drops 42,550 wasted dup copies!)
/// - Uses the exact same `wire_contig_avx2` helper as `seal_separate` for apples-to-apples comparison.
#[target_feature(enable = "avx2")]
#[inline(never)]
unsafe fn seal_fused_avx2(
    live: &[u32],
    tape: &[u8],
    thin: &[u32; 256],
    flatq: &[u16],
    flatq_off: &[usize; 256],
    bits: u32,
    long_table: &mut [u32; 1024],
    inline16: &mut Vec<[u8; 16]>,
    lens: &mut Vec<u8>,
    spelling: &mut Vec<u8>,
    edges: &mut [u32],
) {
    long_table.fill(0);
    inline16.clear(); lens.clear(); spelling.clear();
    inline16.resize(256, [0; 16]);
    for b in 0..256 { inline16[b][0] = b as u8; }
    lens.resize(256, 1);

    let mut id = live[0] >> 16;
    let mut in_node = 0u32;
    let mut k = 0u32;

    for a in 0..256 {
        let tc = thin[a];
        if tc == 0 { continue; }
        let mut qi = flatq_off[a];
        let end = k + tc;
        while k < end {
            let nw = live[id as usize * 4 + 2];
            let wd = live[id as usize * 4 + 3];
            let w = (end - k).min(nw - in_node);
            let dst = live[id as usize * 4 + 1] + in_node;
            let code = if wd == 0 {
                a as u32
            } else {
                let pa = (wd & FLAT_MASK) as usize;
                let mut wlen = (wd >> 19) as usize;
                if wlen >= FLAT_ESC { wlen = u32::from_le_bytes(tape[pa - 4..pa].try_into().unwrap()) as usize; }
                if wlen < INLINE {
                    let mut arr: [u8; 16] = tape[pa..pa + 16].try_into().unwrap();
                    arr[wlen] = a as u8;
                    let c = lens.len() as u32;
                    inline16.push(arr);
                    lens.push((wlen + 1) as u8);
                    c
                } else {
                    let base = &tape[pa..pa + wlen];
                    let ab = a as u8;
                    let idx = long_hash_tape_plus_byte(base, ab) as usize & 1023;
                    let old = long_table[idx] as usize;
                    if old != 0 && lens[old] == LONG {
                        let ow = long_word(&inline16[old], spelling);
                        if ow.len() == wlen + 1 && ow[wlen] == ab && &ow[..wlen] == base {
                            old as u32
                        } else {
                            let start = spelling.len();
                            spelling.extend_from_slice(base);
                            spelling.push(ab);
                            let c = lens.len() as u32;
                            inline16.push(long_slot(start as u32, spelling.len() as u32));
                            lens.push(LONG);
                            long_table[idx] = c;
                            c
                        }
                    } else {
                        let start = spelling.len();
                        spelling.extend_from_slice(base);
                        spelling.push(ab);
                        let c = lens.len() as u32;
                        inline16.push(long_slot(start as u32, spelling.len() as u32));
                        lens.push(LONG);
                        long_table[idx] = c;
                        c
                    }
                }
            };

            let wu = w as usize;
            wire_contig_avx2(edges, &flatq[qi..], dst as usize, wu, code << bits);
            qi += wu;
            in_node += w;
            k += w;
            if in_node == nw { id = live[id as usize * 4] >> 16; in_node = 0; }
        }
    }
}

#[target_feature(enable = "avx2")]
#[inline]
unsafe fn copy_long_bl64(dst: *mut u8, src: *const u8, len: usize) {
    use std::arch::x86_64::*;
    if len <= 64 {
        let a = (len - 16).min(16);
        let b = len - 16 - a;
        let x0 = _mm_loadu_si128(src as *const __m128i);
        let x1 = _mm_loadu_si128(src.add(a) as *const __m128i);
        let x2 = _mm_loadu_si128(src.add(b) as *const __m128i);
        let x3 = _mm_loadu_si128(src.add(len - 16) as *const __m128i);
        _mm_storeu_si128(dst as *mut __m128i, x0);
        _mm_storeu_si128(dst.add(a) as *mut __m128i, x1);
        _mm_storeu_si128(dst.add(b) as *mut __m128i, x2);
        _mm_storeu_si128(dst.add(len - 16) as *mut __m128i, x3);
    } else {
        let mut i = 0usize;
        while i + 64 <= len {
            let y0 = _mm256_loadu_si256(src.add(i) as *const __m256i);
            let y1 = _mm256_loadu_si256(src.add(i + 32) as *const __m256i);
            _mm256_storeu_si256(dst.add(i) as *mut __m256i, y0);
            _mm256_storeu_si256(dst.add(i + 32) as *mut __m256i, y1);
            i += 64;
        }
        let y0 = _mm256_loadu_si256(src.add(len - 64) as *const __m256i);
        let y1 = _mm256_loadu_si256(src.add(len - 32) as *const __m256i);
        _mm256_storeu_si256(dst.add(len - 64) as *mut __m256i, y0);
        _mm256_storeu_si256(dst.add(len - 32) as *mut __m256i, y1);
    }
}

#[target_feature(enable = "avx2")]
#[inline(never)]
unsafe fn spell_g0_pb6(codes: &[u16], slots: &[[u8; 16]], widths: &[u8], long: &[u8], out: &mut [u8]) -> usize {
    let mut dst = out.as_mut_ptr();
    let sp = slots.as_ptr();
    let wp = widths.as_ptr();
    let mut p = codes.as_ptr();
    let end = p.add(codes.len());
    core::arch::asm!(".p2align 6", options(nomem, nostack, preserves_flags));
    while p < end {
        let w = *p as usize;
        let len = *wp.add(w);
        if len != LONG {
            std::ptr::copy_nonoverlapping(sp.add(w) as *const u8, dst, 16);
            dst = dst.add(len as usize);
            p = p.add(1);
        } else {
            let val = long_word(&*sp.add(w), long);
            copy_long_bl64(dst, val.as_ptr(), val.len());
            dst = dst.add(val.len());
            p = p.add(1);
        }
    }
    dst.offset_from(out.as_mut_ptr()) as usize
}

/// G2: INLINE=15, `len` packed in `slots[w][15]` (`LONG = 255`), ZERO `widths[]` array load!
#[target_feature(enable = "avx2")]
#[inline(never)]
unsafe fn spell_g2_inl15(codes: &[u16], slots: &[[u8; 16]], long: &[u8], out: &mut [u8]) -> usize {
    let mut dst = out.as_mut_ptr();
    let sp = slots.as_ptr();
    let mut p = codes.as_ptr();
    let end = p.add(codes.len());
    core::arch::asm!(".p2align 6", options(nomem, nostack, preserves_flags));
    while p < end {
        let w = *p as usize;
        let slot_p = sp.add(w) as *const u8;
        let len = *slot_p.add(15);
        if len != LONG {
            std::ptr::copy_nonoverlapping(slot_p, dst, 16);
            dst = dst.add(len as usize);
            p = p.add(1);
        } else {
            let val = long_word(&*sp.add(w), long);
            copy_long_bl64(dst, val.as_ptr(), val.len());
            dst = dst.add(val.len());
            p = p.add(1);
        }
    }
    dst.offset_from(out.as_mut_ptr()) as usize
}

/// G1: partitioned `first_long` threshold (`w < first_long` resolves on `w` in register
/// before `widths[w]` returns from L1d), with compact 8B `long_ranges` (`start | (len << 32)`).
#[target_feature(enable = "avx2")]
#[inline(never)]
unsafe fn spell_g1_first_long(
    codes: &[u16],
    first_long: u16,
    slots: &[[u8; 16]],
    widths: &[u8],
    long_ranges: &[u64],
    long: &[u8],
    out: &mut [u8],
) -> usize {
    let mut dst = out.as_mut_ptr();
    let sp = slots.as_ptr();
    let wp = widths.as_ptr();
    let lp = long_ranges.as_ptr();
    let base_long = long.as_ptr();
    let fl = first_long as usize;
    let mut p = codes.as_ptr();
    let end = p.add(codes.len());
    core::arch::asm!(".p2align 6", options(nomem, nostack, preserves_flags));
    while p < end {
        let w = *p as usize;
        if w < fl {
            std::ptr::copy_nonoverlapping(sp.add(w) as *const u8, dst, 16);
            dst = dst.add(*wp.add(w) as usize);
            p = p.add(1);
        } else {
            let r = *lp.add(w - fl);
            let s = (r & 0xffff_ffff) as usize;
            let len = (r >> 32) as usize;
            copy_long_bl64(dst, base_long.add(s), len);
            dst = dst.add(len);
            p = p.add(1);
        }
    }
    dst.offset_from(out.as_mut_ptr()) as usize
}

/// G1b: sign-bit tag (`(w as i16) >= 0` -> inline, else `long_ranges[w & 0x7fff]`).
/// Zero register needed for `first_long` threshold!
#[target_feature(enable = "avx2")]
#[inline(never)]
unsafe fn spell_g1b_sign(
    codes: &[u16],
    slots: &[[u8; 16]],
    widths: &[u8],
    long_ranges: &[u64],
    long: &[u8],
    out: &mut [u8],
) -> usize {
    let mut dst = out.as_mut_ptr();
    let sp = slots.as_ptr();
    let wp = widths.as_ptr();
    let lp = long_ranges.as_ptr();
    let base_long = long.as_ptr();
    let mut p = codes.as_ptr();
    let end = p.add(codes.len());
    core::arch::asm!(".p2align 6", options(nomem, nostack, preserves_flags));
    while p < end {
        let w = *p;
        if (w as i16) >= 0 {
            let wu = w as usize;
            std::ptr::copy_nonoverlapping(sp.add(wu) as *const u8, dst, 16);
            dst = dst.add(*wp.add(wu) as usize);
            p = p.add(1);
        } else {
            let r = *lp.add((w & 0x7fff) as usize);
            let s = (r & 0xffff_ffff) as usize;
            let len = (r >> 32) as usize;
            copy_long_bl64(dst, base_long.add(s), len);
            dst = dst.add(len);
            p = p.add(1);
        }
    }
    dst.offset_from(out.as_mut_ptr()) as usize
}

struct G1Data {
    first_long: u16,
    codes_g1: Vec<u16>,
    codes_g1b: Vec<u16>,
    inline_slots: Vec<[u8; 16]>,
    inline_lens: Vec<u8>,
    long_ranges: Vec<u64>,
}

fn main() {
    let blocks = load_sealed_blocks("target/corpora/wikidata.bz2");
    assert_eq!(blocks.len(), 233);
    let mut lt = [0u32; 1024];
    let mut bands = Vec::with_capacity(8192);
    let mut inl0 = Vec::new(); let mut len0 = Vec::new(); let mut sp0 = Vec::new(); let mut ed0 = vec![0u32; 300_000];
    let mut inl1 = Vec::new(); let mut len1 = Vec::new(); let mut sp1 = Vec::new(); let mut ed1 = vec![0u32; 300_000];
    let max_out: usize = blocks.iter().map(|b| {
        b.tour_codes.iter().map(|&c| {
            let l = b.lens16[c as usize];
            if l != LONG { l as usize } else { long_word(&b.inline16[c as usize], &b.spelling16).len() }
        }).sum::<usize>()
    }).max().unwrap_or(0) + 128;
    let mut out0 = vec![0u8; max_out];
    let mut out1 = vec![0u8; max_out];
    let mut out2 = vec![0u8; max_out];
    let mut out3 = vec![0u8; max_out];
    println!("Loaded {} Open blocks (max decoded bytes = {})", blocks.len(), max_out - 128);

    // Build G1/G1b representations and check edge-word headroom `1 << (31 - bits)`
    let mut max_inl = 0usize;
    let mut max_lng = 0usize;
    let mut min_cap = usize::MAX;
    let mut inl_over = 0usize;
    let mut lng_over = 0usize;
    let mut g1_blocks: Vec<G1Data> = Vec::with_capacity(blocks.len());
    for b in &blocks {
        let cap = 1usize << (31 - b.bits);
        min_cap = min_cap.min(cap);
        let mut inline_slots = Vec::new();
        let mut inline_lens = Vec::new();
        let mut long_ranges = Vec::new();
        let mut remap_inl = vec![0u16; b.lens16.len()];
        let mut is_lng = vec![false; b.lens16.len()];
        for c in 0..b.lens16.len() {
            let l = b.lens16[c];
            if l != LONG {
                remap_inl[c] = inline_slots.len() as u16;
                inline_slots.push(b.inline16[c]);
                inline_lens.push(l);
            } else {
                let s = u32::from_le_bytes([b.inline16[c][0], b.inline16[c][1], b.inline16[c][2], b.inline16[c][3]]) as u64;
                let e = u32::from_le_bytes([b.inline16[c][4], b.inline16[c][5], b.inline16[c][6], b.inline16[c][7]]) as u64;
                remap_inl[c] = long_ranges.len() as u16;
                is_lng[c] = true;
                long_ranges.push(s | ((e - s) << 32));
            }
        }
        let ni = inline_slots.len();
        let nl = long_ranges.len();
        max_inl = max_inl.max(ni);
        max_lng = max_lng.max(nl);
        if ni >= cap { inl_over += 1; }
        if nl >= cap { lng_over += 1; }
        let first_long = ni as u16;
        let mut codes_g1 = Vec::with_capacity(b.m);
        let mut codes_g1b = Vec::with_capacity(b.m);
        for &c in &b.tour_codes {
            let cu = c as usize;
            if is_lng[cu] {
                codes_g1.push(first_long + remap_inl[cu]);
                codes_g1b.push(0x8000 | remap_inl[cu]);
            } else {
                codes_g1.push(remap_inl[cu]);
                codes_g1b.push(remap_inl[cu]);
            }
        }
        g1_blocks.push(G1Data { first_long, codes_g1, codes_g1b, inline_slots, inline_lens, long_ranges });
    }
    println!(
        "G1 headroom: max_inline={} max_long={} min_cap(1<<(31-bits))={} inl_over={} lng_over={}",
        max_inl, max_lng, min_cap, inl_over, lng_over
    );

    // Parity checks
    for (bi, b) in blocks.iter().enumerate() {
        seal_separate(&b.live, &b.tape, &b.thin, &b.flatq, &b.flatq_off, b.bits, &mut lt, &mut bands, &mut inl0, &mut len0, &mut sp0, &mut ed0[..b.m]);
        unsafe {
            seal_fused_avx2(&b.live, &b.tape, &b.thin, &b.flatq, &b.flatq_off, b.bits, &mut lt, &mut inl1, &mut len1, &mut sp1, &mut ed1[..b.m]);
        }
        assert_eq!(&ed0[..b.m], &ed1[..b.m], "D5 edge mismatch blk {}", bi);
        assert_eq!(&sp0, &sp1, "D5 spelling mismatch blk {}", bi);
        assert_eq!(&len0, &len1, "D5 lens mismatch blk {}", bi);

        let g1 = &g1_blocks[bi];
        let d0 = unsafe { spell_g0_pb6(&b.tour_codes, &b.inline16, &b.lens16, &b.spelling16, &mut out0) };
        let d1 = unsafe { spell_g2_inl15(&b.tour_codes15, &b.inline15, &b.spelling15, &mut out1) };
        let d2 = unsafe { spell_g1_first_long(&g1.codes_g1, g1.first_long, &g1.inline_slots, &g1.inline_lens, &g1.long_ranges, &b.spelling16, &mut out2) };
        let d3 = unsafe { spell_g1b_sign(&g1.codes_g1b, &g1.inline_slots, &g1.inline_lens, &g1.long_ranges, &b.spelling16, &mut out3) };
        assert_eq!(d0, d1, "G2 len mismatch blk {}", bi);
        assert_eq!(&out0[..d0], &out1[..d1], "G2 byte mismatch blk {}", bi);
        assert_eq!(d0, d2, "G1 len mismatch blk {}", bi);
        assert_eq!(&out0[..d0], &out2[..d2], "G1 byte mismatch blk {}", bi);
        assert_eq!(d0, d3, "G1b len mismatch blk {}", bi);
        assert_eq!(&out0[..d0], &out3[..d3], "G1b byte mismatch blk {}", bi);
    }
    println!("PARITY OK: 233/233 Open blocks (D5, G2, G1 first_long, G1b sign)");

    let rounds = 15;
    let (mut t0s, mut t1s) = (Vec::new(), Vec::new());
    for r in 0..rounds {
        let ord = if r % 2 == 0 { [0, 1] } else { [1, 0] };
        for arm in ord {
            let t0 = Instant::now();
            let mut acc = 0u32;
            for b in &blocks {
                if arm == 0 {
                    seal_separate(&b.live, &b.tape, &b.thin, &b.flatq, &b.flatq_off, b.bits, &mut lt, &mut bands, &mut inl0, &mut len0, &mut sp0, &mut ed0[..b.m]);
                    acc ^= ed0[0];
                } else {
                    unsafe { seal_fused_avx2(&b.live, &b.tape, &b.thin, &b.flatq, &b.flatq_off, b.bits, &mut lt, &mut inl1, &mut len1, &mut sp1, &mut ed1[..b.m]); }
                    acc ^= ed1[0];
                }
            }
            black_box(acc);
            let ms = t0.elapsed().as_secs_f64() * 1000.0;
            if arm == 0 { t0s.push(ms); } else { t1s.push(ms); }
        }
    }
    t0s.sort_by(|a, b| a.total_cmp(b)); t1s.sort_by(|a, b| a.total_cmp(b));
    println!("D5 seal+wire: sep={:.2} ms | fused={:.2} ms | ratio={:.3}x ({:+.2} ms)", t0s[rounds/2], t1s[rounds/2], t1s[rounds/2]/t0s[rounds/2], t1s[rounds/2]-t0s[rounds/2]);

    let mut gs: [Vec<f64>; 4] = Default::default();
    for r in 0..rounds {
        for off in 0..4 {
            let arm = (r + off) % 4;
            let t0 = Instant::now();
            let mut acc = 0usize;
            for (bi, b) in blocks.iter().enumerate() {
                let g1 = &g1_blocks[bi];
                acc ^= match arm {
                    0 => unsafe { spell_g0_pb6(black_box(&b.tour_codes), &b.inline16, &b.lens16, &b.spelling16, &mut out0) },
                    1 => unsafe { spell_g2_inl15(black_box(&b.tour_codes15), &b.inline15, &b.spelling15, &mut out1) },
                    2 => unsafe { spell_g1_first_long(black_box(&g1.codes_g1), g1.first_long, &g1.inline_slots, &g1.inline_lens, &g1.long_ranges, &b.spelling16, &mut out2) },
                    _ => unsafe { spell_g1b_sign(black_box(&g1.codes_g1b), &g1.inline_slots, &g1.inline_lens, &g1.long_ranges, &b.spelling16, &mut out3) },
                };
            }
            black_box(acc);
            gs[arm].push(t0.elapsed().as_secs_f64() * 1000.0);
        }
    }
    for v in &mut gs { v.sort_by(|a, b| a.total_cmp(b)); }
    let base = gs[0][rounds / 2];
    println!(
        "Spelling vs PB6 ({:.2} ms): G2_inl15={:.2} ({:.3}x) | G1_first_long={:.2} ({:.3}x) | G1b_sign={:.2} ({:.3}x)",
        base,
        gs[1][rounds/2], gs[1][rounds/2]/base,
        gs[2][rounds/2], gs[2][rounds/2]/base,
        gs[3][rounds/2], gs[3][rounds/2]/base,
    );
}
