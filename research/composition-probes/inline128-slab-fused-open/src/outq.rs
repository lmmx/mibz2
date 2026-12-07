//! Safe `#![forbid(unsafe_code)]` OutQ16 implementations:
//! - `ShippedQueues`: matched production `CHUNK=512, STRIDE=512` layout (`src/open/outq.rs`).
//! - `Slot4Queues`: direct-offset 1 KiB `[u32; 256]` cursor (`(tail << 11) | (fill << 1)` with
//!   `OVF_BIT` folded into one unsigned comparison, `CHUNK=1008, STRIDE=1024`, lazy `thin[a]`).

#![forbid(unsafe_code)]

pub const SHIP_CHUNK: usize = 512;
pub const SHIP_STRIDE: usize = 512;
pub const SLOT4_CHUNK: usize = 1008;
pub const SLOT4_STRIDE: usize = 1024;

const NONE: u32 = u32::MAX;
const EPOCH: u32 = 1 << 16;
const OVF_BIT: u32 = 1 << 31;

#[derive(Default)]
pub struct Spill {
    next: Vec<u32>,
    ovf: Vec<u8>,
    cuts: Vec<[u32; 256]>,
}

impl Spill {
    pub fn scratch_bytes(&self) -> usize {
        4 * self.next.capacity() + self.ovf.capacity() + 1024 * self.cuts.capacity()
    }
}

pub struct Heads {
    heads: [u32; 256],
    in_out: u32,
}

// ============================================================================
// Shipped OutQ16 (CHUNK=512, STRIDE=512)
// ============================================================================

pub struct ShippedQueues<'a> {
    out: &'a mut [u8],
    spill: &'a mut Spill,
    in_out: u32,
    chunks: u32,
    heads: [u32; 256],
    tails: [u32; 256],
    fill: [u32; 256],
    limit: u32,
    over: bool,
}

impl<'a> ShippedQueues<'a> {
    const BYTES: usize = 2 * SHIP_STRIDE;

    pub fn new(out: &'a mut [u8], spill: &'a mut Spill, limit: u32) -> Self {
        spill.ovf.clear();
        spill.cuts.clear();
        Self {
            in_out: (out.len() / Self::BYTES) as u32,
            out,
            spill,
            chunks: 0,
            heads: [NONE; 256],
            tails: [NONE; 256],
            fill: [SHIP_CHUNK as u32; 256],
            limit,
            over: false,
        }
    }

    #[inline(always)]
    pub fn over(&self) -> bool {
        self.over
    }

    pub fn heads(&self) -> Heads {
        Heads {
            heads: self.heads,
            in_out: self.in_out,
        }
    }

    #[inline(always)]
    pub fn push(&mut self, a: usize, m: u32, w: u32, thin: &[u32; 256]) {
        let f = self.fill[a] as usize;
        let lo = m & (EPOCH - 1);
        let tail = self.tails[a];
        if w <= 16 && f + 16 <= SHIP_CHUNK && lo + w < EPOCH && tail < self.in_out {
            let at = tail as usize * Self::BYTES + 2 * f;
            let iota: [u16; 16] = std::array::from_fn(|i| (lo as u16).wrapping_add(i as u16));
            for (d, v) in self.out[at..at + 32].as_chunks_mut::<2>().0.iter_mut().zip(iota) {
                *d = v.to_le_bytes();
            }
            self.fill[a] = (f as u32) + w;
        } else {
            self.push_slow(a, m, w, thin);
        }
    }

    #[cold]
    #[inline(never)]
    fn push_slow(&mut self, a: usize, mut m: u32, mut w: u32, thin: &[u32; 256]) {
        if self.over || m + w > self.limit {
            self.over = true;
            return;
        }
        let mut added = 0u32;
        while w > 0 {
            let mut f = self.fill[a] as usize;
            if f == SHIP_CHUNK {
                let id = self.take(a);
                let _ = id;
                f = 0;
            }
            let lo = m & (EPOCH - 1);
            let step = w.min((SHIP_CHUNK - f) as u32).min(EPOCH - lo);
            let tail = self.tails[a];
            let slice = if tail < self.in_out {
                let at = tail as usize * Self::BYTES + 2 * f;
                &mut self.out[at..at + 2 * step as usize]
            } else {
                let at = (tail - self.in_out) as usize * Self::BYTES + 2 * f;
                &mut self.spill.ovf[at..at + 2 * step as usize]
            };
            for (i, d) in slice.as_chunks_mut::<2>().0.iter_mut().enumerate() {
                *d = ((lo as u16).wrapping_add(i as u16)).to_le_bytes();
            }
            self.fill[a] = (f as u32) + step;
            m += step;
            w -= step;
            added += step;
            if m & (EPOCH - 1) == 0 {
                let mut cut = *thin;
                cut[a] += added;
                self.spill.cuts.push(cut);
            }
        }
    }

    fn take(&mut self, a: usize) -> u32 {
        let id = self.chunks;
        self.chunks += 1;
        if self.spill.next.len() <= id as usize {
            let need = (id as usize + 1).max(2 * self.spill.next.len()).max(64);
            self.spill.next.resize(need, NONE);
        }
        self.spill.next[id as usize] = NONE;
        if id >= self.in_out {
            self.spill.ovf.resize(((id - self.in_out) as usize + 1) * Self::BYTES, 0);
        }
        let prev = self.tails[a];
        if prev == NONE {
            self.heads[a] = id;
        } else {
            self.spill.next[prev as usize] = id;
        }
        self.tails[a] = id;
        id
    }
}

// ============================================================================
// Slot4 OutQ16 (CHUNK=1008, STRIDE=1024, direct byte offset in 1 KiB [u32; 256])
// ============================================================================

/// Direct-offset cursor per byte `a`:
/// - When active in `out`: `slot[a] = (tail << 11) | (fill << 1)` (byte offset directly into `out`,
///   since `BYTES = 2048 = 1 << 11`, and `fill < 1008` so `(slot[a] & 2047) < 2016`).
/// - Bit 31 (`OVF_BIT`) is set before the first chunk and on overflow chunks, so a single check
///   `(s & 2047) + 2*w <= 2016 && s < OVF_BIT` (folded via `s | ...` or `(s & (OVF_BIT | 2047)) + 2*w <= 2016`)
///   proves in-out, in-chunk, and within the 32B guard zone in ONE branch!
pub struct Slot4Queues<'a> {
    out: &'a mut [u8],
    spill: &'a mut Spill,
    in_out: u32,
    chunks: u32,
    heads: [u32; 256],
    tails: [u32; 256],
    /// Direct byte offset `(tail << 11) | (fill << 1)` when in `out`, or `OVF_BIT | fill` when
    /// unallocated or in `spill.ovf`.
    slot: [u32; 256],
    /// Exact committed `thin` count excluding the current open chunk's fills (materialized on
    /// epoch cut and finish).
    thin_base: [u32; 256],
    limit: u32,
    over: bool,
}

impl<'a> Slot4Queues<'a> {
    const BYTES: usize = 2 * SLOT4_STRIDE; // 2048
    const MAX_BYTE_OFF: u32 = (2 * SLOT4_CHUNK) as u32; // 2016
    const OFF_MASK: u32 = (Self::BYTES - 1) as u32; // 2047

    pub fn new(out: &'a mut [u8], spill: &'a mut Spill, limit: u32) -> Self {
        spill.ovf.clear();
        spill.cuts.clear();
        Self {
            in_out: (out.len() / Self::BYTES) as u32,
            out,
            spill,
            chunks: 0,
            heads: [NONE; 256],
            tails: [NONE; 256],
            slot: [OVF_BIT | (SLOT4_CHUNK as u32); 256],
            thin_base: [0; 256],
            limit,
            over: false,
        }
    }

    #[inline(always)]
    pub fn over(&self) -> bool {
        self.over
    }

    pub fn heads(&self) -> Heads {
        Heads {
            heads: self.heads,
            in_out: self.in_out,
        }
    }

    /// Exact O(1) committed + open `thin[a]` count for a single byte `a` (used on thick strips).
    #[inline(always)]
    pub fn thin_of(&self, a: usize) -> u32 {
        let s = self.slot[a];
        let f = if s & OVF_BIT == 0 {
            (s & Self::OFF_MASK) >> 1
        } else if self.tails[a] == NONE {
            0
        } else {
            s & !OVF_BIT
        };
        self.thin_base[a] + f
    }

    /// Materialize exact `thin[a]` for all 256 bytes at end of Pass 1 (O(256), lazy!).
    pub fn finish_thin(&self) -> [u32; 256] {
        let mut thin = self.thin_base;
        for (a, t) in thin.iter_mut().enumerate() {
            let s = self.slot[a];
            let f = if s & OVF_BIT == 0 {
                (s & Self::OFF_MASK) >> 1
            } else if self.tails[a] == NONE {
                0
            } else {
                s & !OVF_BIT
            };
            *t += f;
        }
        thin
    }

    /// Fast thin push (`1 <= w <= 16`) with direct-offset `slot[a]` and lazy `thin[a]`.
    #[inline(always)]
    pub fn push_thin(&mut self, a: usize, m: u32, w: u32) {
        let s = self.slot[a];
        let bw = w << 1;
        let check = (s & (OVF_BIT | Self::OFF_MASK)).wrapping_add(bw);
        let lo = m & (EPOCH - 1);
        if check <= Self::MAX_BYTE_OFF && lo + w < EPOCH {
            let at = s as usize;
            let iota: [u16; 16] = std::array::from_fn(|i| (lo as u16).wrapping_add(i as u16));
            for (d, v) in self.out[at..at + 32].as_chunks_mut::<2>().0.iter_mut().zip(iota) {
                *d = v.to_le_bytes();
            }
            self.slot[a] = s + bw;
            return;
        }
        self.push_slow(a, m, w);
    }

    #[inline(always)]
    fn current_fill(&self, a: usize) -> u32 {
        let s = self.slot[a];
        if s & OVF_BIT == 0 {
            (s & Self::OFF_MASK) >> 1
        } else {
            s & !OVF_BIT
        }
    }

    #[cold]
    #[inline(never)]
    fn push_slow(&mut self, a: usize, mut m: u32, mut w: u32) {
        if self.over || m + w > self.limit {
            self.over = true;
            return;
        }
        while w > 0 {
            let mut f = self.current_fill(a) as usize;
            if f == SLOT4_CHUNK {
                if self.tails[a] != NONE {
                    self.thin_base[a] += SLOT4_CHUNK as u32;
                }
                let id = self.take(a);
                f = 0;
                if id < self.in_out {
                    self.slot[a] = id << 11;
                } else {
                    self.slot[a] = OVF_BIT;
                }
            }
            let lo = m & (EPOCH - 1);
            let step = w.min((SLOT4_CHUNK - f) as u32).min(EPOCH - lo);
            let tail = self.tails[a];
            let slice = if tail < self.in_out {
                let at = tail as usize * Self::BYTES + 2 * f;
                &mut self.out[at..at + 2 * step as usize]
            } else {
                let at = (tail - self.in_out) as usize * Self::BYTES + 2 * f;
                &mut self.spill.ovf[at..at + 2 * step as usize]
            };
            for (i, d) in slice.as_chunks_mut::<2>().0.iter_mut().enumerate() {
                *d = ((lo as u16).wrapping_add(i as u16)).to_le_bytes();
            }
            let nf = (f as u32) + step;
            if tail < self.in_out {
                self.slot[a] = (tail << 11) | (nf << 1);
            } else {
                self.slot[a] = OVF_BIT | nf;
            }
            m += step;
            w -= step;
            if m & (EPOCH - 1) == 0 {
                let cut = self.finish_thin();
                self.spill.cuts.push(cut);
            }
        }
    }

    fn take(&mut self, a: usize) -> u32 {
        let id = self.chunks;
        self.chunks += 1;
        if self.spill.next.len() <= id as usize {
            let need = (id as usize + 1).max(2 * self.spill.next.len()).max(64);
            self.spill.next.resize(need, NONE);
        }
        self.spill.next[id as usize] = NONE;
        if id >= self.in_out {
            self.spill.ovf.resize(((id - self.in_out) as usize + 1) * Self::BYTES, 0);
        }
        let prev = self.tails[a];
        if prev == NONE {
            self.heads[a] = id;
        } else {
            self.spill.next[prev as usize] = id;
        }
        self.tails[a] = id;
        id
    }
}

// ============================================================================
// Shared Forward SIMD Edge Wiring (`wire_fwd_edges`, matched to production outq.rs)
// ============================================================================

/// Wire forward `edges[dst + t] = (code << bits) | src_rank` from `OutQ16` queues.
/// Exact safe equivalent of production `outq::Reader::wire` (`src/open/outq.rs`).
#[inline(never)]
#[allow(clippy::too_many_arguments)]
pub fn wire_fwd_edges<const CHUNK: usize, const STRIDE: usize>(
    out: &[u8],
    spill: &Spill,
    heads: &Heads,
    thin: &[u32; 256],
    bands: &[u64],
    cursors: &[usize; 256],
    bits: u32,
    edges: &mut [u32],
) {
    let bytes: usize = 2 * STRIDE;
    let n_cuts = spill.cuts.len();
    let mut k_base = 0u32;

    for a in 0..256 {
        let count = thin[a];
        if count == 0 {
            continue;
        }
        let mut q_id = heads.heads[a];
        let mut q_pos = 0usize; // ranks consumed inside current chunk
        let mut q_seen = 0u32; // ranks consumed across byte `a`'s queue
        let mut ep_idx = 0usize;
        let mut ep_end = if ep_idx < n_cuts {
            spill.cuts[ep_idx][a]
        } else {
            count
        };
        while ep_end == 0 && ep_idx < n_cuts {
            ep_idx += 1;
            ep_end = if ep_idx < n_cuts {
                spill.cuts[ep_idx][a]
            } else {
                count
            };
        }
        let mut ep_hi = (ep_idx as u32) << 16;

        let mut bi = cursors[a];
        let k_end = k_base + count;
        let mut k = k_base;

        let mut chunk_slice: &[u8] = if q_id < heads.in_out {
            &out[q_id as usize * bytes..(q_id as usize + 1) * bytes]
        } else {
            let off = (q_id - heads.in_out) as usize * bytes;
            &spill.ovf[off..off + bytes]
        };

        while k < k_end {
            let band = bands[bi];
            bi += 1;
            let b_end = (band & 0xF_FFFF) as u32;
            let mut dst = ((band >> 20) & 0xF_FFFF) as usize;
            let code_shifted = ((band >> 40) as u32) << bits;
            let mut rem = (b_end - k) as usize;
            k = b_end;

            while rem > 0 {
                if q_pos == CHUNK {
                    q_id = spill.next[q_id as usize];
                    q_pos = 0;
                    chunk_slice = if q_id < heads.in_out {
                        &out[q_id as usize * bytes..(q_id as usize + 1) * bytes]
                    } else {
                        let off = (q_id - heads.in_out) as usize * bytes;
                        &spill.ovf[off..off + bytes]
                    };
                }
                while q_seen == ep_end {
                    ep_idx += 1;
                    ep_hi = (ep_idx as u32) << 16;
                    ep_end = if ep_idx < n_cuts {
                        spill.cuts[ep_idx][a]
                    } else {
                        count
                    };
                }
                let take = rem
                    .min(CHUNK - q_pos)
                    .min((ep_end - q_seen) as usize);

                // Sequential 8-wide SIMD-vectorizable forward wiring: edges[dst + t] = pack | s[t]
                let pack = code_shifted | ep_hi;
                let d_slice = &mut edges[dst..dst + take];
                let s_bytes = &chunk_slice[2 * q_pos..2 * (q_pos + take)];
                for (d, &s2) in d_slice.iter_mut().zip(s_bytes.as_chunks::<2>().0.iter()) {
                    *d = pack | u32::from(u16::from_le_bytes(s2));
                }
                dst += take;
                q_pos += take;
                q_seen += take as u32;
                rem -= take;
            }
        }
        k_base = k_end;
    }
}
