#![forbid(unsafe_code)]

pub mod open_engine;

use mibz2::{
    bits::Bits,
    block::{read_item, Item, Symbols},
    Kernels,
};
use std::collections::HashMap;
use std::fs::File;
use std::io::{Read, Seek, SeekFrom};
use std::time::Instant;

/// Zero-allocation nanosecond thread CPU clock using an already-open `/proc/thread-self/schedstat`.
pub struct CpuClock {
    file: File,
    buf: [u8; 64],
}

impl CpuClock {
    pub fn open() -> Self {
        Self {
            file: File::open("/proc/thread-self/schedstat")
                .expect("open /proc/thread-self/schedstat"),
            buf: [0u8; 64],
        }
    }

    #[inline]
    pub fn now_ns(&mut self) -> u64 {
        self.file.seek(SeekFrom::Start(0)).expect("seek schedstat");
        let n = self.file.read(&mut self.buf).expect("read schedstat");
        let mut val = 0u64;
        for &b in &self.buf[..n] {
            if b == b' ' || b == b'\n' || b == b'\t' {
                break;
            }
            val = val * 10 + u64::from(b - b'0');
        }
        val
    }
}

/// Safe nanosecond thread CPU time from `/proc/thread-self/schedstat` field 0.
pub fn thread_cpu_ns() -> u64 {
    let s = std::fs::read_to_string("/proc/thread-self/schedstat")
        .expect("read /proc/thread-self/schedstat");
    s.split_whitespace()
        .next()
        .expect("schedstat field 0")
        .parse::<u64>()
        .expect("parse schedstat ns")
}

/// Wrapping little-endian u64 fold (identical to `island-loans-i9/main.rs`).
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

/// Stream scanner identical to `island-loans-i9/lap.rs`.
pub fn scan_streams(data: &[u8], mut accept: impl FnMut(&Symbols), mut end: impl FnMut(u32)) {
    let mut pos = 0;
    while pos < data.len() {
        assert_eq!(&data[pos..pos + 3], b"BZh");
        let level = u32::from(data[pos + 3] - b'0');
        let mut br = Bits::at(data, 8 * (pos as u64 + 4));
        let mut syms = Vec::new();
        loop {
            match read_item(&mut br, level, syms).unwrap() {
                Item::Block(b) => {
                    accept(&b);
                    syms = b.syms;
                    syms.clear();
                }
                Item::End(crc) => {
                    end(crc);
                    break;
                }
            }
        }
        assert!(!br.overran());
        pos = br.bit_pos().div_ceil(8) as usize;
    }
}

/// Faithful single-thread port of `island-loans-i9` Arm C (supplied island + count cursor)
/// so we can measure dense acquisition vs supplied evaluation on the exact same host and clock.
#[derive(Clone, Default)]
pub struct IslandTape {
    pub pool: Vec<u8>,
    pub ops: Vec<u32>,
    pub stops: Vec<(u32, u32)>,
    pub n: usize,
    pub crc: u32,
    pub end: Option<u32>,
}

#[derive(Default, Clone, Debug)]
pub struct IslandAcquireLedger {
    pub dense_cpu_ms: f64,
    pub tape_cpu_ms: f64,
    pub classify_cpu_ms: f64,
    pub split_cpu_ms: f64,
    pub wall_total_ms: f64,
    pub pool_bytes: usize,
    pub ops_count: usize,
    pub stops_count: usize,
    pub total_logical_bytes: usize,
}

impl IslandTape {
    pub fn build_all(data: &[u8]) -> (Vec<Self>, IslandAcquireLedger) {
        let mut tapes = Vec::new();
        let mut ends = Vec::new();
        let count = std::cell::Cell::new(0usize);
        let mut clk = CpuClock::open();
        let wall0 = Instant::now();
        let mut dense_ns = 0u64;
        let mut tape_ns = 0u64;
        let mut classify_ns = 0u64;
        let mut split_ns = 0u64;
        let k = Kernels::detect();

        scan_streams(
            data,
            |b| {
                let t0 = clk.now_ns();
                let mut l = Vec::new();
                let mut c = [0u32; 256];
                mibz2::mtf::mtf(b, &mut l, &mut c, k).unwrap();
                let mut sum = 0u32;
                for x in &mut c {
                    let v = *x;
                    *x = sum;
                    sum += v;
                }
                let n = l.len();
                let mut f = vec![(0u32, 0u32, 0u8); n];
                let mut i = 0;
                while i < n {
                    let a = l[i];
                    let mut j = i + 1;
                    while j < n && l[j] == a {
                        j += 1;
                    }
                    let r = &mut c[usize::from(a)];
                    for row in &mut f[i..j] {
                        *row = (*r, (j - i) as u32, a);
                        *r += 1;
                    }
                    i = j;
                }
                let mut bytes = vec![0u8; n];
                let mut widths = vec![0u32; n];
                let mut p = b.orig_ptr as usize;
                for i in (0..n).rev() {
                    let (q, w, a) = f[p];
                    p = q as usize;
                    bytes[i] = a;
                    widths[i] = w;
                }
                dense_ns += clk.now_ns() - t0;

                let t1 = clk.now_ns();
                let mut t = IslandTape {
                    n,
                    crc: b.crc,
                    ..Self::default()
                };
                let mut dict = HashMap::<Vec<u8>, usize>::new();
                let mut put = |w: &[u8], lit: bool| {
                    if w.is_empty() {
                        return;
                    }
                    let mut pos = if let Some(&p) = if lit { None } else { dict.get(w) } {
                        p
                    } else {
                        let p = t.pool.len();
                        t.pool.extend_from_slice(w);
                        if !lit {
                            dict.insert(w.to_vec(), p);
                        }
                        p
                    };
                    for chunk in w.chunks(32) {
                        t.ops.push(((pos << 6) | chunk.len()) as u32);
                        pos += chunk.len();
                    }
                };
                let mut idx = 0;
                let mut from = 0;
                while idx < n {
                    if widths[idx] <= 8 {
                        idx += 1;
                        continue;
                    }
                    let start = idx;
                    idx += 1;
                    while idx < n && widths[idx] > 8 {
                        idx += 1;
                    }
                    if idx - start >= 8 {
                        put(&bytes[from..start], true);
                        put(&bytes[start..idx], false);
                        from = idx;
                    }
                }
                if from < n {
                    put(&bytes[from..], true);
                }
                t.pool.extend_from_slice(&[0u8; 32]);
                tape_ns += clk.now_ns() - t1;

                let t2 = clk.now_ns();
                let mut cuts = Vec::new();
                let mut ci = 0;
                while ci + 3 < n {
                    let a = bytes[ci];
                    if bytes[ci + 1] == a && bytes[ci + 2] == a && bytes[ci + 3] == a {
                        ci += 4;
                        assert!(ci < n);
                        cuts.push(ci);
                    }
                    ci += 1;
                }
                classify_ns += clk.now_ns() - t2;

                let t3 = clk.now_ns();
                if !cuts.is_empty() {
                    let mut new_ops = Vec::with_capacity(t.ops.len() + cuts.len());
                    let mut pos = 0usize;
                    for &op in &t.ops {
                        let mut pp = op >> 6;
                        let end = pos + (op & 63) as usize;
                        while t.stops.len() < cuts.len() && cuts[t.stops.len()] < end {
                            let len = (cuts[t.stops.len()] - pos) as u32;
                            if len > 0 {
                                new_ops.push((pp << 6) | len);
                            }
                            pp += len;
                            t.stops.push((new_ops.len() as u32, pp));
                            pos += len as usize + 1;
                            pp += 1;
                        }
                        if pos < end {
                            new_ops.push((pp << 6) | ((end - pos) as u32));
                        }
                        pos = end;
                    }
                    assert_eq!(pos, n);
                    t.ops = new_ops;
                }
                split_ns += clk.now_ns() - t3;
                tapes.push(t);
                count.set(count.get() + 1);
            },
            |crc| ends.push((count.get(), crc)),
        );
        for (n_blks, crc) in ends {
            tapes[n_blks - 1].end = Some(crc);
        }
        let pool_bytes: usize = tapes.iter().map(|t| t.pool.len()).sum();
        let ops_count: usize = tapes.iter().map(|t| t.ops.len()).sum();
        let stops_count: usize = tapes.iter().map(|t| t.stops.len()).sum();
        let ledger = IslandAcquireLedger {
            dense_cpu_ms: dense_ns as f64 / 1e6,
            tape_cpu_ms: tape_ns as f64 / 1e6,
            classify_cpu_ms: classify_ns as f64 / 1e6,
            split_cpu_ms: split_ns as f64 / 1e6,
            wall_total_ms: wall0.elapsed().as_secs_f64() * 1e3,
            pool_bytes,
            ops_count,
            stops_count,
            total_logical_bytes: pool_bytes + 4 * ops_count + 8 * stops_count,
        };
        (tapes, ledger)
    }

    pub fn eval_direct(&self, out: &mut Vec<u8>) {
        out.resize(self.n + 32, 0);
        let mut x = 0usize;
        let mut start = 0usize;
        let mut growth = 0isize;
        for &(stop, offset) in &self.stops {
            let stop = stop as usize;
            x = burst(&self.ops[start..stop], &self.pool, out, x);
            let byte = out[x - 1];
            let count = self.pool[offset as usize] as usize;
            growth += count as isize - 1;
            let need = (self.n as isize + growth) as usize + 32;
            if out.len() < need {
                out.resize(need, 0);
            }
            out[x..x + count].fill(byte);
            x += count;
            start = stop;
        }
        x = burst(&self.ops[start..], &self.pool, out, x);
        out.truncate(x);
    }
}

#[inline]
fn burst(ops: &[u32], pool: &[u8], dst: &mut [u8], mut x: usize) -> usize {
    for &op in ops {
        let p = (op >> 6) as usize;
        dst[x..x + 32].copy_from_slice(&pool[p..p + 32]);
        x += (op & 63) as usize;
    }
    x
}
