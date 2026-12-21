//! Minimal clean-room bzip2 block reader (`#![forbid(unsafe_code)]`, zero deps).
//! Extracts exact per-block BWT input `ll`, symbol `counts`, raw MTF indices,
//! run counts, and Open-block classification matching `bwt-ref-points`.

#![forbid(unsafe_code)]

#[allow(dead_code)]
pub struct RawBlock {
    pub ll: Vec<u8>,
    pub counts: [u32; 256],
    pub mtf_indices: Vec<u8>,
    pub run_syms: Vec<u8>,
    pub run_widths: Vec<u32>,
    pub orig_ptr: u32,
    pub crc: u32,
    pub is_open: bool,
}

struct BitReader<'a> {
    data: &'a [u8],
    pos: usize,
    buf: u64,
    bits: u32,
}

impl<'a> BitReader<'a> {
    fn new(data: &'a [u8]) -> Self {
        Self { data, pos: 0, buf: 0, bits: 0 }
    }
    #[inline]
    fn fill(&mut self) {
        while self.bits <= 56 && self.pos < self.data.len() {
            self.buf = (self.buf << 8) | (self.data[self.pos] as u64);
            self.pos += 1;
            self.bits += 8;
        }
    }
    #[inline]
    fn read(&mut self, n: u32) -> Option<u32> {
        if n == 0 {
            return Some(0);
        }
        self.fill();
        if self.bits < n {
            return None;
        }
        self.bits -= n;
        let val = (self.buf >> self.bits) & ((1u64 << n) - 1);
        Some(val as u32)
    }
    #[inline]
    fn read64(&mut self, n: u32) -> Option<u64> {
        let hi = self.read(n - 32)? as u64;
        let lo = self.read(32)? as u64;
        Some((hi << 32) | lo)
    }
    fn align_byte(&mut self) {
        let rem = self.bits & 7;
        self.bits -= rem;
    }
}

#[derive(Clone)]
struct HuffTable {
    min_len: usize,
    max_len: usize,
    base: [i32; 24],
    limit: [i32; 24],
    perm: Vec<u16>,
}

impl HuffTable {
    fn build(lens: &[u8]) -> Self {
        let min_len = *lens.iter().min().unwrap_or(&1) as usize;
        let max_len = *lens.iter().max().unwrap_or(&1) as usize;
        let mut perm = Vec::with_capacity(lens.len());
        let mut base = [0i32; 24];
        let mut limit = [0i32; 24];
        for l in min_len..=max_len {
            for (s, &sl) in lens.iter().enumerate() {
                if sl as usize == l {
                    perm.push(s as u16);
                }
            }
        }
        for &sl in lens {
            base[(sl as usize) + 1] += 1;
        }
        for i in 1..24 {
            base[i] += base[i - 1];
        }
        let mut vec_code = 0i32;
        for i in min_len..=max_len {
            vec_code += base[i + 1] - base[i];
            limit[i] = vec_code - 1;
            vec_code <<= 1;
        }
        for i in (min_len + 1)..=max_len {
            base[i] = ((limit[i - 1] + 1) << 1) - base[i];
        }
        Self { min_len, max_len, base, limit, perm }
    }

    #[inline]
    fn decode(&self, br: &mut BitReader<'_>) -> u16 {
        let mut zn = self.min_len;
        let mut zvec = br.read(zn as u32).expect("truncated huffman symbol") as i32;
        while zvec > self.limit[zn] {
            zn += 1;
            assert!(zn <= self.max_len, "corrupt huffman code");
            let b = br.read(1).expect("truncated huffman bit") as i32;
            zvec = (zvec << 1) | b;
        }
        self.perm[(zvec - self.base[zn]) as usize]
    }
}

pub fn read_open_blocks(data: &[u8]) -> Vec<RawBlock> {
    let mut br = BitReader::new(data);
    let mut blocks = Vec::new();
    while br.bits >= 32 || br.pos + 4 <= data.len() {
        let Some(h0) = br.read(8) else { break };
        let Some(h1) = br.read(8) else { break };
        let Some(h2) = br.read(8) else { break };
        let Some(h3) = br.read(8) else { break };
        if [h0 as u8, h1 as u8, h2 as u8] != *b"BZh" || !(b'1'..=b'9').contains(&(h3 as u8)) {
            break;
        }
        loop {
            let Some(magic) = br.read64(48) else { break };
            if magic == 0x1772_4538_5090 {
                let _combined_crc = br.read(32);
                br.align_byte();
                break;
            }
            assert_eq!(magic, 0x3141_5926_5359, "bad bzip2 block magic {magic:#x}");
            let crc = br.read(32).unwrap();
            let randomised = br.read(1).unwrap();
            assert_eq!(randomised, 0, "randomised bzip2 blocks unsupported");
            let orig_ptr = br.read(24).unwrap();

            let used_hi = br.read(16).unwrap();
            let mut seq_to_unseq = [0u8; 256];
            let mut n_in_use = 0usize;
            for i in 0..16 {
                if (used_hi >> (15 - i)) & 1 != 0 {
                    let lo = br.read(16).unwrap();
                    for j in 0..16 {
                        if (lo >> (15 - j)) & 1 != 0 {
                            seq_to_unseq[n_in_use] = (i * 16 + j) as u8;
                            n_in_use += 1;
                        }
                    }
                }
            }
            let alpha_size = n_in_use + 2;
            let eob = (n_in_use + 1) as u16;

            let n_groups = br.read(3).unwrap() as usize;
            let n_selectors = br.read(15).unwrap() as usize;
            let mut sel_mtf: [u8; 6] = [0, 1, 2, 3, 4, 5];
            let mut selectors = Vec::with_capacity(n_selectors);
            for _ in 0..n_selectors {
                let mut j = 0usize;
                while br.read(1).unwrap() != 0 {
                    j += 1;
                    assert!(j < n_groups, "bad selector index");
                }
                let v = sel_mtf[j];
                for k in (1..=j).rev() {
                    sel_mtf[k] = sel_mtf[k - 1];
                }
                sel_mtf[0] = v;
                selectors.push(v);
            }

            let mut tables = Vec::with_capacity(n_groups);
            for _ in 0..n_groups {
                let mut len = br.read(5).unwrap() as i32;
                let mut lens = vec![0u8; alpha_size];
                for slot in lens.iter_mut() {
                    while br.read(1).unwrap() != 0 {
                        if br.read(1).unwrap() == 0 {
                            len += 1;
                        } else {
                            len -= 1;
                        }
                    }
                    assert!((1..=20).contains(&len), "bad huffman length {len}");
                    *slot = len as u8;
                }
                tables.push(HuffTable::build(&lens));
            }

            let mut mtf: [u8; 256] = std::array::from_fn(|i| i as u8);
            let mut ll = Vec::with_capacity(900_000);
            let mut mtf_indices = Vec::with_capacity(120_000);
            let mut counts = [0u32; 256];
            let mut sel_idx = 0usize;
            let mut group_pos = 0usize;
            let mut cur_tbl = &tables[selectors[0] as usize];
            let mut run_acc = 0usize;
            let mut run_bit = 0u32;

            loop {
                if group_pos == 0 {
                    cur_tbl = &tables[selectors[sel_idx] as usize];
                    sel_idx += 1;
                    group_pos = 50;
                }
                group_pos -= 1;
                let sym = cur_tbl.decode(&mut br);
                if sym == eob {
                    if run_acc > 0 {
                        let b = seq_to_unseq[mtf[0] as usize];
                        ll.resize(ll.len() + run_acc, b);
                        counts[b as usize] += run_acc as u32;
                    }
                    break;
                } else if sym == 0 {
                    run_acc += 1usize << run_bit;
                    run_bit += 1;
                } else if sym == 1 {
                    run_acc += 2usize << run_bit;
                    run_bit += 1;
                } else {
                    if run_acc > 0 {
                        let b = seq_to_unseq[mtf[0] as usize];
                        ll.resize(ll.len() + run_acc, b);
                        counts[b as usize] += run_acc as u32;
                        run_acc = 0;
                        run_bit = 0;
                    }
                    let idx = (sym - 1) as usize;
                    let m = mtf[idx];
                    mtf.copy_within(0..idx, 1);
                    mtf[0] = m;
                    let b = seq_to_unseq[m as usize];
                    ll.push(b);
                    counts[b as usize] += 1;
                    mtf_indices.push(idx as u8);
                }
            }

            let mut run_syms = Vec::new();
            let mut run_widths = Vec::new();
            if !ll.is_empty() {
                let mut cur = ll[0];
                let mut w = 1u32;
                for &b in &ll[1..] {
                    if b == cur {
                        w += 1;
                    } else {
                        run_syms.push(cur);
                        run_widths.push(w);
                        cur = b;
                        w = 1;
                    }
                }
                run_syms.push(cur);
                run_widths.push(w);
            }
            let n = ll.len();
            let is_open = n >= 65_536 && run_widths.len() * 100 < n * 21;
            if is_open {
                blocks.push(RawBlock {
                    ll,
                    counts,
                    mtf_indices,
                    run_syms,
                    run_widths,
                    orig_ptr,
                    crc,
                    is_open,
                });
            }
        }
    }
    blocks
}
