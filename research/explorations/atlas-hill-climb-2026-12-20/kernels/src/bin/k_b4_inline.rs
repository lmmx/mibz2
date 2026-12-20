//! Read-only Round 5 B4 dead-tape inline-short-word (M1/M2/M3) census across all 233 Open
//! Wikidata blocks:
//! - Total `FlatSlice::put` calls, total tape bytes written, surviving word bytes, dead tape bytes
//! - Exact histogram of `put()` output length `len = m + n` (`2, 3, 4..=7, 8..=15, 16..=31, 32+`)
//! - Exact fraction of `put()` calls and dead tape bytes eliminated by M1 (<=3B), M2 (<=7B), M3 (<=15B)
//! - Exact surviving node and surviving band word-length histograms (`0/lit, 1, 2..=3, 4..=7, 8..=15, 16+`)

use std::fs;

const BLOCK_MAGIC: u64 = 0x3141_5926_5359;
const END_MAGIC: u64 = 0x1772_4538_5090;
const LIMIT: usize = 16;

struct BitReader<'a> {
    data: &'a [u8],
    pos: usize,
    buf: u64,
    bits: u32,
}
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

#[derive(Default)]
struct Census {
    blocks: usize,
    steps: u64,
    puts: u64,
    put_bytes: u64,
    dead_bytes: u64,
    surv_bytes: u64,
    surv_put_bytes: u64,
    put_hist: [u64; 6],       // 2, 3, 4..=7, 8..=15, 16..=31, 32+
    put_byte_hist: [u64; 6],
    dead_byte_hist: [u64; 6],
    surv_nodes: u64,
    surv_node_hist: [u64; 6], // 0, 1, 2..=3, 4..=7, 8..=15, 16+
    bands: u64,
    band_hist: [u64; 6],      // 0, 1, 2..=3, 4..=7, 8..=15, 16+
    band_full_hist: [u64; 6], // len(word) + 1 (including letter a!)
}

fn len_bin(len: u32) -> usize {
    match len {
        2 => 0,
        3 => 1,
        4..=7 => 2,
        8..=15 => 3,
        16..=31 => 4,
        _ => 5,
    }
}

fn node_bin(len: u32) -> usize {
    match len {
        0 => 0,
        1 => 1,
        2..=3 => 2,
        4..=7 => 3,
        8..=15 => 4,
        _ => 5,
    }
}

fn prev(a: &[u32], id: u32, side: usize) -> u32 { a[id as usize * 4 + side] & 0xFFFF }
fn next(a: &[u32], id: u32, side: usize) -> u32 { a[id as usize * 4 + side] >> 16 }
fn set_prev(a: &mut [u32], id: u32, side: usize, v: u32) {
    let p = id as usize * 4 + side;
    a[p] = (a[p] & !0xFFFF) | v;
}
fn set_next(a: &mut [u32], id: u32, side: usize, v: u32) {
    let p = id as usize * 4 + side;
    a[p] = (a[p] & 0xFFFF) | (v << 16);
}

fn run_stream(path: &str, c: &mut Census) {
    let data = fs::read(path).expect("read");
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
            let (mut acc, mut sh, mut si, mut left_s, mut g) = (0u32, 0u32, 0usize, 0usize, 0u8);
            let push_r = |runs: &mut Vec<(u8, u32)>, ch: u8, w: u32| {
                if w == 0 { return; }
                if let Some(last) = runs.last_mut() { if last.0 == ch { last.1 += w; return; } }
                runs.push((ch, w));
            };
            loop {
                if left_s == 0 { g = sels[si]; si += 1; left_s = 50; }
                left_s -= 1;
                let s = tbls[g as usize].decode(&mut br);
                if s == eob { if acc > 0 { push_r(&mut runs, mtf[0], acc); } break; }
                if s == 0 { acc += 1 << sh; sh += 1; }
                else if s == 1 { acc += 2 << sh; sh += 1; }
                else {
                    if acc > 0 { push_r(&mut runs, mtf[0], acc); acc = 0; sh = 0; }
                    let idx = (s - 1) as usize;
                    let ch = mtf[idx];
                    mtf[..=idx].rotate_right(1);
                    push_r(&mut runs, ch, 1);
                }
            }
            let n: usize = runs.iter().map(|&(_, w)| w as usize).sum();
            if n < 8192 { continue; }
            let mut counts = [0usize; 256];
            let mut thin = [0u32; 256];
            let mut seen = [0usize; 256];
            let mut strips: Vec<(u8, usize, usize, usize)> = Vec::new();
            let mut pos = 0usize;
            for &(ch, w) in &runs {
                let wu = w as usize;
                counts[ch as usize] += wu;
                if wu > LIMIT { strips.push((ch, pos, seen[ch as usize], wu)); }
                else { thin[ch as usize] += w; }
                seen[ch as usize] += wu;
                pos += wu;
            }
            let mut base = [0usize; 256];
            let mut ba = 0usize;
            for ch in 0..256 { base[ch] = ba; ba += counts[ch]; }
            for s in &mut strips { s.2 += base[s.0 as usize]; }
            let m: usize = thin.iter().map(|&x| x as usize).sum();
            let ns = strips.len();
            let max_nodes = 3 * ns + 8;
            let mut a = vec![0u32; max_nodes * 4];
            // word encoding: 0 = empty, else put_id + 1 (atoms are put_id = u32::MAX -> encode as (len, pid))
            let mut wlen: Vec<u32> = vec![0; max_nodes];
            let mut wpid: Vec<usize> = vec![usize::MAX; max_nodes];
            let mut nodes = 1u32;
            let mk = |a: &mut [u32], wlen: &mut [u32], nodes: &mut u32, w: u32, wl: u32| -> u32 {
                let id = *nodes; *nodes += 1;
                let at = id as usize * 4;
                a[at] = 0; a[at + 1] = 0; a[at + 2] = w; a[at + 3] = 0;
                wlen[id as usize] = wl;
                id
            };
            let append = |a: &mut [u32], list: &mut (u32, u32), id: u32, side: usize| {
                if list.1 == 0 { list.0 = id; } else { set_next(a, list.1, side, id); set_prev(a, id, side, list.1); }
                list.1 = id;
            };
            for &(_ch, _f, _t, w) in &strips { mk(&mut a, &mut wlen, &mut nodes, w as u32, 1); }
            let (mut o0, mut o1, mut t0, mut t1) = ((0, 0), (0, 0), (0, 0), (0, 0));
            let mut x_pos = 0usize;
            for (idx, &(_ch, frm, _t, w)) in strips.iter().enumerate() {
                let sid = (idx + 1) as u32;
                if x_pos < frm {
                    let gid = mk(&mut a, &mut wlen, &mut nodes, (frm - x_pos) as u32, 0);
                    append(&mut a, &mut o0, gid, 0); append(&mut a, &mut t1, gid, 1);
                }
                append(&mut a, &mut o0, sid, 0); x_pos = frm + w;
            }
            if x_pos < n {
                let gid = mk(&mut a, &mut wlen, &mut nodes, (n - x_pos) as u32, 0);
                append(&mut a, &mut o0, gid, 0); append(&mut a, &mut t1, gid, 1);
            }
            let mut ord: Vec<usize> = (0..ns).collect();
            ord.sort_by_key(|&i| strips[i].2);
            let mut x_pos = 0usize;
            for idx in ord {
                let sid = (idx + 1) as u32;
                let (to, w) = (strips[idx].2, strips[idx].3);
                if x_pos < to {
                    let gid = mk(&mut a, &mut wlen, &mut nodes, (to - x_pos) as u32, 0);
                    append(&mut a, &mut o1, gid, 1); append(&mut a, &mut t0, gid, 0);
                }
                append(&mut a, &mut o1, sid, 1); x_pos = to + w;
            }
            if x_pos < n {
                let gid = mk(&mut a, &mut wlen, &mut nodes, (n - x_pos) as u32, 0);
                append(&mut a, &mut o1, gid, 1); append(&mut a, &mut t0, gid, 0);
            }
            let join = |a: &mut [u32], t: (u32, u32), o: (u32, u32), side: usize| {
                let (h, tl) = if t.0 == 0 { o } else if o.0 == 0 { t } else { set_next(a, t.1, side, o.0); set_prev(a, o.0, side, t.1); (t.0, o.1) };
                set_next(a, 0, side, h); set_prev(a, 0, side, tl);
            };
            join(&mut a, t0, o0, 0);
            join(&mut a, t1, o1, 1);

            let mut put_lens: Vec<u32> = Vec::new();
            let mut left = n as u32;
            let mut x = prev(&a, 0, 0);
            let mut y = prev(&a, 0, 1);
            let (mut aw, mut bw) = (a[x as usize * 4 + 2], a[y as usize * 4 + 2]);
            let (mut wx_l, mut wx_p) = (wlen[x as usize], wpid[x as usize]);
            let (mut wy_l, mut wy_p) = (wlen[y as usize], wpid[y as usize]);
            while left != 0 {
                let w = aw.min(bw);
                assert!(w > 0 && w <= left);
                left -= w;
                c.steps += 1;
                if x == y {
                    let (px, py) = (prev(&a, x, 0), prev(&a, x, 1));
                    set_next(&mut a, px, 0, 0);
                    set_next(&mut a, py, 1, 0);
                    (x, y) = (px, py);
                    (aw, bw) = (a[x as usize * 4 + 2], a[y as usize * 4 + 2]);
                    (wx_l, wx_p) = (wlen[x as usize], wpid[x as usize]);
                    (wy_l, wy_p) = (wlen[y as usize], wpid[y as usize]);
                    continue;
                }
                let (wl, wp) = if wx_l == 0 {
                    (wy_l, wy_p)
                } else if wy_l == 0 {
                    (wx_l, wx_p)
                } else {
                    let len = wx_l + wy_l;
                    let pid = put_lens.len();
                    put_lens.push(len);
                    let b = len_bin(len);
                    c.puts += 1;
                    c.put_bytes += len as u64;
                    c.put_hist[b] += 1;
                    c.put_byte_hist[b] += len as u64;
                    (len, pid)
                };
                if aw < bw {
                    let px = prev(&a, x, 0);
                    set_next(&mut a, px, 0, 0);
                    let ny = next(&a, y, 0);
                    set_prev(&mut a, x, 0, y);
                    set_next(&mut a, x, 0, ny);
                    set_next(&mut a, y, 0, x);
                    if ny != 0 { set_prev(&mut a, ny, 0, x); }
                    a[x as usize * 4 + 2] = aw;
                    wlen[x as usize] = wl;
                    wpid[x as usize] = wp;
                    bw -= aw;
                    if ny == 0 { (wx_l, wx_p) = (wl, wp); }
                    else { x = px; aw = a[x as usize * 4 + 2]; (wx_l, wx_p) = (wlen[x as usize], wpid[x as usize]); }
                } else if aw > bw {
                    let py = prev(&a, y, 1);
                    set_next(&mut a, py, 1, 0);
                    let nx = next(&a, x, 1);
                    set_prev(&mut a, y, 1, x);
                    set_next(&mut a, y, 1, nx);
                    set_next(&mut a, x, 1, y);
                    if nx != 0 { set_prev(&mut a, nx, 1, y); }
                    a[y as usize * 4 + 2] = bw;
                    wlen[y as usize] = wl;
                    wpid[y as usize] = wp;
                    aw -= bw;
                    if nx == 0 { (wy_l, wy_p) = (wl, wp); }
                    else { y = py; bw = a[y as usize * 4 + 2]; (wy_l, wy_p) = (wlen[y as usize], wpid[y as usize]); }
                } else {
                    let px = prev(&a, x, 0);
                    set_next(&mut a, px, 0, 0);
                    let (py0, ny0) = (prev(&a, y, 0), next(&a, y, 0));
                    set_prev(&mut a, x, 0, py0);
                    set_next(&mut a, x, 0, ny0);
                    set_next(&mut a, py0, 0, x);
                    if ny0 != 0 { set_prev(&mut a, ny0, 0, x); }
                    let py1 = prev(&a, y, 1);
                    set_next(&mut a, py1, 1, 0);
                    a[x as usize * 4 + 2] = aw;
                    wlen[x as usize] = wl;
                    wpid[x as usize] = wp;
                    if ny0 == 0 { (wx_l, wx_p) = (wl, wp); }
                    else { x = px; aw = a[x as usize * 4 + 2]; (wx_l, wx_p) = (wlen[x as usize], wpid[x as usize]); }
                    y = py1;
                    bw = a[y as usize * 4 + 2];
                    (wy_l, wy_p) = (wlen[y as usize], wpid[y as usize]);
                }
            }
            set_prev(&mut a, 0, 0, x);
            set_prev(&mut a, 0, 1, y);
            if x != 0 { a[x as usize * 4 + 2] = aw; }
            if y != 0 { a[y as usize * 4 + 2] = bw; }

            let mut alive = vec![false; put_lens.len()];
            let mut id = next(&a, 0, 0);
            let mut k = 0u32;
            while id != 0 {
                let nw = a[id as usize * 4 + 2];
                let wl = wlen[id as usize];
                let wp = wpid[id as usize];
                c.surv_nodes += 1;
                c.surv_node_hist[node_bin(wl)] += 1;
                c.surv_bytes += wl as u64;
                if wp != usize::MAX {
                    alive[wp] = true;
                }
                k += nw;
                id = next(&a, id, 0);
            }
            assert_eq!(k, m as u32);
            for (pid, &len) in put_lens.iter().enumerate() {
                if alive[pid] {
                    c.surv_put_bytes += len as u64;
                } else {
                    c.dead_bytes += len as u64;
                    c.dead_byte_hist[len_bin(len)] += len as u64;
                }
            }

            // Walk surviving bands split across thin[ch] boundaries
            let mut id = next(&a, 0, 0);
            let mut in_node = 0u32;
            let mut kk = 0u32;
            for &tc in &thin {
                if tc == 0 { continue; }
                let end = kk + tc;
                while kk < end {
                    let nw = a[id as usize * 4 + 2];
                    let wl = wlen[id as usize];
                    let width = (end - kk).min(nw - in_node);
                    c.bands += 1;
                    c.band_hist[node_bin(wl)] += 1;
                    c.band_full_hist[node_bin(wl + 1)] += 1;
                    in_node += width;
                    kk += width;
                    if in_node == nw { id = next(&a, id, 0); in_node = 0; }
                }
            }
            assert_eq!(id, 0);
            c.blocks += 1;
        }
        let end_bit = br.bit_pos() + 32;
        off = (end_bit + 7) / 8;
        while off + 4 <= data.len() && &data[off..off + 3] != b"BZh" { off += 1; }
    }
}

fn main() {
    let mut c = Census::default();
    run_stream("target/corpora/wikidata.bz2", &mut c);
    let names = ["2B", "3B", "4..=7B", "8..=15B", "16..=31B", "32+B"];
    let nnames = ["0B(lit)", "1B", "2..=3B", "4..=7B", "8..=15B", "16+B"];
    println!("blocks={} steps={} puts={} put_bytes={} surv_bytes={} surv_put_bytes={} dead_bytes={} ({:.2}% dead)",
        c.blocks, c.steps, c.puts, c.put_bytes, c.surv_bytes, c.surv_put_bytes, c.dead_bytes,
        100.0 * c.dead_bytes as f64 / c.put_bytes as f64);
    println!("\n=== PUT() HISTOGRAM (len = m + n) ===");
    let (mut cp, mut cb, mut cd) = (0u64, 0u64, 0u64);
    for i in 0..6 {
        cp += c.put_hist[i];
        cb += c.put_byte_hist[i];
        cd += c.dead_byte_hist[i];
        println!("{:>8}: puts {:>9} ({:5.2}%, cum {:5.2}%) | bytes {:>10} ({:5.2}%, cum {:5.2}%) | dead {:>10} ({:5.2}%, cum {:5.2}%)",
            names[i],
            c.put_hist[i], 100.0 * c.put_hist[i] as f64 / c.puts as f64, 100.0 * cp as f64 / c.puts as f64,
            c.put_byte_hist[i], 100.0 * c.put_byte_hist[i] as f64 / c.put_bytes as f64, 100.0 * cb as f64 / c.put_bytes as f64,
            c.dead_byte_hist[i], 100.0 * c.dead_byte_hist[i] as f64 / c.dead_bytes as f64, 100.0 * cd as f64 / c.dead_bytes as f64);
    }
    println!("\n=== SURVIVING NODES ({}) ===", c.surv_nodes);
    let mut cn = 0u64;
    for i in 0..6 {
        cn += c.surv_node_hist[i];
        println!("{:>8}: {:>9} ({:5.2}%, cum {:5.2}%)", nnames[i], c.surv_node_hist[i],
            100.0 * c.surv_node_hist[i] as f64 / c.surv_nodes as f64,
            100.0 * cn as f64 / c.surv_nodes as f64);
    }
    println!("\n=== SURVIVING BANDS ({}): word_len (and word_len+1 incl. letter a) ===", c.bands);
    let (mut cbd, mut cbf) = (0u64, 0u64);
    for i in 0..6 {
        cbd += c.band_hist[i];
        cbf += c.band_full_hist[i];
        println!("{:>8}: word {:>9} ({:5.2}%, cum {:5.2}%) | word+a {:>9} ({:5.2}%, cum {:5.2}%)",
            nnames[i],
            c.band_hist[i], 100.0 * c.band_hist[i] as f64 / c.bands as f64, 100.0 * cbd as f64 / c.bands as f64,
            c.band_full_hist[i], 100.0 * c.band_full_hist[i] as f64 / c.bands as f64, 100.0 * cbf as f64 / c.bands as f64);
    }
}
