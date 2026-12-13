//! Initial band extraction from BWT run records or explicit columns.
//!
//! Matches `src/cells.rs::slots` identically: adjacent records of the same byte merge
//! into one band, except primary row `p` which is isolated as a 1-row marked band.

pub const MARK: u32 = 1 << 31;
pub const SHIFT: usize = 1;
pub const SMALL: u32 = 16;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct InitialBands {
    pub n: usize,
    pub p: u32,
    pub rr: usize,
    /// Width of each initial band `0..rr` (sum == `n`).
    pub widths: Vec<u32>,
    /// Literal byte of each initial band `0..rr`.
    pub bytes: Vec<u8>,
    /// Unique marked band id (always has width 1).
    pub mark_id: u32,
    /// Bottom order: band ids `0..rr` stably sorted by `bytes[id]`.
    pub bot_order: Vec<u32>,
}

/// Convert a raw BWT last column `ll` into `runs::front` run records (`byte << 8 | len`,
/// chunked at 127 rows) for exhaustive small-column and adversarial testing.
pub fn column_to_records(ll: &[u8]) -> Vec<u16> {
    let mut recs = Vec::new();
    let mut i = 0;
    while i < ll.len() {
        let c = ll[i];
        let start = i;
        while i < ll.len() && ll[i] == c && (i - start) < 127 {
            i += 1;
        }
        let len = (i - start) as u16;
        recs.push(((c as u16) << 8) | len);
    }
    recs
}

/// Extract initial bands from `(recs, n, p)` identically to `src/cells.rs::slots`.
pub fn extract_bands(recs: &[u16], n: usize, p: u32) -> Result<InitialBands, &'static str> {
    if n == 0 || n >= (1 << 24) || (p as usize) >= n || recs.is_empty() {
        return Err("invalid block bounds");
    }
    let mut cnt = [0u32; 257];
    let (mut prev, mut row, mut start) = (256usize, 0u32, 0u32);
    let (mut at, mut at_start) = (0usize, 0u32);
    for (i, &rec) in recs.iter().enumerate() {
        let (c, len) = ((rec >> 8) as usize, (rec & 0xFF) as u32);
        if len == 0 || len > 127 {
            return Err("invalid record length");
        }
        if c != prev {
            cnt[c + 1] += 1;
            start = row;
        }
        prev = c;
        if p.wrapping_sub(row) < len {
            (at, at_start) = (i, start);
        }
        row = row.checked_add(len).ok_or("row overflow")?;
    }
    if row as usize != n {
        return Err("records do not tile n");
    }

    let cz = (recs[at] >> 8) as usize;
    let (mut ia, mut ib) = (at, at + 1);
    while ia > 0 && (recs[ia - 1] >> 8) as usize == cz {
        ia -= 1;
    }
    while ib < recs.len() && (recs[ib] >> 8) as usize == cz {
        ib += 1;
    }
    let total: u32 = recs[ia..ib].iter().map(|&x| (x & 0xFF) as u32).sum();
    let off = p - at_start;
    cnt[cz + 1] += u32::from(off > 0) + u32::from(total - off > 1);
    let rr: usize = cnt.iter().map(|&v| v as usize).sum();

    for k in 0..256 {
        cnt[k + 1] += cnt[k];
    }

    let mut widths = Vec::with_capacity(rr);
    let mut bytes = Vec::with_capacity(rr);
    let mut bot_order = vec![0u32; rr];
    let mut mark_id = u32::MAX;

    let mut push_band = |w: u32, c: usize, marked: bool| {
        let id = widths.len() as u32;
        widths.push(w);
        bytes.push(c as u8);
        let bpos = cnt[c] as usize;
        cnt[c] += 1;
        bot_order[bpos] = id;
        if marked {
            mark_id = id;
        }
    };

    let nrec = recs.len();
    let mut i = 0;
    while i < nrec {
        if i == ia {
            if off > 0 {
                push_band(off, cz, false);
            }
            push_band(1, cz, true);
            if total - off > 1 {
                push_band(total - off - 1, cz, false);
            }
            i = ib;
            continue;
        }
        let rec = recs[i];
        let c = (rec >> 8) as usize;
        let mut lam = (rec & 0xFF) as u32;
        i += 1;
        while i < nrec && (recs[i] >> 8) as usize == c {
            lam += (recs[i] & 0xFF) as u32;
            i += 1;
        }
        push_band(lam, c, false);
    }

    debug_assert_eq!(widths.len(), rr);
    debug_assert_ne!(mark_id, u32::MAX);
    Ok(InitialBands {
        n,
        p,
        rr,
        widths,
        bytes,
        mark_id,
        bot_order,
    })
}

/// Geometry snapshot at a phase boundary, independent of internal band IDs (compared by
/// surviving ordered `(width, is_mark)` sequences in both Top and Bottom orders, plus
/// logical cut count).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GeometrySnapshot {
    pub cuts: usize,
    pub self_closures: usize,
    pub top: Vec<(u32, bool)>,
    pub bot: Vec<(u32, bool)>,
}
