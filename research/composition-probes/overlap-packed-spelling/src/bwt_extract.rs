//! Extract bzip2 block run-records and exact `OpenCells` admission classification using `mibz2`.

use mibz2::runs::{self, Runs};
use mibz2::stream::{Event, Scanner, SliceSource};
use mibz2::Kernels;

pub const OPEN_LIMIT: u32 = 16;
const OPEN_OUTRIGHT: (usize, usize) = (1, 10);
const OPEN_BAND: (usize, usize) = (21, 100);
const DENSE_M: u32 = 256_000;
const DENSE_STRIPS: usize = 16_384;

#[derive(Clone)]
pub struct BlockInput {
    pub index: usize,
    pub n: usize,
    pub orig_ptr: u32,
    pub crc: u32,
    pub records: Vec<u16>,
    pub is_open: bool,
}

fn within_dense_cap(records: &[u16], p: u32, n: usize, limit: u32) -> bool {
    let cap_m = ((n as u64 * 27) / 100).min(DENSE_M as u64) as u32;
    let (mut pos, mut m, mut ns) = (0u32, 0u32, 0usize);
    let mut i = 0;
    while i < records.len() {
        let rec = records[i];
        let c = rec >> 8;
        let mut width = u32::from(rec & 0xFF);
        i += 1;
        while i < records.len() && (records[i] >> 8) == c {
            width += u32::from(records[i] & 0xFF);
            i += 1;
        }
        if width <= limit {
            m += width;
        } else if p.wrapping_sub(pos) >= width {
            ns += 1;
        } else {
            m += 1;
            ns += usize::from(pos < p) + usize::from(p + 1 < pos + width);
        }
        if m > cap_m || ns > DENSE_STRIPS {
            return false;
        }
        pos += width;
    }
    true
}

pub fn open_admitted(records: &[u16], n: usize, p: u32) -> bool {
    if n == 0 || n > 900_000 || p as usize >= n {
        return false;
    }
    let r = records.len();
    if r * 64 < n {
        return false;
    }
    if r * OPEN_OUTRIGHT.1 < n * OPEN_OUTRIGHT.0 {
        return true;
    }
    if r * OPEN_BAND.1 < n * OPEN_BAND.0 {
        return within_dense_cap(records, p, n, OPEN_LIMIT);
    }
    false
}

/// Extract all blocks from a `.bz2` byte slice (including multi-stream corpora like `wikidata.bz2`).
pub fn extract_blocks(bz2: &[u8]) -> Result<Vec<BlockInput>, String> {
    let k = Kernels::detect();
    let mut scanner = Scanner::new(SliceSource(bz2));
    let mut syms = Vec::new();
    let mut runs_scratch = Runs::default();
    let mut blocks = Vec::new();
    loop {
        match scanner.next(syms) {
            Ok(Event::Block { index, symbols, .. }) => {
                let n = runs::front(&symbols, &mut runs_scratch, k)
                    .map_err(|e| format!("block {index}: runs::front failed: {e:?}"))?;
                let recs = runs_scratch.records().to_vec();
                let is_open = open_admitted(&recs, n, symbols.orig_ptr);
                blocks.push(BlockInput {
                    index: index as usize,
                    n,
                    orig_ptr: symbols.orig_ptr,
                    crc: symbols.crc,
                    records: recs,
                    is_open,
                });
                syms = symbols.syms;
            }
            Ok(Event::Done) => break,
            Err(e) => return Err(format!("scanner error: {e:?}")),
        }
    }
    Ok(blocks)
}

/// Convert an arbitrary raw BWT column `l` (for unit tests) into cap-127 run records.
pub fn records_from_column(l: &[u8]) -> Vec<u16> {
    let mut recs = Vec::new();
    let mut i = 0;
    while i < l.len() {
        let c = l[i];
        let mut run = 1usize;
        while i + run < l.len() && l[i + run] == c && run < 127 {
            run += 1;
        }
        recs.push((u16::from(c) << 8) | (run as u16));
        i += run;
    }
    recs
}
