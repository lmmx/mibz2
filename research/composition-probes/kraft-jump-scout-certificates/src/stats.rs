#![forbid(unsafe_code)]
//! Safe Linux `/proc` telemetry (`VmHWM`, `minflt`, per-thread `schedstat` exec/delay) and
//! exact 8-byte wrapping fold consumer matching `tour-release` / `pool-vs-reader-regime`.

use std::fs;

/// Exact 8-byte little-endian wrapping fold with per-block byte remainder (matches PR #3070/#3097).
#[derive(Clone, Copy, Debug, Default)]
pub struct ByteFolder {
    pub fold: u64,
    pub total_bytes: u64,
    tail: [u8; 8],
    tail_len: usize,
}

impl ByteFolder {
    #[inline]
    pub fn update(&mut self, mut bytes: &[u8]) {
        self.total_bytes += bytes.len() as u64;
        if self.tail_len > 0 {
            let need = 8 - self.tail_len;
            let take = need.min(bytes.len());
            self.tail[self.tail_len..self.tail_len + take].copy_from_slice(&bytes[..take]);
            self.tail_len += take;
            bytes = &bytes[take..];
            if self.tail_len == 8 {
                self.fold = self.fold.wrapping_add(u64::from_le_bytes(self.tail));
                self.tail_len = 0;
            }
        }
        let mut chunks = bytes.chunks_exact(8);
        for c in &mut chunks {
            self.fold = self
                .fold
                .wrapping_add(u64::from_le_bytes(c.try_into().unwrap()));
        }
        let rem = chunks.remainder();
        if !rem.is_empty() {
            self.tail[..rem.len()].copy_from_slice(rem);
            self.tail_len = rem.len();
        }
    }

    /// Finalise stream fold (flushing any 1..7 trailing bytes zero-padded in LE).
    pub fn finish(mut self) -> (u64, u64) {
        if self.tail_len > 0 {
            for b in &mut self.tail[self.tail_len..] {
                *b = 0;
            }
            self.fold = self.fold.wrapping_add(u64::from_le_bytes(self.tail));
            self.tail_len = 0;
        }
        (self.fold, self.total_bytes)
    }
}

/// Also compute a quick 64-bit FNV-1a content hash for strong byte-exact verification alongside ByteFolder.
#[derive(Clone, Copy, Debug)]
pub struct StreamHasher {
    pub folder: ByteFolder,
    pub fnv: u64,
}

impl Default for StreamHasher {
    fn default() -> Self {
        Self {
            folder: ByteFolder::default(),
            fnv: 0xcbf2_9ce4_8422_2325,
        }
    }
}

impl StreamHasher {
    #[inline]
    pub fn update(&mut self, bytes: &[u8]) {
        self.folder.update(bytes);
        // Fast 8-byte stride mix into FNV for verification (not used during timed fold-only runs).
        let mut h = self.fnv;
        for &b in bytes {
            h ^= b as u64;
            h = h.wrapping_mul(0x0000_0100_0000_01b3);
        }
        self.fnv = h;
    }

    pub fn finish(self) -> (u64, u64, u64) {
        let (fold, len) = self.folder.finish();
        (fold, len, self.fnv)
    }
}

/// Read `(exec_ns, delay_ns, slices)` from `/proc/thread-self/schedstat`.
pub fn thread_schedstat() -> (u64, u64, u64) {
    let Ok(s) = fs::read_to_string("/proc/thread-self/schedstat") else {
        return (0, 0, 0);
    };
    let mut it = s.split_whitespace();
    let exec = it.next().and_then(|x| x.parse::<u64>().ok()).unwrap_or(0);
    let delay = it.next().and_then(|x| x.parse::<u64>().ok()).unwrap_or(0);
    let slices = it.next().and_then(|x| x.parse::<u64>().ok()).unwrap_or(0);
    (exec, delay, slices)
}

/// Read `VmHWM` in KiB from `/proc/self/status`.
pub fn process_vm_hwm_kib() -> u64 {
    let Ok(s) = fs::read_to_string("/proc/self/status") else {
        return 0;
    };
    for line in s.lines() {
        if let Some(rest) = line.strip_prefix("VmHWM:") {
            return rest
                .split_whitespace()
                .next()
                .and_then(|x| x.parse::<u64>().ok())
                .unwrap_or(0);
        }
    }
    0
}

/// Read `(minflt, majflt, utime_ticks, stime_ticks)` from `/proc/self/stat`.
pub fn process_stat_counters() -> (u64, u64, u64, u64) {
    let Ok(s) = fs::read_to_string("/proc/self/stat") else {
        return (0, 0, 0, 0);
    };
    // Skip past the closing ')' of comm field.
    let Some(pos) = s.rfind(')') else {
        return (0, 0, 0, 0);
    };
    let fields: Vec<&str> = s[pos + 1..].split_whitespace().collect();
    // After ')': field 0 is state (3rd overall), so:
    // minflt is 10th overall -> index 7
    // majflt is 12th overall -> index 9
    // utime  is 14th overall -> index 11
    // stime  is 15th overall -> index 12
    let get = |idx: usize| {
        fields
            .get(idx)
            .and_then(|x| x.parse::<u64>().ok())
            .unwrap_or(0)
    };
    (get(7), get(9), get(11), get(12))
}
