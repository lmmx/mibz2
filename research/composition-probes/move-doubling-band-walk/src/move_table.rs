#![forbid(unsafe_code)]

//! Fixed-depth Run-Space Move-Structure Doubling (`Move(LF^k)`, k in {1, 2, 4, 8, 16})
//! with zero-sort child-pointer relinking (Theorem 1), Nishimoto-Tabei d-balancing,
//! and zero-split HAS_GUARD multi-lane sentinel walks (Theorem 2).

pub const LEN_MASK: u64 = 0xF_FFFF; // 20 bits (< 1,048,576; bzip2 max block = 900,000)
pub const OFF_SHIFT: u32 = 20;
pub const BAND_SHIFT: u32 = 40;
pub const GUARD_BIT: u64 = 1u64 << 63;

#[inline(always)]
pub fn pack_meta(len: u32, dest_off: u32, dest_band: u32) -> u64 {
    debug_assert!(len <= LEN_MASK as u32);
    debug_assert!(dest_off <= LEN_MASK as u32);
    debug_assert!(dest_band <= LEN_MASK as u32);
    (len as u64) | ((dest_off as u64) << OFF_SHIFT) | ((dest_band as u64) << BAND_SHIFT)
}

#[inline(always)]
pub fn meta_len(meta: u64) -> u32 {
    (meta & LEN_MASK) as u32
}

#[inline(always)]
pub fn meta_dest_off(meta: u64) -> u32 {
    ((meta >> OFF_SHIFT) & LEN_MASK) as u32
}

#[inline(always)]
pub fn meta_dest_band(meta: u64) -> usize {
    ((meta >> BAND_SHIFT) & LEN_MASK) as usize
}

#[inline(always)]
pub fn meta_has_guard(meta: u64) -> bool {
    (meta as i64) < 0
}

/// 16-byte cache-line-aligned band (4 bands per 64B cache line, zero splits).
#[repr(C, align(16))]
#[derive(Clone, Copy, Debug, Default)]
pub struct Band16 {
    pub meta: u64,
    pub word: u64,
}

/// Fixed-depth `Move(LF^k)` for k in {1, 2, 4, 8}, packed AoS (16 B/band).
#[derive(Clone, Debug, Default)]
pub struct MoveK {
    pub n: usize,
    pub k: usize,
    pub bands: Vec<Band16>,
}

impl MoveK {
    pub fn persistent_bytes(&self) -> usize {
        self.bands.len() * std::mem::size_of::<Band16>()
    }

    #[inline(always)]
    pub fn len(&self) -> usize {
        self.bands.len()
    }

    #[inline(always)]
    pub fn is_empty(&self) -> bool {
        self.bands.is_empty()
    }

    /// Locate the exact `(band_idx, offset)` of row `row` in `[0, n)` via prefix scan or binary search.
    /// Used only O(L) times per block (for start/guard setup, never in the hot loop).
    pub fn locate_row(&self, row: usize, starts: &[u32]) -> (usize, u32) {
        let idx = starts.partition_point(|&s| (s as usize) <= row) - 1;
        let off = (row - starts[idx] as usize) as u32;
        (idx, off)
    }

    /// Compute exclusive band start rows into `starts` (length = `self.bands.len()`).
    pub fn compute_starts(&self, starts: &mut Vec<u32>) {
        starts.clear();
        starts.reserve(self.bands.len());
        let mut acc = 0u32;
        for b in &self.bands {
            starts.push(acc);
            acc += meta_len(b.meta);
        }
        debug_assert_eq!(acc as usize, self.n);
    }

    /// Step a single row position `(band, off)` once under `q^k`, returning `(next_band, next_off, word, ff_steps)`.
    #[inline(always)]
    pub fn step_one(&self, band: usize, off: u32) -> (usize, u32, u64, u32) {
        let entry = self.bands[band];
        let mut nb = meta_dest_band(entry.meta);
        let mut noff = meta_dest_off(entry.meta) + off;
        let mut ff = 0u32;
        loop {
            let nlen = meta_len(self.bands[nb].meta);
            if noff < nlen {
                break;
            }
            noff -= nlen;
            nb += 1;
            ff += 1;
        }
        (nb, noff, entry.word, ff)
    }
}

/// Split SoA layout for k in {1, 2, 4, 8}: `nav` is 8 B/band (8 bands/cache line for fast-forward),
/// `words` is 8 B/band loaded once per jump.
#[derive(Clone, Debug, Default)]
pub struct SoaMoveK {
    pub n: usize,
    pub k: usize,
    pub nav: Vec<u64>,
    pub words: Vec<u64>,
}

impl SoaMoveK {
    pub fn from_packed(m: &MoveK, out: &mut SoaMoveK) {
        out.n = m.n;
        out.k = m.k;
        out.nav.clear();
        out.words.clear();
        out.nav.reserve(m.bands.len());
        out.words.reserve(m.bands.len());
        for b in &m.bands {
            out.nav.push(b.meta);
            out.words.push(b.word);
        }
    }

    pub fn persistent_bytes(&self) -> usize {
        self.nav.len() * 8 + self.words.len() * 8
    }

    pub fn compute_starts(&self, starts: &mut Vec<u32>) {
        starts.clear();
        starts.reserve(self.nav.len());
        let mut acc = 0u32;
        for &m in &self.nav {
            starts.push(acc);
            acc += meta_len(m);
        }
    }
}

/// Fixed-depth `Move(LF^16)` (k = 16): `nav` is 8 B/band + `words` is 16 B/band (`[u64; 2]`, forward LE order).
#[derive(Clone, Debug, Default)]
pub struct Move16 {
    pub n: usize,
    pub nav: Vec<u64>,
    pub words: Vec<[u64; 2]>,
}

impl Move16 {
    pub fn persistent_bytes(&self) -> usize {
        self.nav.len() * 8 + self.words.len() * 16
    }

    pub fn compute_starts(&self, starts: &mut Vec<u32>) {
        starts.clear();
        starts.reserve(self.nav.len());
        let mut acc = 0u32;
        for &m in &self.nav {
            starts.push(acc);
            acc += meta_len(m);
        }
    }
}

/// Reusable scratch buffers for zero-allocation per-block Move construction & walking.
#[derive(Default)]
pub struct MoveScratch {
    // M1 construction scratch
    pub run_lens: Vec<u32>,
    pub run_bytes: Vec<u8>,
    pub run_starts: Vec<u32>,
    pub by_dst_idx: Vec<u32>,
    pub by_dst_row: Vec<u32>,
    // Doubling scratch
    pub first_child: Vec<u32>,
    pub tmp_db: Vec<u32>,
    pub tmp_doff: Vec<u32>,
    pub out_len: Vec<u32>,
    pub out_word: Vec<u64>,
    pub out_word16: Vec<[u64; 2]>,
    // Balancing scratch
    pub bal_len: Vec<u32>,
    pub bal_word: Vec<u64>,
    pub bal_tmp_db: Vec<u32>,
    pub bal_tmp_doff: Vec<u32>,
    pub bal_first_child: Vec<u32>,
    // Guard & multi-lane walk scratch
    pub starts_m1: Vec<u32>,
    pub starts_mk: Vec<u32>,
    pub guards: Vec<GuardEntry>,
    pub marked_bands: Vec<usize>,
    pub lane_bufs: Vec<Vec<u8>>,
}

impl MoveScratch {
    pub fn tracked_bytes(&self) -> usize {
        self.run_lens.capacity() * 4
            + self.run_bytes.capacity()
            + self.run_starts.capacity() * 4
            + self.by_dst_idx.capacity() * 4
            + self.by_dst_row.capacity() * 4
            + self.first_child.capacity() * 4
            + self.tmp_db.capacity() * 4
            + self.tmp_doff.capacity() * 4
            + self.out_len.capacity() * 4
            + self.out_word.capacity() * 8
            + self.out_word16.capacity() * 16
            + self.bal_len.capacity() * 4
            + self.bal_word.capacity() * 8
            + self.bal_tmp_db.capacity() * 4
            + self.bal_tmp_doff.capacity() * 4
            + self.bal_first_child.capacity() * 4
            + self.starts_m1.capacity() * 4
            + self.starts_mk.capacity() * 4
            + self.guards.capacity() * std::mem::size_of::<GuardEntry>()
            + self.marked_bands.capacity() * std::mem::size_of::<usize>()
            + self.lane_bufs.iter().map(|v| v.capacity()).sum::<usize>()
    }
}

#[derive(Clone, Copy, Debug)]
pub struct GuardEntry {
    pub band: u32,
    pub off: u32,
    pub lane: u8,
    pub rem: u8,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct BalanceStats {
    pub initial_bands: usize,
    pub final_bands: usize,
    pub rounds: usize,
    pub splits: usize,
    pub max_covered_after: usize,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct RelinkStats {
    pub steps_2a: u64,
    pub steps_2b: u64,
}

/// Build `M_1 = Move(LF)` in O(r) time directly from `mibz2::runs::Runs::records()` (CAP=127 records).
/// Merges adjacent same-byte CAP=127 records into maximal L-runs, counting-sorts by destination
/// byte `c`, and links `(dest_band, dest_off)` in a single O(r) two-pointer pass.
pub fn build_m1_from_runs(records: &[u16], n: usize, out: &mut MoveK, s: &mut MoveScratch) {
    s.run_lens.clear();
    s.run_bytes.clear();
    let mut byte_cnt = [0u32; 256];
    let mut run_cnt = [0u32; 256];

    let mut cur_c = 256u16;
    let mut cur_len = 0u32;
    for &rec in records {
        let c = rec >> 8;
        let len = (rec & 0xFF) as u32;
        if c == cur_c {
            cur_len += len;
        } else {
            if cur_len > 0 {
                let b = cur_c as u8;
                s.run_lens.push(cur_len);
                s.run_bytes.push(b);
                byte_cnt[b as usize] += cur_len;
                run_cnt[b as usize] += 1;
            }
            cur_c = c;
            cur_len = len;
        }
    }
    if cur_len > 0 {
        let b = cur_c as u8;
        s.run_lens.push(cur_len);
        s.run_bytes.push(b);
        byte_cnt[b as usize] += cur_len;
        run_cnt[b as usize] += 1;
    }

    finish_m1_from_maximal(n, &byte_cnt, &run_cnt, out, s);
}

/// Build `M_1 = Move(LF)` directly from raw `ll: &[u8]` (for exhaustive tests and Column blocks).
pub fn build_m1_from_ll(ll: &[u8], out: &mut MoveK, s: &mut MoveScratch) {
    let n = ll.len();
    s.run_lens.clear();
    s.run_bytes.clear();
    let mut byte_cnt = [0u32; 256];
    let mut run_cnt = [0u32; 256];

    let mut i = 0;
    while i < n {
        let c = ll[i];
        let mut j = i + 1;
        while j < n && ll[j] == c {
            j += 1;
        }
        let len = (j - i) as u32;
        s.run_lens.push(len);
        s.run_bytes.push(c);
        byte_cnt[c as usize] += len;
        run_cnt[c as usize] += 1;
        i = j;
    }

    finish_m1_from_maximal(n, &byte_cnt, &run_cnt, out, s);
}

fn finish_m1_from_maximal(
    n: usize,
    byte_cnt: &[u32; 256],
    run_cnt: &[u32; 256],
    out: &mut MoveK,
    s: &mut MoveScratch,
) {
    let r = s.run_lens.len();
    out.n = n;
    out.k = 1;
    out.bands.clear();
    if r == 0 {
        return;
    }

    // Exclusive prefix sums for F-bucket row starts and destination-order counting sort.
    let mut dst_row_cur = [0u32; 256];
    let mut dst_pos_cur = [0u32; 256];
    let mut acc_row = 0u32;
    let mut acc_pos = 0u32;
    for c in 0..256 {
        dst_row_cur[c] = acc_row;
        dst_pos_cur[c] = acc_pos;
        acc_row += byte_cnt[c];
        acc_pos += run_cnt[c];
    }
    debug_assert_eq!(acc_row as usize, n);
    debug_assert_eq!(acc_pos as usize, r);

    s.run_starts.clear();
    s.run_starts.reserve(r);
    s.by_dst_idx.resize(r, 0);
    s.by_dst_row.resize(r, 0);

    let mut src_acc = 0u32;
    for j in 0..r {
        let len = s.run_lens[j];
        let c = s.run_bytes[j] as usize;
        s.run_starts.push(src_acc);
        src_acc += len;

        let p = dst_pos_cur[c] as usize;
        dst_pos_cur[c] += 1;
        let dr = dst_row_cur[c];
        dst_row_cur[c] += len;
        s.by_dst_idx[p] = j as u32;
        s.by_dst_row[p] = dr;
    }
    debug_assert_eq!(src_acc as usize, n);

    out.bands.resize(r, Band16::default());
    // Single O(r) two-pointer merge: `by_dst_row` is strictly increasing, `run_starts` is strictly increasing.
    let mut src_i = 0usize;
    for p in 0..r {
        let j = s.by_dst_idx[p] as usize;
        let dr = s.by_dst_row[p];
        while src_i + 1 < r && s.run_starts[src_i + 1] <= dr {
            src_i += 1;
        }
        let doff = dr - s.run_starts[src_i];
        let len = s.run_lens[j];
        let c = s.run_bytes[j] as u64;
        out.bands[j] = Band16 {
            meta: pack_meta(len, doff, src_i as u32),
            word: c,
        };
    }
}

/// Theorem 1: Compose `M_{2k} = M_k o M_k` in O(r_{2k}) time via child-pointer relinking.
/// Works for k in {1, 2, 4} (producing k_out in {2, 4, 8}).
/// Words are maintained in forward little-endian output order: `(w_j << (8*k)) | w_b`.
pub fn double_move(src: &MoveK, dst: &mut MoveK, s: &mut MoveScratch) -> RelinkStats {
    debug_assert!(src.k == 1 || src.k == 2 || src.k == 4);
    let k = src.k;
    let shift = (k * 8) as u32;
    let m = src.bands.len();

    dst.n = src.n;
    dst.k = k * 2;
    dst.bands.clear();
    if m == 0 {
        return RelinkStats::default();
    }

    s.first_child.clear();
    s.first_child.reserve(m + 1);
    s.out_len.clear();
    s.out_word.clear();
    s.tmp_db.clear();
    s.tmp_doff.clear();

    // Reserve ~1.5x current bands to minimize reallocation.
    let est = m + (m >> 1);
    if s.out_len.capacity() < est {
        s.out_len.reserve(est - s.out_len.len());
        s.out_word.reserve(est - s.out_word.len());
        s.tmp_db.reserve(est - s.tmp_db.len());
        s.tmp_doff.reserve(est - s.tmp_doff.len());
    }

    // Pass 1: Run-space interval composition (zero sorting, zero O(n) array).
    let src_bands = &src.bands;
    for j in 0..m {
        s.first_child.push(s.out_len.len() as u32);
        let ej = src_bands[j];
        let mut rem = meta_len(ej.meta);
        let mut b = meta_dest_band(ej.meta);
        let mut off = meta_dest_off(ej.meta);
        let wj_shifted = ej.word << shift;

        while rem > 0 {
            let eb = src_bands[b];
            let blen = meta_len(eb.meta);
            let avail = blen - off;
            let take = rem.min(avail);

            s.out_len.push(take);
            s.out_word.push(wj_shifted | eb.word);
            s.tmp_db.push(meta_dest_band(eb.meta) as u32);
            s.tmp_doff.push(meta_dest_off(eb.meta) + off);

            rem -= take;
            off = 0;
            b += 1;
        }
    }
    s.first_child.push(s.out_len.len() as u32);

    // Pass 2: Zero-sort child-pointer relinking.
    let m2 = s.out_len.len();
    dst.bands.reserve(m2);
    let mut steps_2a = 0u64;
    let mut steps_2b = 0u64;
    for e in 0..m2 {
        let mut db = s.tmp_db[e] as usize;
        let mut doff = s.tmp_doff[e];
        loop {
            let blen = meta_len(src_bands[db].meta);
            if doff < blen {
                break;
            }
            doff -= blen;
            db += 1;
            steps_2a += 1;
        }
        let mut c = s.first_child[db] as usize;
        loop {
            let clen = s.out_len[c];
            if doff < clen {
                break;
            }
            doff -= clen;
            c += 1;
            steps_2b += 1;
        }
        dst.bands.push(Band16 {
            meta: pack_meta(s.out_len[e], doff, c as u32),
            word: s.out_word[e],
        });
    }

    RelinkStats { steps_2a, steps_2b }
}

/// Theorem 1 for k = 8 -> 16: Compose `M_16 = M_8 o M_8` into `Move16` (`[u64; 2]` forward LE words).
/// In little-endian memory order, `[w_b, w_j]` puts `w_b` at bytes `0..8` (lower output addresses)
/// and `w_j` at bytes `8..16` (higher output addresses), matching forward output order with zero bswap.
pub fn double_move_8_to_16(src: &MoveK, dst: &mut Move16, s: &mut MoveScratch) -> RelinkStats {
    debug_assert_eq!(src.k, 8);
    let m = src.bands.len();
    dst.n = src.n;
    dst.nav.clear();
    dst.words.clear();
    if m == 0 {
        return RelinkStats::default();
    }

    s.first_child.clear();
    s.first_child.reserve(m + 1);
    s.out_len.clear();
    s.out_word16.clear();
    s.tmp_db.clear();
    s.tmp_doff.clear();

    let src_bands = &src.bands;
    for j in 0..m {
        s.first_child.push(s.out_len.len() as u32);
        let ej = src_bands[j];
        let mut rem = meta_len(ej.meta);
        let mut b = meta_dest_band(ej.meta);
        let mut off = meta_dest_off(ej.meta);
        let wj = ej.word;

        while rem > 0 {
            let eb = src_bands[b];
            let blen = meta_len(eb.meta);
            let take = rem.min(blen - off);
            s.out_len.push(take);
            // Bytes 0..8 = eb.word (further along LF = earlier in output),
            // Bytes 8..16 = ej.word (closer to start of step = later in output).
            s.out_word16.push([eb.word, wj]);
            s.tmp_db.push(meta_dest_band(eb.meta) as u32);
            s.tmp_doff.push(meta_dest_off(eb.meta) + off);
            rem -= take;
            off = 0;
            b += 1;
        }
    }
    s.first_child.push(s.out_len.len() as u32);

    let m2 = s.out_len.len();
    dst.nav.reserve(m2);
    dst.words.reserve(m2);
    let mut steps_2a = 0u64;
    let mut steps_2b = 0u64;
    for e in 0..m2 {
        let mut db = s.tmp_db[e] as usize;
        let mut doff = s.tmp_doff[e];
        loop {
            let blen = meta_len(src_bands[db].meta);
            if doff < blen {
                break;
            }
            doff -= blen;
            db += 1;
            steps_2a += 1;
        }
        let mut c = s.first_child[db] as usize;
        loop {
            let clen = s.out_len[c];
            if doff < clen {
                break;
            }
            doff -= clen;
            c += 1;
            steps_2b += 1;
        }
        dst.nav.push(pack_meta(s.out_len[e], doff, c as u32));
        dst.words.push(s.out_word16[e]);
    }

    RelinkStats { steps_2a, steps_2b }
}

/// Exact Nishimoto-Tabei d-balancing for fixed-depth `MoveK` (bijection q^k, overlap multiplicity = 1).
/// Splits any band whose destination interval spans >= 2*d target bands (strictly >= 2*d source starts)
/// into chunks of at most d target bands, relinking via child pointers until every band spans < 2*d.
/// Requires `d >= 2`.
pub fn balance_move(m: &mut MoveK, d: usize, s: &mut MoveScratch) -> BalanceStats {
    assert!(d >= 2, "balance_move requires d >= 2");
    let initial_bands = m.bands.len();
    if initial_bands == 0 {
        return BalanceStats::default();
    }
    let threshold = 2 * d;
    let mut rounds = 0usize;
    let mut total_splits = 0usize;

    loop {
        let cur_m = m.bands.len();
        let mut round_splits = 0usize;
        s.bal_first_child.clear();
        s.bal_first_child.reserve(cur_m + 1);
        s.bal_len.clear();
        s.bal_word.clear();
        s.bal_tmp_db.clear();
        s.bal_tmp_doff.clear();

        for j in 0..cur_m {
            s.bal_first_child.push(s.bal_len.len() as u32);
            let ej = m.bands[j];
            let jlen = meta_len(ej.meta);
            let db0 = meta_dest_band(ej.meta);
            let doff0 = meta_dest_off(ej.meta);

            // Count how many target bands `J_j` touches (`db0 .. db0 + spanned`).
            let mut rem = jlen;
            let mut b = db0;
            let mut off = doff0;
            let mut spanned = 0usize;
            while rem > 0 {
                let blen = meta_len(m.bands[b].meta);
                let take = rem.min(blen - off);
                rem -= take;
                off = 0;
                b += 1;
                spanned += 1;
            }

            if spanned <= threshold {
                s.bal_len.push(jlen);
                s.bal_word.push(ej.word);
                s.bal_tmp_db.push(db0 as u32);
                s.bal_tmp_doff.push(doff0);
            } else {
                // Split into pieces covering at most `d` target bands each.
                let mut rem = jlen;
                let mut b = db0;
                let mut off = doff0;
                let mut pieces = 0usize;
                while rem > 0 {
                    let piece_db = b;
                    let piece_doff = off;
                    let mut piece_len = 0u32;
                    let mut count = 0usize;
                    while rem > 0 && count < d {
                        let blen = meta_len(m.bands[b].meta);
                        let take = rem.min(blen - off);
                        piece_len += take;
                        rem -= take;
                        off = 0;
                        b += 1;
                        count += 1;
                    }
                    s.bal_len.push(piece_len);
                    s.bal_word.push(ej.word);
                    s.bal_tmp_db.push(piece_db as u32);
                    s.bal_tmp_doff.push(piece_doff);
                    pieces += 1;
                }
                round_splits += pieces - 1;
            }
        }
        s.bal_first_child.push(s.bal_len.len() as u32);

        if round_splits == 0 {
            break;
        }
        rounds += 1;
        total_splits += round_splits;

        // Relink `(bal_tmp_db, bal_tmp_doff)` into the newly split band indices.
        let new_m = s.bal_len.len();
        m.bands.clear();
        m.bands.reserve(new_m);
        for e in 0..new_m {
            let db = s.bal_tmp_db[e] as usize;
            let mut doff = s.bal_tmp_doff[e];
            let mut c = s.bal_first_child[db] as usize;
            loop {
                let clen = s.bal_len[c];
                if doff < clen {
                    break;
                }
                doff -= clen;
                c += 1;
            }
            m.bands.push(Band16 {
                meta: pack_meta(s.bal_len[e], doff, c as u32),
                word: s.bal_word[e],
            });
        }
    }

    // Verify post-condition: max target bands spanned across all bands.
    let mut max_covered_after = 0usize;
    for j in 0..m.bands.len() {
        let ej = m.bands[j];
        let mut rem = meta_len(ej.meta);
        let mut b = meta_dest_band(ej.meta);
        let mut off = meta_dest_off(ej.meta);
        let mut spanned = 0usize;
        while rem > 0 {
            let blen = meta_len(m.bands[b].meta);
            let take = rem.min(blen - off);
            rem -= take;
            off = 0;
            b += 1;
            spanned += 1;
        }
        if spanned > max_covered_after {
            max_covered_after = spanned;
        }
    }
    debug_assert!(max_covered_after <= threshold);

    BalanceStats {
        initial_bands,
        final_bands: m.bands.len(),
        rounds,
        splits: total_splits,
        max_covered_after,
    }
}

/// Single-lane walk of `MoveK` (exact for ALL finite bijections, including periodic/multicycle).
/// Writes exact forward-ordered bytes matching `mibz2::bwt::walk_back` into `out`.
/// Returns total fast-forward steps executed during the walk.
pub fn walk_fixed_1lane(
    mk: &MoveK,
    m1: &MoveK,
    orig_ptr: u32,
    out: &mut Vec<u8>,
    s: &mut MoveScratch,
) -> u64 {
    let n = mk.n;
    let k = mk.k;
    out.clear();
    if n == 0 {
        return 0;
    }
    out.resize(n, 0);

    mk.compute_starts(&mut s.starts_mk);
    let (mut b, mut off) = mk.locate_row(orig_ptr as usize, &s.starts_mk);
    let bands = &mk.bands;
    let mut pos = n;
    let mut ff_total = 0u64;

    let full_steps = n / k;
    match k {
        1 => {
            for _ in 0..full_steps {
                let entry = bands[b];
                pos -= 1;
                out[pos] = entry.word as u8;
                let mut nb = meta_dest_band(entry.meta);
                let mut noff = meta_dest_off(entry.meta) + off;
                loop {
                    let nlen = meta_len(bands[nb].meta);
                    if noff < nlen {
                        break;
                    }
                    noff -= nlen;
                    nb += 1;
                    ff_total += 1;
                }
                b = nb;
                off = noff;
            }
        }
        2 => {
            for _ in 0..full_steps {
                let entry = bands[b];
                pos -= 2;
                let bytes = (entry.word as u16).to_le_bytes();
                out[pos..pos + 2].copy_from_slice(&bytes);
                let mut nb = meta_dest_band(entry.meta);
                let mut noff = meta_dest_off(entry.meta) + off;
                loop {
                    let nlen = meta_len(bands[nb].meta);
                    if noff < nlen {
                        break;
                    }
                    noff -= nlen;
                    nb += 1;
                    ff_total += 1;
                }
                b = nb;
                off = noff;
            }
        }
        4 => {
            for _ in 0..full_steps {
                let entry = bands[b];
                pos -= 4;
                let bytes = (entry.word as u32).to_le_bytes();
                out[pos..pos + 4].copy_from_slice(&bytes);
                let mut nb = meta_dest_band(entry.meta);
                let mut noff = meta_dest_off(entry.meta) + off;
                loop {
                    let nlen = meta_len(bands[nb].meta);
                    if noff < nlen {
                        break;
                    }
                    noff -= nlen;
                    nb += 1;
                    ff_total += 1;
                }
                b = nb;
                off = noff;
            }
        }
        8 => {
            for _ in 0..full_steps {
                let entry = bands[b];
                pos -= 8;
                let bytes = entry.word.to_le_bytes();
                out[pos..pos + 8].copy_from_slice(&bytes);
                let mut nb = meta_dest_band(entry.meta);
                let mut noff = meta_dest_off(entry.meta) + off;
                loop {
                    let nlen = meta_len(bands[nb].meta);
                    if noff < nlen {
                        break;
                    }
                    noff -= nlen;
                    nb += 1;
                    ff_total += 1;
                }
                b = nb;
                off = noff;
            }
        }
        _ => unreachable!("unsupported k={k}"),
    }

    // Remainder `n % k` bytes via M_1 from exact current row `starts_mk[b] + off`.
    if pos > 0 {
        let cur_row = s.starts_mk[b] as usize + off as usize;
        m1.compute_starts(&mut s.starts_m1);
        let (mut b1, mut off1) = m1.locate_row(cur_row, &s.starts_m1);
        let bands1 = &m1.bands;
        while pos > 0 {
            let e1 = bands1[b1];
            pos -= 1;
            out[pos] = e1.word as u8;
            let mut nb = meta_dest_band(e1.meta);
            let mut noff = meta_dest_off(e1.meta) + off1;
            loop {
                let nlen = meta_len(bands1[nb].meta);
                if noff < nlen {
                    break;
                }
                noff -= nlen;
                nb += 1;
            }
            b1 = nb;
            off1 = noff;
        }
    }

    ff_total
}

/// Lookup a guard hit in the small `guards` list (called ONLY on the 0.1% cold `HAS_GUARD` bands).
#[cold]
#[inline(never)]
pub(crate) fn find_guard(guards: &[GuardEntry], band: u32, off: u32) -> Option<(u8, u8)> {
    for g in guards {
        if g.band == band && g.off == off {
            return Some((g.lane, g.rem));
        }
    }
    None
}

/// Helper: repeat a period-`m` suffix `out[n - m .. n]` backward to fill `out[0 .. n]`
/// (identical to `mibz2::bwt::repeat_cycle` for periodic / multicycle BWT blocks).
pub fn repeat_cycle_suffix(out: &mut [u8], period: usize) {
    let n = out.len();
    if period >= n || period == 0 {
        return;
    }
    // `out[n - period .. n]` holds the complete cycle in forward output order.
    // Fill `out[0 .. n - period]` from right to left by repeating that period.
    let mut filled = period;
    while filled < n {
        let copy = filled.min(n - filled);
        let src_start = n - copy;
        let dst_start = n - filled - copy;
        out.copy_within(src_start..src_start + copy, dst_start);
        filled += copy;
    }
}

/// Build pairwise-disjoint `k`-successor guard sets `G_0..G_{actual_l-1}` (Theorem 2).
/// Guarantees every pair of kept start rows is separated by >= k steps under `q = LF`,
/// so NO step of depth <= k can cross two start rows.
/// Returns `None` if the orbit of `orig_ptr` has period < k (caller falls back to 1-lane).
#[allow(clippy::too_many_arguments)]
pub(crate) fn setup_guards(
    n: usize,
    k: usize,
    m1: &MoveK,
    starts_m1: &[u32],
    starts_mk: &[u32],
    orig_ptr: u32,
    max_lanes: usize,
    guards_out: &mut Vec<GuardEntry>,
) -> Option<Vec<(usize, usize, u32)>> {
    guards_out.clear();
    if n < 2 * k || max_lanes <= 1 {
        return None;
    }
    let want_l = max_lanes.min(n / (2 * k)).max(1);
    if want_l <= 1 {
        return None;
    }

    // Candidate start rows: lane 0 = orig_ptr, others evenly spaced across [0, n).
    let mut candidates = Vec::with_capacity(want_l);
    candidates.push(orig_ptr as usize);
    let stride = n / want_l;
    for i in 1..want_l {
        let r = (orig_ptr as usize + i * stride) % n;
        if !candidates.contains(&r) {
            candidates.push(r);
        }
    }

    // Walk `k` steps along `M_1` from each candidate; drop any candidate (except lane 0)
    // whose k-step forward guard set collides with an already-accepted guard set.
    let mut accepted_starts: Vec<(usize, usize, u32)> = Vec::with_capacity(candidates.len());
    let mut guard_rows: Vec<usize> = Vec::with_capacity(candidates.len() * k);
    let mut tmp_rows: Vec<usize> = Vec::with_capacity(k);

    for (cand_idx, &start_row) in candidates.iter().enumerate() {
        tmp_rows.clear();
        let (mut b1, mut off1) = m1.locate_row(start_row, starts_m1);
        let mut cur_row = start_row;
        let mut collision = false;
        for step in 0..k {
            if tmp_rows.contains(&cur_row) {
                // Orbit period < k!
                if cand_idx == 0 {
                    return None;
                }
                collision = true;
                break;
            }
            if guard_rows.contains(&cur_row) {
                collision = true;
                break;
            }
            tmp_rows.push(cur_row);
            if step + 1 < k {
                let (nb, noff, _, _) = m1.step_one(b1, off1);
                b1 = nb;
                off1 = noff;
                cur_row = starts_m1[b1] as usize + off1 as usize;
            }
        }
        if collision {
            if cand_idx == 0 {
                return None;
            }
            continue;
        }
        // Also check that no accepted start is within < k steps BEFORE `start_row`?
        // Wait: if an accepted start `s_a` had `q^t(s_a) = start_row` for `1 <= t < k`,
        // then `start_row` WOULD ALREADY BE in `guard_rows` (since `G_a` contains `q^0..q^{k-1}(s_a)`),
        // which we ALREADY checked above! And if `q^t(start_row) = s_a` for `1 <= t < k`,
        // then `s_a` is in `guard_rows` (`step = 0` of `G_a`), which we ALSO checked above!
        // Therefore ALL pairs of accepted starts are separated by >= k in BOTH directions!
        let lane_id = accepted_starts.len() as u8;
        let (bk, offk) = {
            let idx = starts_mk.partition_point(|&st| (st as usize) <= start_row) - 1;
            (idx, (start_row - starts_mk[idx] as usize) as u32)
        };
        accepted_starts.push((start_row, bk, offk));
        for (rem, &row) in tmp_rows.iter().enumerate() {
            guard_rows.push(row);
            let idx = starts_mk.partition_point(|&st| (st as usize) <= row) - 1;
            let off = (row - starts_mk[idx] as usize) as u32;
            guards_out.push(GuardEntry {
                band: idx as u32,
                off,
                lane: lane_id,
                rem: rem as u8,
            });
        }
    }

    if accepted_starts.len() <= 1 {
        return None;
    }
    Some(accepted_starts)
}

/// Theorem 2: Exact L-lane sentinel walk of `MoveK` (k in {1, 2, 4, 8}) with zero band splits,
/// zero inverse map, zero tail loop, and exact periodic/multicycle semantics.
/// Temporarily sets `GUARD_BIT` on <= L*k bands and restores them cleanly before returning.
pub fn walk_fixed_multilane<const L: usize>(
    mk: &mut MoveK,
    m1: &MoveK,
    orig_ptr: u32,
    out: &mut Vec<u8>,
    s: &mut MoveScratch,
) -> u64 {
    let n = mk.n;
    let k = mk.k;
    if L <= 1 || n < 4 * L * k {
        return walk_fixed_1lane(mk, m1, orig_ptr, out, s);
    }

    m1.compute_starts(&mut s.starts_m1);
    mk.compute_starts(&mut s.starts_mk);

    let Some(starts) = setup_guards(
        n,
        k,
        m1,
        &s.starts_m1,
        &s.starts_mk,
        orig_ptr,
        L,
        &mut s.guards,
    ) else {
        return walk_fixed_1lane(mk, m1, orig_ptr, out, s);
    };

    let actual_l = starts.len();
    // Mark HAS_GUARD bit 63 on each guard's band (O(L*k), zero splits).
    s.marked_bands.clear();
    for g in &s.guards {
        let bi = g.band as usize;
        if !meta_has_guard(mk.bands[bi].meta) {
            mk.bands[bi].meta |= GUARD_BIT;
            s.marked_bands.push(bi);
        }
    }

    let init_slab = (n / actual_l * 2 + 4096).min(n + 64) + k;
    if s.lane_bufs.len() < actual_l {
        s.lane_bufs.resize_with(actual_l, Vec::new);
    }
    let mut lane_pos = [0usize; L];
    for (buf, pos) in s
        .lane_bufs
        .iter_mut()
        .zip(lane_pos.iter_mut())
        .take(actual_l)
    {
        buf.resize(init_slab, 0);
        *pos = init_slab;
    }

    let mut cur_b = [0usize; L];
    let mut cur_off = [0u32; L];
    let mut active = [false; L];
    let mut end_lane = [0u8; L];
    let mut active_count = actual_l;

    for m in 0..actual_l {
        cur_b[m] = starts[m].1;
        cur_off[m] = starts[m].2;
        active[m] = true;
    }

    let bands = &mk.bands;
    let guards = &s.guards;
    let mut ff_total = 0u64;

    // Interleaved L-lane walk into backward-filled per-lane slabs (zero byte-reversal, 1-memcpy stitch).
    while active_count > 0 {
        for m in 0..actual_l {
            if !active[m] {
                continue;
            }
            let b = cur_b[m];
            let off = cur_off[m];
            let entry = bands[b];
            let word = entry.word;

            if lane_pos[m] < k {
                let buf = &mut s.lane_bufs[m];
                let old_len = buf.len();
                let used = old_len - lane_pos[m];
                let add = old_len.max(4096);
                let new_len = old_len + add;
                buf.resize(new_len, 0);
                buf.copy_within(lane_pos[m]..old_len, new_len - used);
                lane_pos[m] = new_len - used;
            }
            let lp = lane_pos[m] - k;
            lane_pos[m] = lp;
            let buf = &mut s.lane_bufs[m];
            match k {
                1 => buf[lp] = word as u8,
                2 => buf[lp..lp + 2].copy_from_slice(&(word as u16).to_le_bytes()),
                4 => buf[lp..lp + 4].copy_from_slice(&(word as u32).to_le_bytes()),
                8 => buf[lp..lp + 8].copy_from_slice(&word.to_le_bytes()),
                _ => unreachable!(),
            }

            let mut nb = meta_dest_band(entry.meta);
            let mut noff = meta_dest_off(entry.meta) + off;
            let mut nmeta = bands[nb].meta;
            while noff >= meta_len(nmeta) {
                noff -= meta_len(nmeta);
                nb += 1;
                nmeta = bands[nb].meta;
                ff_total += 1;
            }

            cur_b[m] = nb;
            cur_off[m] = noff;

            if meta_has_guard(nmeta) {
                if let Some((hit_lane, rem)) = find_guard(guards, nb as u32, noff) {
                    // Discard `rem` overshot bytes at the LOW end (`lane_pos[m] .. lane_pos[m] + rem`).
                    lane_pos[m] += rem as usize;
                    end_lane[m] = hit_lane;
                    active[m] = false;
                    active_count -= 1;
                }
            }
        }
    }

    for &bi in &s.marked_bands {
        mk.bands[bi].meta &= !GUARD_BIT;
    }

    out.clear();
    out.resize(n, 0);
    let mut pos = n;
    let mut lane = 0usize;
    let mut visited = [false; L];
    let mut emitted = 0usize;
    while !visited[lane] && pos > 0 {
        visited[lane] = true;
        let slice = &s.lane_bufs[lane][lane_pos[lane]..];
        let take = slice.len().min(pos);
        pos -= take;
        out[pos..pos + take].copy_from_slice(&slice[slice.len() - take..]);
        emitted += take;
        lane = end_lane[lane] as usize;
    }

    if emitted < n {
        repeat_cycle_suffix(out, emitted);
    }

    ff_total
}

/// Multi-lane sentinel walk over `SoaMoveK` (split `nav: [u64]` + `words: [u64]`, 8 navs/cache line).
pub fn walk_soa_multilane<const L: usize>(
    mk: &mut SoaMoveK,
    m1: &MoveK,
    orig_ptr: u32,
    out: &mut Vec<u8>,
    s: &mut MoveScratch,
) -> u64 {
    let n = mk.n;
    let k = mk.k;
    if L <= 1 || n < 4 * L * k {
        out.clear();
        if n == 0 {
            return 0;
        }
        out.resize(n, 0);
        mk.compute_starts(&mut s.starts_mk);
        let idx = s
            .starts_mk
            .partition_point(|&st| (st as usize) <= orig_ptr as usize)
            - 1;
        let mut b = idx;
        let mut off = (orig_ptr as usize - s.starts_mk[idx] as usize) as u32;
        let nav = &mk.nav;
        let words = &mk.words;
        let mut pos = n;
        let mut ff_total = 0u64;
        for _ in 0..(n / k) {
            let meta = nav[b];
            let word = words[b];
            pos -= k;
            match k {
                1 => out[pos] = word as u8,
                2 => out[pos..pos + 2].copy_from_slice(&(word as u16).to_le_bytes()),
                4 => out[pos..pos + 4].copy_from_slice(&(word as u32).to_le_bytes()),
                8 => out[pos..pos + 8].copy_from_slice(&word.to_le_bytes()),
                _ => unreachable!(),
            }
            let mut nb = meta_dest_band(meta);
            let mut noff = meta_dest_off(meta) + off;
            loop {
                let nlen = meta_len(nav[nb]);
                if noff < nlen {
                    break;
                }
                noff -= nlen;
                nb += 1;
                ff_total += 1;
            }
            b = nb;
            off = noff;
        }
        if pos > 0 {
            let cur_row = s.starts_mk[b] as usize + off as usize;
            m1.compute_starts(&mut s.starts_m1);
            let (mut b1, mut off1) = m1.locate_row(cur_row, &s.starts_m1);
            while pos > 0 {
                let e1 = m1.bands[b1];
                pos -= 1;
                out[pos] = e1.word as u8;
                let (nb, noff, _, _) = m1.step_one(b1, off1);
                b1 = nb;
                off1 = noff;
            }
        }
        return ff_total;
    }

    m1.compute_starts(&mut s.starts_m1);
    mk.compute_starts(&mut s.starts_mk);
    let Some(starts) = setup_guards(
        n,
        k,
        m1,
        &s.starts_m1,
        &s.starts_mk,
        orig_ptr,
        L,
        &mut s.guards,
    ) else {
        return walk_soa_multilane::<1>(mk, m1, orig_ptr, out, s);
    };

    let actual_l = starts.len();
    s.marked_bands.clear();
    for g in &s.guards {
        let bi = g.band as usize;
        if !meta_has_guard(mk.nav[bi]) {
            mk.nav[bi] |= GUARD_BIT;
            s.marked_bands.push(bi);
        }
    }

    let init_slab = (n / actual_l * 2 + 4096).min(n + 64) + k;
    if s.lane_bufs.len() < actual_l {
        s.lane_bufs.resize_with(actual_l, Vec::new);
    }
    let mut lane_pos = [0usize; L];
    for (buf, pos) in s
        .lane_bufs
        .iter_mut()
        .zip(lane_pos.iter_mut())
        .take(actual_l)
    {
        buf.resize(init_slab, 0);
        *pos = init_slab;
    }

    let mut cur_b = [0usize; L];
    let mut cur_off = [0u32; L];
    let mut active = [false; L];
    let mut end_lane = [0u8; L];
    let mut active_count = actual_l;

    for m in 0..actual_l {
        cur_b[m] = starts[m].1;
        cur_off[m] = starts[m].2;
        active[m] = true;
    }

    let nav = &mk.nav;
    let words = &mk.words;
    let guards = &s.guards;
    let mut ff_total = 0u64;

    while active_count > 0 {
        for m in 0..actual_l {
            if !active[m] {
                continue;
            }
            let b = cur_b[m];
            let off = cur_off[m];
            let meta = nav[b];
            let word = words[b];

            if lane_pos[m] < k {
                let buf = &mut s.lane_bufs[m];
                let old_len = buf.len();
                let used = old_len - lane_pos[m];
                let add = old_len.max(4096);
                let new_len = old_len + add;
                buf.resize(new_len, 0);
                buf.copy_within(lane_pos[m]..old_len, new_len - used);
                lane_pos[m] = new_len - used;
            }
            let lp = lane_pos[m] - k;
            lane_pos[m] = lp;
            let buf = &mut s.lane_bufs[m];
            match k {
                1 => buf[lp] = word as u8,
                2 => buf[lp..lp + 2].copy_from_slice(&(word as u16).to_le_bytes()),
                4 => buf[lp..lp + 4].copy_from_slice(&(word as u32).to_le_bytes()),
                8 => buf[lp..lp + 8].copy_from_slice(&word.to_le_bytes()),
                _ => unreachable!(),
            }

            let mut nb = meta_dest_band(meta);
            let mut noff = meta_dest_off(meta) + off;
            let mut nmeta = nav[nb];
            while noff >= meta_len(nmeta) {
                noff -= meta_len(nmeta);
                nb += 1;
                nmeta = nav[nb];
                ff_total += 1;
            }

            cur_b[m] = nb;
            cur_off[m] = noff;

            if meta_has_guard(nmeta) {
                if let Some((hit_lane, rem)) = find_guard(guards, nb as u32, noff) {
                    lane_pos[m] += rem as usize;
                    end_lane[m] = hit_lane;
                    active[m] = false;
                    active_count -= 1;
                }
            }
        }
    }

    for &bi in &s.marked_bands {
        mk.nav[bi] &= !GUARD_BIT;
    }

    out.clear();
    out.resize(n, 0);
    let mut pos = n;
    let mut lane = 0usize;
    let mut visited = [false; L];
    let mut emitted = 0usize;
    while !visited[lane] && pos > 0 {
        visited[lane] = true;
        let slice = &s.lane_bufs[lane][lane_pos[lane]..];
        let take = slice.len().min(pos);
        pos -= take;
        out[pos..pos + take].copy_from_slice(&slice[slice.len() - take..]);
        emitted += take;
        lane = end_lane[lane] as usize;
    }
    if emitted < n {
        repeat_cycle_suffix(out, emitted);
    }

    ff_total
}

/// Multi-lane sentinel walk of `Move16` (16 bytes/step inline `[u64; 2]`).
pub fn walk_move16_multilane<const L: usize>(
    m16: &mut Move16,
    m1: &MoveK,
    orig_ptr: u32,
    out: &mut Vec<u8>,
    s: &mut MoveScratch,
) -> u64 {
    let n = m16.n;
    const K: usize = 16;
    if L <= 1 || n < 4 * L * K {
        out.clear();
        if n == 0 {
            return 0;
        }
        out.resize(n, 0);
        m16.compute_starts(&mut s.starts_mk);
        let idx = s
            .starts_mk
            .partition_point(|&st| (st as usize) <= orig_ptr as usize)
            - 1;
        let mut b = idx;
        let mut off = (orig_ptr as usize - s.starts_mk[idx] as usize) as u32;
        let nav = &m16.nav;
        let words = &m16.words;
        let mut pos = n;
        let mut ff_total = 0u64;
        for _ in 0..(n / K) {
            let meta = nav[b];
            let w = words[b];
            pos -= K;
            out[pos..pos + 8].copy_from_slice(&w[0].to_le_bytes());
            out[pos + 8..pos + 16].copy_from_slice(&w[1].to_le_bytes());
            let mut nb = meta_dest_band(meta);
            let mut noff = meta_dest_off(meta) + off;
            loop {
                let nlen = meta_len(nav[nb]);
                if noff < nlen {
                    break;
                }
                noff -= nlen;
                nb += 1;
                ff_total += 1;
            }
            b = nb;
            off = noff;
        }
        if pos > 0 {
            let cur_row = s.starts_mk[b] as usize + off as usize;
            m1.compute_starts(&mut s.starts_m1);
            let (mut b1, mut off1) = m1.locate_row(cur_row, &s.starts_m1);
            while pos > 0 {
                let e1 = m1.bands[b1];
                pos -= 1;
                out[pos] = e1.word as u8;
                let (nb, noff, _, _) = m1.step_one(b1, off1);
                b1 = nb;
                off1 = noff;
            }
        }
        return ff_total;
    }

    m1.compute_starts(&mut s.starts_m1);
    m16.compute_starts(&mut s.starts_mk);
    let Some(starts) = setup_guards(
        n,
        K,
        m1,
        &s.starts_m1,
        &s.starts_mk,
        orig_ptr,
        L,
        &mut s.guards,
    ) else {
        return walk_move16_multilane::<1>(m16, m1, orig_ptr, out, s);
    };

    let actual_l = starts.len();
    s.marked_bands.clear();
    for g in &s.guards {
        let bi = g.band as usize;
        if !meta_has_guard(m16.nav[bi]) {
            m16.nav[bi] |= GUARD_BIT;
            s.marked_bands.push(bi);
        }
    }

    let init_slab = (n / actual_l * 2 + 4096).min(n + 64) + K;
    if s.lane_bufs.len() < actual_l {
        s.lane_bufs.resize_with(actual_l, Vec::new);
    }
    let mut lane_pos = [0usize; L];
    for (buf, pos) in s
        .lane_bufs
        .iter_mut()
        .zip(lane_pos.iter_mut())
        .take(actual_l)
    {
        buf.resize(init_slab, 0);
        *pos = init_slab;
    }

    let mut cur_b = [0usize; L];
    let mut cur_off = [0u32; L];
    let mut active = [false; L];
    let mut end_lane = [0u8; L];
    let mut active_count = actual_l;

    for m in 0..actual_l {
        cur_b[m] = starts[m].1;
        cur_off[m] = starts[m].2;
        active[m] = true;
    }

    let nav = &m16.nav;
    let words = &m16.words;
    let guards = &s.guards;
    let mut ff_total = 0u64;

    while active_count > 0 {
        for m in 0..actual_l {
            if !active[m] {
                continue;
            }
            let b = cur_b[m];
            let off = cur_off[m];
            let meta = nav[b];
            let w = words[b];

            if lane_pos[m] < K {
                let buf = &mut s.lane_bufs[m];
                let old_len = buf.len();
                let used = old_len - lane_pos[m];
                let add = old_len.max(4096);
                let new_len = old_len + add;
                buf.resize(new_len, 0);
                buf.copy_within(lane_pos[m]..old_len, new_len - used);
                lane_pos[m] = new_len - used;
            }
            let lp = lane_pos[m] - K;
            lane_pos[m] = lp;
            let buf = &mut s.lane_bufs[m];
            buf[lp..lp + 8].copy_from_slice(&w[0].to_le_bytes());
            buf[lp + 8..lp + 16].copy_from_slice(&w[1].to_le_bytes());

            let mut nb = meta_dest_band(meta);
            let mut noff = meta_dest_off(meta) + off;
            let mut nmeta = nav[nb];
            while noff >= meta_len(nmeta) {
                noff -= meta_len(nmeta);
                nb += 1;
                nmeta = nav[nb];
                ff_total += 1;
            }

            cur_b[m] = nb;
            cur_off[m] = noff;

            if meta_has_guard(nmeta) {
                if let Some((hit_lane, rem)) = find_guard(guards, nb as u32, noff) {
                    lane_pos[m] += rem as usize;
                    end_lane[m] = hit_lane;
                    active[m] = false;
                    active_count -= 1;
                }
            }
        }
    }

    for &bi in &s.marked_bands {
        m16.nav[bi] &= !GUARD_BIT;
    }

    out.clear();
    out.resize(n, 0);
    let mut pos = n;
    let mut lane = 0usize;
    let mut visited = [false; L];
    let mut emitted = 0usize;
    while !visited[lane] && pos > 0 {
        visited[lane] = true;
        let slice = &s.lane_bufs[lane][lane_pos[lane]..];
        let take = slice.len().min(pos);
        pos -= take;
        out[pos..pos + take].copy_from_slice(&slice[slice.len() - take..]);
        emitted += take;
        lane = end_lane[lane] as usize;
    }
    if emitted < n {
        repeat_cycle_suffix(out, emitted);
    }

    ff_total
}
