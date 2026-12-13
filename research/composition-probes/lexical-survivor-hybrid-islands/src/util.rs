#![forbid(unsafe_code)]

use mibz2::{
    bits::Bits,
    block::{read_item, Item, Symbols},
    runs::{self, Runs},
    Kernels,
};
use std::time::Instant;

#[derive(Clone, Copy, Debug, Default)]
pub struct CpuWall {
    pub wall_ns: u64,
    pub cpu_ns: u64,
    pub delay_ns: u64,
}

impl CpuWall {
    pub fn add(&mut self, other: Self) {
        self.wall_ns += other.wall_ns;
        self.cpu_ns += other.cpu_ns;
        self.delay_ns += other.delay_ns;
    }

    pub fn wall_ms(self) -> f64 {
        self.wall_ns as f64 / 1e6
    }

    pub fn cpu_ms(self) -> f64 {
        self.cpu_ns as f64 / 1e6
    }

    pub fn delay_ms(self) -> f64 {
        self.delay_ns as f64 / 1e6
    }
}

pub fn read_schedstat() -> (u64, u64) {
    if let Ok(s) = std::fs::read_to_string("/proc/self/schedstat") {
        let mut it = s.split_whitespace();
        let cpu = it.next().and_then(|v| v.parse::<u64>().ok()).unwrap_or(0);
        let delay = it.next().and_then(|v| v.parse::<u64>().ok()).unwrap_or(0);
        (cpu, delay)
    } else {
        (0, 0)
    }
}

pub struct Timer {
    wall0: Instant,
    cpu0: u64,
    delay0: u64,
}

impl Timer {
    pub fn start() -> Self {
        let (cpu0, delay0) = read_schedstat();
        Self {
            wall0: Instant::now(),
            cpu0,
            delay0,
        }
    }

    pub fn stop(self) -> CpuWall {
        let wall_ns = self.wall0.elapsed().as_nanos() as u64;
        let (cpu1, delay1) = read_schedstat();
        CpuWall {
            wall_ns,
            cpu_ns: cpu1.saturating_sub(self.cpu0),
            delay_ns: delay1.saturating_sub(self.delay0),
        }
    }
}

#[inline(never)]
pub fn fold_u64(mut a: u64, bytes: &[u8]) -> u64 {
    let mut words = bytes.chunks_exact(8);
    for w in &mut words {
        a = a.wrapping_add(u64::from_le_bytes(w.try_into().unwrap()));
    }
    for &x in words.remainder() {
        a = a.wrapping_add(u64::from(x));
    }
    a
}

pub struct LoadedBlock {
    pub stream_idx: usize,
    pub syms: Symbols,
    pub stream_end_crc: Option<u32>,
}

pub fn load_bz2_blocks(data: &[u8]) -> (Vec<LoadedBlock>, CpuWall) {
    let timer = Timer::start();
    let mut blocks = Vec::new();
    let mut pos = 0usize;
    let mut stream_idx = 0usize;
    while pos < data.len() {
        assert_eq!(&data[pos..pos + 3], b"BZh");
        let level = u32::from(data[pos + 3] - b'0');
        let mut br = Bits::at(data, 8 * (pos as u64 + 4));
        loop {
            match read_item(&mut br, level, Vec::new()).unwrap() {
                Item::Block(b) => {
                    blocks.push(LoadedBlock {
                        stream_idx,
                        syms: b,
                        stream_end_crc: None,
                    });
                }
                Item::End(crc) => {
                    if let Some(last) = blocks.last_mut() {
                        last.stream_end_crc = Some(crc);
                    }
                    break;
                }
            }
        }
        assert!(!br.overran());
        pos = br.bit_pos().div_ceil(8) as usize;
        stream_idx += 1;
    }
    let elapsed = timer.stop();
    (blocks, elapsed)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MaxRun {
    pub byte: u8,
    pub pos: u32,
    pub len: u32,
}

/// Coalesce maximal L-runs directly from `mibz2::runs::Runs::records()` (zero dense L column).
pub fn coalesce_runs_from_records(
    records: &[u16],
    out: &mut Vec<MaxRun>,
    counts: &mut [u32; 256],
) -> usize {
    out.clear();
    counts.fill(0);
    let mut pos = 0u32;
    let mut i = 0usize;
    let nrec = records.len();
    while i < nrec {
        let rec = records[i];
        let c = (rec >> 8) as u8;
        let mut len = u32::from(rec & 0xFF);
        i += 1;
        while i < nrec && (records[i] >> 8) as u8 == c {
            len += u32::from(records[i] & 0xFF);
            i += 1;
        }
        out.push(MaxRun { byte: c, pos, len });
        counts[c as usize] += len;
        pos += len;
    }
    pos as usize
}

/// Coalesce maximal L-runs directly from a byte slice (for small/synthetic tests or fallback).
pub fn coalesce_runs_from_bytes(l: &[u8], out: &mut Vec<MaxRun>, counts: &mut [u32; 256]) -> usize {
    out.clear();
    counts.fill(0);
    let mut i = 0usize;
    let n = l.len();
    while i < n {
        let c = l[i];
        let mut j = i + 1;
        while j < n && l[j] == c {
            j += 1;
        }
        let len = (j - i) as u32;
        out.push(MaxRun {
            byte: c,
            pos: i as u32,
            len,
        });
        counts[c as usize] += len;
        i = j;
    }
    n
}

/// Paid MTF-to-MaxRuns acquisition using shipped `mibz2::runs::front` when admitted, else `mtf::mtf`.
pub fn acquire_max_runs(
    b: &Symbols,
    k: Kernels,
    runs_scratch: &mut Runs,
    col_scratch: &mut Vec<u8>,
    max_runs: &mut Vec<MaxRun>,
    counts: &mut [u32; 256],
) -> usize {
    if runs::takes_runs(b) {
        let n = runs::front(b, runs_scratch, k).unwrap();
        let n2 = coalesce_runs_from_records(runs_scratch.records(), max_runs, counts);
        debug_assert_eq!(n, n2);
        n
    } else {
        col_scratch.clear();
        counts.fill(0);
        mibz2::mtf::mtf(b, col_scratch, counts, k).unwrap();
        coalesce_runs_from_bytes(col_scratch, max_runs, counts)
    }
}

#[derive(Clone, Copy, Debug)]
pub struct ResidencyStats {
    pub groups_x4: usize,
    pub windows_x4: usize,
    pub over_20mib: usize,
    pub median_bytes: usize,
    pub max_bytes: usize,
}

/// Exact `loan-residency` (#3101) 9-worker grouped `P` rotation residency census on x4:
/// groups close at the first block bringing cumulative raw pre-RLE1 length >= 450,000,
/// and each full 18-group rotation (2 loans x 9 workers) is compared against 20 MiB (20,971,520 B).
pub fn residency_9w_grouped_x4(block_charges_x1: &[usize], block_raw_n_x1: &[usize]) -> ResidencyStats {
    assert_eq!(block_charges_x1.len(), block_raw_n_x1.len());
    let nb = block_charges_x1.len();
    let total_blocks = nb * 4;
    let mut group_charges = Vec::new();
    let mut i = 0usize;
    while i < total_blocks {
        let mut j = i + 1;
        let mut raw_n = block_raw_n_x1[i % nb];
        let mut chg = block_charges_x1[i % nb];
        while raw_n < 450_000 && j < total_blocks {
            raw_n += block_raw_n_x1[j % nb];
            chg += block_charges_x1[j % nb];
            j += 1;
        }
        group_charges.push(chg);
        i = j;
    }
    let groups_x4 = group_charges.len();
    let q = 18usize;
    let total_charge_x4: usize = group_charges.iter().sum();
    if groups_x4 < q {
        return ResidencyStats {
            groups_x4,
            windows_x4: 0,
            over_20mib: 0,
            median_bytes: total_charge_x4,
            max_bytes: total_charge_x4,
        };
    }
    let mut sum: usize = group_charges[..q].iter().sum();
    let mut windows = Vec::with_capacity(groups_x4 - q + 1);
    windows.push(sum);
    for idx in q..groups_x4 {
        sum = sum + group_charges[idx] - group_charges[idx - q];
        windows.push(sum);
    }
    let budget = 20 * 1024 * 1024;
    let over_20mib = windows.iter().filter(|&&w| w > budget).count();
    windows.sort_unstable();
    let mid = windows.len() / 2;
    let median_bytes = if windows.len() % 2 == 1 {
        windows[mid]
    } else {
        (windows[mid - 1] + windows[mid]) / 2
    };
    let max_bytes = *windows.last().unwrap();
    ResidencyStats {
        groups_x4,
        windows_x4: windows.len(),
        over_20mib,
        median_bytes,
        max_bytes,
    }
}

pub fn median_f64(vals: &mut [f64]) -> f64 {
    vals.sort_by(|a, b| a.total_cmp(b));
    let n = vals.len();
    if n == 0 {
        0.0
    } else if n % 2 == 1 {
        vals[n / 2]
    } else {
        0.5 * (vals[n / 2 - 1] + vals[n / 2])
    }
}
