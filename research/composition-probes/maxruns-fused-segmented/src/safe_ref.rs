#![forbid(unsafe_code)]
//! Portable `#![forbid(unsafe_code)]` reference implementation of the single-base co-located
//! `[f_lut: 3072 B | tt_u24]` compact LF table (`PAGE_SHIFT = 10`, `B = 1024`, `START_PAGE = 3`).
//!
//! Used both as a zero-unsafe exactness oracle and as a portable fallback.

pub const PAGE_SHIFT: u32 = 10;
pub const PAGE_BYTES: usize = 1 << PAGE_SHIFT; // 1024
pub const START_PAGE: usize = 3;
pub const BASE_OFF: usize = START_PAGE * PAGE_BYTES; // 3072
pub const U24_OFF_MASK: u32 = (1 << 22) - 1;
pub const U24_START_BIT: u32 = 1 << 23;

/// Exactness bound check for every valid bzip2 block (`n <= 900_000`):
/// `3072 + 3 * 900_000 + 256 * 1023 = 2_964_960 < 2^22 = 4_194_304`,
/// and `2_964_960 >> 10 = 2_895 < 3_072 = BASE_OFF`.
const _: () = {
    let max_bytes = BASE_OFF + 3 * 900_000 + 256 * (PAGE_BYTES - 1);
    assert!(max_bytes < (1 << 22));
    assert!((max_bytes >> PAGE_SHIFT) < BASE_OFF);
};

#[derive(Clone)]
pub struct SafeColocLayout {
    pub pbyte: [u32; 256],
    pub total_bytes: usize,
}

impl SafeColocLayout {
    /// Compute page-aligned bucket offsets starting at `BASE_OFF = 3072`, and write `f_lut`
    /// directly into `buf[0..BASE_OFF]`.
    pub fn build_into(counts: &[u32; 256], buf: &mut Vec<u8>) -> Self {
        let mut pbyte = [0u32; 256];
        let mut cur_page = START_PAGE;
        for c in 0..256 {
            let cnt = counts[c] as usize;
            if cnt == 0 {
                continue;
            }
            pbyte[c] = (cur_page * PAGE_BYTES) as u32;
            let pages = (3 * cnt).div_ceil(PAGE_BYTES);
            cur_page += pages;
        }
        let total_bytes = cur_page * PAGE_BYTES;
        debug_assert!(total_bytes < (1 << 22));
        debug_assert!((total_bytes >> PAGE_SHIFT) <= BASE_OFF);
        let need = total_bytes + 32;
        if buf.len() < need {
            buf.resize(need, 0);
        }
        // Populate f_lut directly in buf[0..BASE_OFF] so base[off >> 10] == F[row].
        let mut p = START_PAGE;
        for (c, &cnt_u32) in counts.iter().enumerate() {
            let cnt = cnt_u32 as usize;
            if cnt == 0 {
                continue;
            }
            let pages = (3 * cnt).div_ceil(PAGE_BYTES);
            buf[p..p + pages].fill(c as u8);
            p += pages;
        }
        Self { pbyte, total_bytes }
    }

    #[inline]
    pub fn map_row(&self, counts: &[u32; 256], row: u32) -> u32 {
        let mut rem = row;
        for (c, &cnt) in counts.iter().enumerate() {
            if rem < cnt {
                return self.pbyte[c] + 3 * rem;
            }
            rem -= cnt;
        }
        unreachable!("row out of bounds")
    }
}

/// Pure-safe `Column` builder into co-located `[f_lut: 3072 B | tt_u24]`.
pub fn build_u24_coloc_col_safe(
    ll: &[u8],
    counts: &[u32; 256],
    buf: &mut Vec<u8>,
) -> SafeColocLayout {
    let layout = SafeColocLayout::build_into(counts, buf);
    let mut next = layout.pbyte;
    let mut cur_b = 0usize;
    while cur_b < 256 && counts[cur_b] == 0 {
        cur_b += 1;
    }
    if cur_b == 256 {
        return layout;
    }
    let mut dst_off = layout.pbyte[cur_b] as usize;
    let mut b_end = dst_off + 3 * counts[cur_b] as usize;
    for &c in ll {
        if dst_off == b_end {
            cur_b += 1;
            while cur_b < 256 && counts[cur_b] == 0 {
                cur_b += 1;
            }
            dst_off = layout.pbyte[cur_b] as usize;
            b_end = dst_off + 3 * counts[cur_b] as usize;
        }
        let lf = next[c as usize];
        next[c as usize] = lf + 3;
        let bytes = lf.to_le_bytes();
        buf[dst_off] = bytes[0];
        buf[dst_off + 1] = bytes[1];
        buf[dst_off + 2] = bytes[2];
        dst_off += 3;
    }
    layout
}

/// Pure-safe `MaxRuns` (`(c << 24) | w`) builder into co-located `[f_lut: 3072 B | tt_u24]`.
pub fn build_u24_coloc_maxruns_safe(
    maxruns: &[u32],
    counts: &[u32; 256],
    buf: &mut Vec<u8>,
) -> SafeColocLayout {
    let layout = SafeColocLayout::build_into(counts, buf);
    let mut next = layout.pbyte;
    let mut cur_b = 0usize;
    while cur_b < 256 && counts[cur_b] == 0 {
        cur_b += 1;
    }
    if cur_b == 256 {
        return layout;
    }
    let mut dst_off = layout.pbyte[cur_b] as usize;
    let mut b_end = dst_off + 3 * counts[cur_b] as usize;
    for &rec in maxruns {
        let c = (rec >> 24) as usize;
        let mut rem = (rec & 0x00ff_ffff) as usize;
        let mut lf = next[c];
        next[c] = lf + (3 * rem) as u32;
        while rem > 0 {
            if dst_off == b_end {
                cur_b += 1;
                while cur_b < 256 && counts[cur_b] == 0 {
                    cur_b += 1;
                }
                dst_off = layout.pbyte[cur_b] as usize;
                b_end = dst_off + 3 * counts[cur_b] as usize;
            }
            let take = rem.min((b_end - dst_off) / 3);
            for _ in 0..take {
                let bytes = lf.to_le_bytes();
                buf[dst_off] = bytes[0];
                buf[dst_off + 1] = bytes[1];
                buf[dst_off + 2] = bytes[2];
                dst_off += 3;
                lf += 3;
            }
            rem -= take;
        }
    }
    layout
}

/// Pure-safe single-base co-located `u24` inverse-BWT walk (scalar reference).
pub fn walk_u24_coloc_safe(
    buf: &[u8],
    n: usize,
    orig_ptr: u32,
    counts: &[u32; 256],
    layout: &SafeColocLayout,
    out: &mut Vec<u8>,
) {
    out.clear();
    out.resize(n, 0);
    if n == 0 {
        return;
    }
    let start_off = layout.map_row(counts, orig_ptr) as usize;
    let mut off = start_off;
    let mut m = n;
    for k in 0..n {
        let q = u32::from_le_bytes([buf[off], buf[off + 1], buf[off + 2], 0]);
        let nr = (q & U24_OFF_MASK) as usize;
        out[n - 1 - k] = buf[nr >> PAGE_SHIFT];
        off = nr;
        if off == start_off {
            m = k + 1;
            break;
        }
    }
    if m < n {
        out.copy_within(n - m..n, 0);
        let mut filled = m;
        while filled < n {
            let take = filled.min(n - filled);
            out.copy_within(0..take, filled);
            filled += take;
        }
    }
}
