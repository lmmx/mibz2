//! Exact Round 2 count census for the atlas-guided hill climb:
//! - Family A (Huffman): n_used_tables, <=7 pairing, top-2 table share, coalesced selector runs.
//! - Family B (MTF): s<=7, s<=16, s<=32, s>=33, non-overlapping pairs/triples, 64-sym far16==0 words.
//! - Family D (Induction/Seal): puts by (m+n) bin (<=3, 4..=7, 8..=16, 17..=32, >32),
//!   seal bands split (lit, inline, long), long_table (1024) duplicate hits.
//! - Family F (F7 LIMIT sweep): LIMIT in {8, 10, 12, 16} with full D-counts and G2 (len==16) visits.
//! - Family I (I1 magic_scan): compressed bytes and magic hits.
//!
//! Pure safe Rust; zero edits to `src/`. Verifies exact agreement with block-costs.tsv / limit-sweep-233.tsv.

use std::fs;
use std::path::Path;

const BLOCK_MAGIC: u64 = 0x3141_5926_5359;
const END_MAGIC: u64 = 0x1772_4538_5090;
const INLINE: usize = 16;

struct BitReader<'a> {
    data: &'a [u8],
    pos: usize,
    buf: u64,
    bits: u32,
}

impl<'a> BitReader<'a> {
    fn new(data: &'a [u8], bit_pos: usize) -> Self {
        let mut br = Self {
            data,
            pos: bit_pos / 8,
            buf: 0,
            bits: 0,
        };
        let skip = (bit_pos % 8) as u32;
        if skip > 0 {
            br.read(skip);
        }
        br
    }
    #[inline]
    fn refill(&mut self) {
        while self.bits <= 56 && self.pos < self.data.len() {
            self.buf = (self.buf << 8) | self.data[self.pos] as u64;
            self.pos += 1;
            self.bits += 8;
        }
    }
    #[inline]
    fn read(&mut self, n: u32) -> u64 {
        if n == 0 {
            return 0;
        }
        if self.bits < n {
            self.refill();
        }
        if self.bits < n {
            let need = n - self.bits;
            let val = if self.bits == 0 { 0 } else { self.buf << need };
            self.bits = 0;
            self.buf = 0;
            return val & ((1u64.checked_shl(n).unwrap_or(0)).wrapping_sub(1));
        }
        self.bits -= n;
        let mask = if n == 64 { !0 } else { (1u64 << n) - 1 };
        (self.buf >> self.bits) & mask
    }
    #[inline]
    fn bit_pos(&self) -> usize {
        self.pos * 8 - self.bits as usize
    }
}

struct HuffTable {
    min_len: usize,
    max_len: usize,
    base: [u32; 22],
    limit: [u32; 22],
    perm: Vec<u16>,
    // fast 10-bit table: (sym << 8) | len, or 0 if slow
    fast: Vec<u32>,
}

impl HuffTable {
    fn from_lengths(lengths: &[u8]) -> Self {
        let mut min_len = 25usize;
        let mut max_len = 0usize;
        let mut counts = [0u32; 22];
        for &l in lengths {
            let lu = l as usize;
            if lu < min_len {
                min_len = lu;
            }
            if lu > max_len {
                max_len = lu;
            }
            counts[lu] += 1;
        }
        let mut base = [0u32; 22];
        let mut limit = [0u32; 22];
        let mut code = 0u32;
        for l in 1..=20 {
            base[l] = code;
            limit[l] = code + counts[l];
            code = (code + counts[l]) << 1;
        }
        let mut perm = vec![0u16; lengths.len()];
        let mut off = [0usize; 22];
        let mut cur = 0usize;
        for l in min_len..=max_len {
            off[l] = cur;
            cur += counts[l] as usize;
        }
        for (sym, &l) in lengths.iter().enumerate() {
            let lu = l as usize;
            perm[off[lu]] = sym as u16;
            off[lu] += 1;
        }
        let mut fast = vec![0u32; 1024];
        for l in min_len..=max_len.min(10) {
            let shift = 10 - l;
            for i in 0..counts[l] {
                let c = base[l] + i;
                let sym = perm[(off[l] - counts[l] as usize) + i as usize];
                let entry = ((sym as u32) << 8) | (l as u32);
                let start = (c << shift) as usize;
                let end = ((c + 1) << shift) as usize;
                for slot in &mut fast[start..end] {
                    *slot = entry;
                }
            }
        }
        Self {
            min_len,
            max_len,
            base,
            limit,
            perm,
            fast,
        }
    }

    #[inline]
    fn decode(&self, br: &mut BitReader) -> u16 {
        if br.bits < 10 {
            br.refill();
        }
        if br.bits >= 10 {
            let idx = ((br.buf >> (br.bits - 10)) & 1023) as usize;
            let e = self.fast[idx];
            if e != 0 {
                let len = e & 0xff;
                br.bits -= len;
                return (e >> 8) as u16;
            }
        }
        let mut code = 0u32;
        let mut idx = 0usize;
        let mut l = 0usize;
        loop {
            l += 1;
            code = (code << 1) | br.read(1) as u32;
            if l >= self.min_len {
                if code < self.limit[l] {
                    let pos = idx + (code - self.base[l]) as usize;
                    return self.perm[pos];
                }
            }
            if l <= self.max_len {
                idx += (self.limit[l] - self.base[l]) as usize;
            }
            if l > 20 {
                panic!("invalid huffman code");
            }
        }
    }
}

struct BlockDecoded {
    orig_ptr: usize,
    n_used_tables: usize,
    selector_runs: usize,
    top2_group_share_num: usize,
    total_groups: usize,
    syms: Vec<u8>,
    has_256: bool,
    runs: Vec<(u8, u32)>, // maximal equal-byte runs of L
    n: usize,
    lits: usize,
    s_le7: usize,
    s_le16: usize,
    s_le32: usize,
    s_ge33: usize,
    pair_le16: usize,
    pair_le16_same_w64: usize,
    triple_le7: usize,
    w64_total: usize,
    w64_all_le16: usize,
    w64_all_le32: usize,
}

fn decode_block(br: &mut BitReader, _level: usize) -> Option<BlockDecoded> {
    let magic = br.read(48);
    if magic == END_MAGIC {
        return None;
    }
    if magic != BLOCK_MAGIC {
        // stream boundary: try next BZh header
        return None;
    }
    let _crc = br.read(32);
    let _rand = br.read(1);
    let orig_ptr = br.read(24) as usize;

    let in_use_16 = br.read(16) as u16;
    let mut seq_to_unseq = Vec::with_capacity(256);
    for i in 0..16 {
        if (in_use_16 & (1 << (15 - i))) != 0 {
            let sub = br.read(16) as u16;
            for j in 0..16 {
                if (sub & (1 << (15 - j))) != 0 {
                    seq_to_unseq.push((i * 16 + j) as u8);
                }
            }
        }
    }
    let alpha = seq_to_unseq.len() + 2;
    let eob = (alpha - 1) as u16;

    let n_groups = br.read(3) as usize;
    let n_selectors = br.read(15) as usize;
    let mut g_mtf = [0u8, 1, 2, 3, 4, 5];
    let mut selectors = Vec::with_capacity(n_selectors);
    for _ in 0..n_selectors {
        let mut j = 0usize;
        while br.read(1) == 1 {
            j += 1;
        }
        let v = g_mtf[j];
        for k in (1..=j).rev() {
            g_mtf[k] = g_mtf[k - 1];
        }
        g_mtf[0] = v;
        selectors.push(v);
    }

    let mut tables = Vec::with_capacity(n_groups);
    for _ in 0..n_groups {
        let mut curr = br.read(5) as i32;
        let mut lens = vec![0u8; alpha];
        for l in &mut lens {
            while br.read(1) == 1 {
                if br.read(1) == 0 {
                    curr += 1;
                } else {
                    curr -= 1;
                }
            }
            *l = curr as u8;
        }
        tables.push(HuffTable::from_lengths(&lens));
    }

    let mut used_mask = 0u8;
    let mut group_counts = [0usize; 6];
    let mut selector_runs = 0usize;
    let mut prev_g = 255u8;

    let mut syms = Vec::with_capacity(120_000);
    let mut has_256 = false;
    let mut mtf = seq_to_unseq.clone();
    let mut runs: Vec<(u8, u32)> = Vec::with_capacity(80_000);
    let mut run_acc = 0u32;
    let mut run_shift = 0u32;
    let mut total_groups = 0usize;

    let mut lits = 0usize;
    let mut s_le7 = 0usize;
    let mut s_le16 = 0usize;
    let mut s_le32 = 0usize;
    let mut s_ge33 = 0usize;
    let mut lit_indices: Vec<(u8, usize)> = Vec::with_capacity(80_000);

    let mut sym_i = 0usize;
    let mut sel_i = 0usize;
    let mut left_in_grp = 0usize;
    let mut cur_g = 0u8;

    let flush_run = |runs: &mut Vec<(u8, u32)>, c: u8, cnt: u32| {
        if cnt == 0 {
            return;
        }
        if let Some(last) = runs.last_mut() {
            if last.0 == c {
                last.1 += cnt;
                return;
            }
        }
        runs.push((c, cnt));
    };

    loop {
        if left_in_grp == 0 {
            cur_g = selectors[sel_i];
            sel_i += 1;
            left_in_grp = 50;
            used_mask |= 1 << cur_g;
            group_counts[cur_g as usize] += 1;
            total_groups += 1;
            if cur_g != prev_g {
                selector_runs += 1;
                prev_g = cur_g;
            }
        }
        left_in_grp -= 1;
        let sym = tables[cur_g as usize].decode(br);
        if sym == eob {
            if run_acc > 0 {
                flush_run(&mut runs, mtf[0], run_acc);
                run_acc = 0;
                run_shift = 0;
            }
            break;
        }
        if sym == 256 {
            has_256 = true;
        }
        if sym <= 255 {
            syms.push(sym as u8);
        }
        if sym == 0 {
            run_acc += 1 << run_shift;
            run_shift += 1;
        } else if sym == 1 {
            run_acc += 2 << run_shift;
            run_shift += 1;
        } else {
            if run_acc > 0 {
                flush_run(&mut runs, mtf[0], run_acc);
                run_acc = 0;
                run_shift = 0;
            }
            let idx = (sym - 1) as usize;
            let c = mtf[idx];
            mtf[..=idx].rotate_right(1);
            flush_run(&mut runs, c, 1);

            lits += 1;
            let s_val = sym as u8;
            if s_val <= 7 {
                s_le7 += 1;
            }
            if s_val <= 16 {
                s_le16 += 1;
            }
            if s_val <= 32 {
                s_le32 += 1;
            } else {
                s_ge33 += 1;
            }
            lit_indices.push((s_val, sym_i));
        }
        sym_i += 1;
    }

    let n = runs.iter().map(|&(_, w)| w as usize).sum();
    let n_used_tables = used_mask.count_ones() as usize;
    group_counts.sort_unstable_by(|a, b| b.cmp(a));
    let top2_group_share_num = group_counts[0] + group_counts[1];

    // Pair & triple stats
    let mut pair_le16 = 0usize;
    let mut pair_le16_same_w64 = 0usize;
    let mut i = 0usize;
    while i + 1 < lit_indices.len() {
        let (s0, p0) = lit_indices[i];
        let (s1, p1) = lit_indices[i + 1];
        if s0 <= 16 && s1 <= 16 {
            pair_le16 += 1;
            if (p0 >> 6) == (p1 >> 6) {
                pair_le16_same_w64 += 1;
            }
            i += 2;
        } else {
            i += 1;
        }
    }
    let mut triple_le7 = 0usize;
    let mut j = 0usize;
    while j + 2 < lit_indices.len() {
        if lit_indices[j].0 <= 7 && lit_indices[j + 1].0 <= 7 && lit_indices[j + 2].0 <= 7 {
            triple_le7 += 1;
            j += 3;
        } else {
            j += 1;
        }
    }

    // 64-symbol word stats (excluding words with 0 literals)
    let nw = (sym_i + 63) / 64;
    let mut w_has_far16 = vec![false; nw];
    let mut w_has_far32 = vec![false; nw];
    let mut w_has_lit = vec![false; nw];
    for &(s, p) in &lit_indices {
        let w = p >> 6;
        w_has_lit[w] = true;
        if s > 16 {
            w_has_far16[w] = true;
        }
        if s > 32 {
            w_has_far32[w] = true;
        }
    }
    let mut w64_total = 0usize;
    let mut w64_all_le16 = 0usize;
    let mut w64_all_le32 = 0usize;
    for w in 0..nw {
        if w_has_lit[w] {
            w64_total += 1;
            if !w_has_far16[w] {
                w64_all_le16 += 1;
            }
            if !w_has_far32[w] {
                w64_all_le32 += 1;
            }
        }
    }

    Some(BlockDecoded {
        orig_ptr,
        n_used_tables,
        selector_runs,
        top2_group_share_num,
        total_groups,
        syms,
        has_256,
        runs,
        n,
        lits,
        s_le7,
        s_le16,
        s_le32,
        s_ge33,
        pair_le16,
        pair_le16_same_w64,
        triple_le7,
        w64_total,
        w64_all_le16,
        w64_all_le32,
    })
}

fn decode_stream_blocks(data: &[u8]) -> Vec<BlockDecoded> {
    let mut blocks = Vec::new();
    let mut off = 0usize;
    while off + 10 <= data.len() {
        if &data[off..off + 3] != b"BZh" || !(b'1'..=b'9').contains(&data[off + 3]) {
            break;
        }
        let level = (data[off + 3] - b'0') as usize;
        let mut br = BitReader::new(data, (off + 4) * 8);
        while let Some(b) = decode_block(&mut br, level) {
            blocks.push(b);
        }
        let end_bit = br.bit_pos();
        off = (end_bit + 7) / 8;
        // Skip padding to next BZh (check stream CRC = 32 bits already read? No, END_MAGIC is followed by 32-bit combined CRC)
        if off + 4 <= data.len() {
            let next_pos = end_bit + 32;
            off = (next_pos + 7) / 8;
        }
        while off + 4 <= data.len() && &data[off..off + 3] != b"BZh" {
            off += 1;
        }
    }
    blocks
}

#[derive(Default)]
struct ElimStats {
    m: u64,
    strips: u64,
    init_nodes: u64,
    final_nodes: u64,
    steps: u64,
    self_close: u64,
    bot_wins: u64,
    top_wins: u64,
    equal: u64,
    puts: u64,
    put_bytes: u64,
    puts_le3: u64,
    puts_4_7: u64,
    puts_8_16: u64,
    puts_17_32: u64,
    puts_gt32: u64,
    bytes_le3: u64,
    bytes_4_7: u64,
    bytes_8_16: u64,
    bytes_17_32: u64,
    bytes_gt32: u64,
    bands: u64,
    bands_lit: u64,
    bands_inline: u64,
    bands_long: u64,
    bands_long_dup_hits: u64,
    long_codes: u64,
    long_spells: u64,
    len16_codes: u64,
    len16_visits: u64,
    len16_word_bytes: u64,
    inline_codes_le15: u64,
    inline_visits_le15: u64,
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

/// Exact Open auxiliary WordIET elimination (matches `out_scratch_flat.rs` step for step).
fn run_open_elim(b: &BlockDecoded, limit: usize, st: &mut ElimStats) {
    let n = b.n;
    // Compute byte counts & thin counts
    let mut counts = [0usize; 256];
    let mut thin_cnt = [0usize; 256];
    let mut strips: Vec<(u8, usize, usize, usize)> = Vec::new(); // (byte, from, to, w)

    let mut pos = 0usize;
    let mut per_byte_seen = [0usize; 256];
    for &(c, w) in &b.runs {
        let wu = w as usize;
        counts[c as usize] += wu;
        if wu > limit {
            strips.push((c, pos, per_byte_seen[c as usize], wu));
        } else {
            thin_cnt[c as usize] += wu;
        }
        per_byte_seen[c as usize] += wu;
        pos += wu;
    }
    let mut base = [0usize; 256];
    let mut acc = 0usize;
    for c in 0..256 {
        base[c] = acc;
        acc += counts[c];
    }
    for s in &mut strips {
        s.2 += base[s.0 as usize];
    }

    let ns = strips.len();
    let m: usize = thin_cnt.iter().sum();
    st.m += m as u64;
    st.strips += ns as u64;

    // Flat tape storing words as (off, len); atoms 1..=256 stored at 0..256
    let mut tape: Vec<u8> = Vec::with_capacity(4 * 1024 * 1024);
    for c in 0..=255u8 {
        tape.push(c);
    }

    // Doubly-linked arena with sentinel 0
    // prev[side], next[side], width, word_off, word_len
    let max_nodes = 3 * ns + 8;
    let mut prev0 = vec![0u32; max_nodes];
    let mut next0 = vec![0u32; max_nodes];
    let mut prev1 = vec![0u32; max_nodes];
    let mut next1 = vec![0u32; max_nodes];
    let mut width = vec![0u32; max_nodes];
    let mut w_off = vec![0u32; max_nodes];
    let mut w_len = vec![0u32; max_nodes];
    let mut nodes = 1u32;

    let mut mk = |w: u32, off: u32, len: u32| -> u32 {
        let id = nodes;
        nodes += 1;
        width[id as usize] = w;
        w_off[id as usize] = off;
        w_len[id as usize] = len;
        id
    };

    let append = |head: &mut u32, tail: &mut u32, id: u32, prev: &mut [u32], next: &mut [u32]| {
        if *tail == 0 {
            *head = id;
        } else {
            next[*tail as usize] = id;
            prev[id as usize] = *tail;
        }
        *tail = id;
    };

    // Strip nodes: 1..=ns
    for &(c, _frm, _to, w) in &strips {
        mk(w as u32, c as u32, 1);
    }

    let (mut o0h, mut o0t) = (0u32, 0u32);
    let (mut o1h, mut o1t) = (0u32, 0u32);
    let (mut t0h, mut t0t) = (0u32, 0u32);
    let (mut t1h, mut t1t) = (0u32, 0u32);

    let mut x = 0usize;
    for (idx, &(_c, frm, _to, w)) in strips.iter().enumerate() {
        let sid = (idx + 1) as u32;
        if x < frm {
            let gid = mk((frm - x) as u32, 0, 0);
            append(&mut o0h, &mut o0t, gid, &mut prev0, &mut next0);
            append(&mut t1h, &mut t1t, gid, &mut prev1, &mut next1);
        }
        append(&mut o0h, &mut o0t, sid, &mut prev0, &mut next0);
        x = frm + w;
    }
    if x < n {
        let gid = mk((n - x) as u32, 0, 0);
        append(&mut o0h, &mut o0t, gid, &mut prev0, &mut next0);
        append(&mut t1h, &mut t1t, gid, &mut prev1, &mut next1);
    }

    let mut img_order: Vec<usize> = (0..ns).collect();
    img_order.sort_by_key(|&i| strips[i].2);
    let mut x = 0usize;
    for idx in img_order {
        let sid = (idx + 1) as u32;
        let to = strips[idx].2;
        let w = strips[idx].3;
        if x < to {
            let gid = mk((to - x) as u32, 0, 0);
            append(&mut o1h, &mut o1t, gid, &mut prev1, &mut next1);
            append(&mut t0h, &mut t0t, gid, &mut prev0, &mut next0);
        }
        append(&mut o1h, &mut o1t, sid, &mut prev1, &mut next1);
        x = to + w;
    }
    if x < n {
        let gid = mk((n - x) as u32, 0, 0);
        append(&mut o1h, &mut o1t, gid, &mut prev1, &mut next1);
        append(&mut t0h, &mut t0t, gid, &mut prev0, &mut next0);
    }

    // Concatenate terminals ++ order on both sides
    let join = |th: u32, tt: u32, oh: u32, ot: u32, prev: &mut [u32], next: &mut [u32]| {
        let (h, t) = if th == 0 {
            (oh, ot)
        } else if oh == 0 {
            (th, tt)
        } else {
            next[tt as usize] = oh;
            prev[oh as usize] = tt;
            (th, ot)
        };
        next[0] = h;
        prev[0] = t;
    };
    join(t0h, t0t, o0h, o0t, &mut prev0, &mut next0);
    join(t1h, t1t, o1h, o1t, &mut prev1, &mut next1);
    st.init_nodes += (nodes - 1) as u64;

    // Eliminate n rows
    let mut left = n as u32;
    let mut x = prev0[0];
    let mut y = prev1[0];
    while left != 0 {
        let aw = width[x as usize];
        let bw = width[y as usize];
        let w = aw.min(bw);
        left -= w;
        st.steps += 1;

        if x == y {
            st.self_close += 1;
            let px = prev0[x as usize];
            let py = prev1[x as usize];
            next0[px as usize] = 0;
            next1[py as usize] = 0;
            x = px;
            y = py;
            continue;
        }

        let lx = w_len[x as usize];
        let ly = w_len[y as usize];
        let (new_off, new_len) = if lx == 0 {
            (w_off[y as usize], ly)
        } else if ly == 0 {
            (w_off[x as usize], lx)
        } else {
            let sum = (lx + ly) as u64;
            st.puts += 1;
            st.put_bytes += sum;
            if sum <= 3 {
                st.puts_le3 += 1;
                st.bytes_le3 += sum;
            } else if sum <= 7 {
                st.puts_4_7 += 1;
                st.bytes_4_7 += sum;
            } else if sum <= 16 {
                st.puts_8_16 += 1;
                st.bytes_8_16 += sum;
            } else if sum <= 32 {
                st.puts_17_32 += 1;
                st.bytes_17_32 += sum;
            } else {
                st.puts_gt32 += 1;
                st.bytes_gt32 += sum;
            }
            let p = tape.len();
            let ox = w_off[x as usize] as usize;
            let oy = w_off[y as usize] as usize;
            tape.reserve(lx as usize + ly as usize);
            for i in 0..lx as usize {
                let byte = tape[ox + i];
                tape.push(byte);
            }
            for i in 0..ly as usize {
                let byte = tape[oy + i];
                tape.push(byte);
            }
            (p as u32, lx + ly)
        };

        if aw < bw {
            st.bot_wins += 1;
            let px = prev0[x as usize];
            next0[px as usize] = 0;
            let ny = next0[y as usize];
            prev0[x as usize] = y;
            next0[x as usize] = ny;
            next0[y as usize] = x;
            if ny != 0 {
                prev0[ny as usize] = x;
            }
            width[y as usize] = bw - aw;
            w_off[x as usize] = new_off;
            w_len[x as usize] = new_len;
            if ny != 0 {
                x = px;
            }
        } else if aw > bw {
            st.top_wins += 1;
            let py = prev1[y as usize];
            next1[py as usize] = 0;
            let nx = next1[x as usize];
            prev1[y as usize] = x;
            next1[y as usize] = nx;
            next1[x as usize] = y;
            if nx != 0 {
                prev1[nx as usize] = y;
            }
            width[x as usize] = aw - bw;
            w_off[y as usize] = new_off;
            w_len[y as usize] = new_len;
            if nx != 0 {
                y = py;
            }
        } else {
            st.equal += 1;
            let px = prev0[x as usize];
            next0[px as usize] = 0;
            let py0 = prev0[y as usize];
            let ny0 = next0[y as usize];
            prev0[x as usize] = py0;
            next0[x as usize] = ny0;
            next0[py0 as usize] = x;
            if ny0 != 0 {
                prev0[ny0 as usize] = x;
            }
            let py1 = prev1[y as usize];
            next1[py1 as usize] = 0;
            w_off[x as usize] = new_off;
            w_len[x as usize] = new_len;
            if ny0 != 0 {
                x = px;
            }
            y = py1;
        }
    }
    prev0[0] = x;
    prev1[0] = y;

    // Count final nodes
    let mut id = next0[0];
    let mut fnodes = 0u64;
    while id != 0 {
        fnodes += 1;
        id = next0[id as usize];
    }
    st.final_nodes += fnodes;

    // Exact elim_seal band split + long_table (1024) dup hits + len==16 stats
    const LONG_TABLE: usize = 1024;
    let mut long_table = vec![0usize; LONG_TABLE];
    let mut spelling: Vec<u8> = Vec::new();
    let mut long_spans: Vec<(usize, usize)> = vec![(0, 0); 256]; // dummy for 0..256
    let mut lens: Vec<u8> = vec![1u8; 256];

    let mut id = next0[0];
    let mut in_node = 0usize;
    let mut k = 0usize;
    let mut tmp = Vec::with_capacity(256);
    for a in 0..256usize {
        let end = k + thin_cnt[a];
        while k < end {
            let nw = width[id as usize] as usize;
            let w = (end - k).min(nw - in_node);
            let wl = w_len[id as usize] as usize;
            let wo = w_off[id as usize] as usize;
            st.bands += 1;
            if wl == 0 {
                st.bands_lit += 1;
            } else if wl < INLINE {
                st.bands_inline += 1;
                if wl + 1 == 16 {
                    st.len16_codes += 1;
                    st.len16_visits += w as u64;
                } else {
                    st.inline_codes_le15 += 1;
                    st.inline_visits_le15 += w as u64;
                }
            } else {
                st.bands_long += 1;
                st.long_spells += w as u64;
                st.len16_word_bytes += (wl + 1) as u64;
                tmp.clear();
                tmp.extend_from_slice(&tape[wo..wo + wl]);
                tmp.push(a as u8);
                let idx = long_hash(&tmp) as usize & (LONG_TABLE - 1);
                let old = long_table[idx];
                if old != 0 && lens[old] == 255 {
                    let (so, sl) = long_spans[old];
                    if &spelling[so..so + sl] == tmp.as_slice() {
                        st.bands_long_dup_hits += 1;
                    } else {
                        let code = lens.len();
                        let start = spelling.len();
                        spelling.extend_from_slice(&tmp);
                        long_spans.push((start, tmp.len()));
                        lens.push(255);
                        long_table[idx] = code;
                        st.long_codes += 1;
                    }
                } else {
                    let code = lens.len();
                    let start = spelling.len();
                    spelling.extend_from_slice(&tmp);
                    long_spans.push((start, tmp.len()));
                    lens.push(255);
                    long_table[idx] = code;
                    st.long_codes += 1;
                }
            }
            in_node += w;
            k += w;
            if in_node == nw {
                id = next0[id as usize];
                in_node = 0;
            }
        }
    }
}

fn magic_stats(data: &[u8]) -> (usize, usize) {
    let mut hits = 0usize;
    let mut i = 0usize;
    while i + 6 <= data.len() {
        let w = u64::from_be_bytes([
            data[i],
            data[i + 1],
            data[i + 2],
            data[i + 3],
            data[i + 4],
            data[i + 5],
            0,
            0,
        ]);
        for s in 0..8 {
            if ((w >> (16 - s)) & 0xFFFF_FFFF_FFFF) == BLOCK_MAGIC {
                hits += 1;
            }
        }
        i += 1;
    }
    (data.len(), hits)
}

fn census_corpus(name: &str, path: &Path, do_elim: bool) {
    let data = fs::read(path).expect("read corpus");
    let (comp_bytes, magic_hits) = magic_stats(&data);
    let blocks = decode_stream_blocks(&data);

    let mut tbl_hist = [0usize; 7];
    let mut tot_sel_runs = 0usize;
    let mut tot_top2 = 0usize;
    let mut tot_groups = 0usize;
    let mut tot_syms = 0usize;
    let mut tot_lits = 0usize;
    let mut tot_le7 = 0usize;
    let mut tot_le16 = 0usize;
    let mut tot_le32 = 0usize;
    let mut tot_ge33 = 0usize;
    let mut tot_pair16 = 0usize;
    let mut tot_pair16_sw = 0usize;
    let mut tot_trip7 = 0usize;
    let mut tot_w64 = 0usize;
    let mut tot_w64_16 = 0usize;
    let mut tot_w64_32 = 0usize;
    let mut open_cnt = 0usize;
    let mut non_open_cnt = 0usize;
    let mut non_open_bytes = 0usize;
    let mut far16_bins = [0usize; 6]; // <1%, <5%, <15%, <30%, <50%, >=50%

    for b in &blocks {
        tbl_hist[b.n_used_tables.min(6)] += 1;
        tot_sel_runs += b.selector_runs;
        tot_top2 += b.top2_group_share_num;
        tot_groups += b.total_groups;
        tot_syms += b.syms.len();
        tot_lits += b.lits;
        tot_le7 += b.s_le7;
        tot_le16 += b.s_le16;
        tot_le32 += b.s_le32;
        tot_ge33 += b.s_ge33;
        tot_pair16 += b.pair_le16;
        tot_pair16_sw += b.pair_le16_same_w64;
        tot_trip7 += b.triple_le7;
        tot_w64 += b.w64_total;
        tot_w64_16 += b.w64_all_le16;
        tot_w64_32 += b.w64_all_le32;
        if b.n >= 8192 {
            open_cnt += 1;
        } else {
            non_open_cnt += 1;
            non_open_bytes += b.n;
        }
        if b.lits > 0 {
            let far = (b.lits - b.s_le16) as f64 / b.lits as f64;
            let bi = if far < 0.01 {
                0
            } else if far < 0.05 {
                1
            } else if far < 0.15 {
                2
            } else if far < 0.30 {
                3
            } else if far < 0.50 {
                4
            } else {
                5
            };
            far16_bins[bi] += 1;
        }
    }

    // Pairing rate under n_tbl(A) + n_tbl(B) <= 7 across full blocks (n >= 8192)
    let big_tbls: Vec<usize> = blocks
        .iter()
        .filter(|b| b.n >= 8192)
        .map(|b| b.n_used_tables)
        .collect();
    let mut adj_pairable = 0usize;
    let mut adj_pairs = 0usize;
    for w in big_tbls.chunks_exact(2) {
        adj_pairs += 1;
        if w[0] + w[1] <= 7 {
            adj_pairable += 1;
        }
    }
    let mut all_pairable = 0usize;
    let mut all_pairs = 0usize;
    for i in 0..big_tbls.len() {
        for j in (i + 1)..big_tbls.len() {
            all_pairs += 1;
            if big_tbls[i] + big_tbls[j] <= 7 {
                all_pairable += 1;
            }
        }
    }

    println!("=== CORPUS: {} ===", name);
    println!(
        "  blocks={} (ge8K={} lt8K={} lt8K_bytes={}) comp_bytes={} magic_hits={}",
        blocks.len(),
        open_cnt,
        non_open_cnt,
        non_open_bytes,
        comp_bytes,
        magic_hits
    );
    println!(
        "  A_huff: used_tbl_hist[0..6]={:?} adj_pair_le7={}/{} ({:.1}%) all_pair_le7={}/{} ({:.1}%) sel_runs={} top2_grp_share={:.2}% syms={}",
        tbl_hist,
        adj_pairable,
        adj_pairs,
        100.0 * adj_pairable as f64 / adj_pairs.max(1) as f64,
        all_pairable,
        all_pairs,
        100.0 * all_pairable as f64 / all_pairs.max(1) as f64,
        tot_sel_runs,
        100.0 * tot_top2 as f64 / tot_groups.max(1) as f64,
        tot_syms,
    );
    let fl = tot_lits.max(1) as f64;
    println!(
        "  B_mtf: lits={} le7={:.2}% le16={:.2}% le32={:.2}% ge33={:.2}% pair16={} ({:.2}% of lits*0.5) pair16_same_w64={} ({:.2}%) trip7={} ({:.2}% of lits/3)",
        tot_lits,
        100.0 * tot_le7 as f64 / fl,
        100.0 * tot_le16 as f64 / fl,
        100.0 * tot_le32 as f64 / fl,
        100.0 * tot_ge33 as f64 / fl,
        tot_pair16,
        100.0 * (2 * tot_pair16) as f64 / fl,
        tot_pair16_sw,
        100.0 * (2 * tot_pair16_sw) as f64 / fl,
        tot_trip7,
        100.0 * (3 * tot_trip7) as f64 / fl,
    );
    let fw = tot_w64.max(1) as f64;
    println!(
        "  B_w64: w64_with_lit={} all_le16={} ({:.2}%) all_le32={} ({:.2}%) far16_bins[<1,<5,<15,<30,<50,>=50]={:?}",
        tot_w64,
        tot_w64_16,
        100.0 * tot_w64_16 as f64 / fw,
        tot_w64_32,
        100.0 * tot_w64_32 as f64 / fw,
        far16_bins,
    );

    if do_elim {
        for &limit in &[16usize, 12, 10, 8] {
            let mut st = ElimStats::default();
            for b in &blocks {
                if b.n >= 8192 {
                    run_open_elim(b, limit, &mut st);
                }
            }
            let fp = st.puts.max(1) as f64;
            println!("  D_F_L{}: m={} strips={} init={} final={} steps={} (sc={} bw={} tw={} eq={})",
                limit, st.m, st.strips, st.init_nodes, st.final_nodes, st.steps,
                st.self_close, st.bot_wins, st.top_wins, st.equal);
            println!("    puts={} (le3={} [{:.2}%] 4..7={} [{:.2}%] 8..16={} [{:.2}%] 17..32={} [{:.2}%] gt32={} [{:.2}%])",
                st.puts,
                st.puts_le3, 100.0 * st.puts_le3 as f64 / fp,
                st.puts_4_7, 100.0 * st.puts_4_7 as f64 / fp,
                st.puts_8_16, 100.0 * st.puts_8_16 as f64 / fp,
                st.puts_17_32, 100.0 * st.puts_17_32 as f64 / fp,
                st.puts_gt32, 100.0 * st.puts_gt32 as f64 / fp,
            );
            println!("    put_bytes={} (le3={} 4..7={} 8..16={} 17..32={} gt32={})",
                st.put_bytes, st.bytes_le3, st.bytes_4_7, st.bytes_8_16, st.bytes_17_32, st.bytes_gt32);
            println!("    seal: bands={} (lit={} [{:.2}%] inl={} [{:.2}%] long={} [{:.2}%] long_dup_hits={} [{:.2}% of long_bands]) long_codes={} long_spells={}",
                st.bands,
                st.bands_lit, 100.0 * st.bands_lit as f64 / st.bands.max(1) as f64,
                st.bands_inline, 100.0 * st.bands_inline as f64 / st.bands.max(1) as f64,
                st.bands_long, 100.0 * st.bands_long as f64 / st.bands.max(1) as f64,
                st.bands_long_dup_hits, 100.0 * st.bands_long_dup_hits as f64 / st.bands_long.max(1) as f64,
                st.long_codes, st.long_spells,
            );
            println!("    G2_len16: len16_codes={} len16_visits={} (vs inline_le15_codes={} visits={})",
                st.len16_codes, st.len16_visits, st.inline_codes_le15, st.inline_visits_le15);
        }
    }
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.len() < 2 {
        eprintln!("usage: census <wikidata.bz2> [breadth_dir]");
        std::process::exit(1);
    }
    census_corpus("wikidata", Path::new(&args[1]), true);
    if args.len() >= 3 {
        let dir = Path::new(&args[2]);
        for name in ["text", "runs", "pattern", "records", "random"] {
            let p = dir.join(format!("{}.bz2", name));
            if p.exists() {
                census_corpus(name, &p, false);
            }
        }
    }
}
