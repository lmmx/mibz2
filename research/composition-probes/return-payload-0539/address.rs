#![forbid(unsafe_code)]
use super::{Band, Kernel, LONG};

#[derive(Default)]
pub(super) struct Address {
    pub(super) small: Vec<u8>,
    pub(super) ext: Vec<[u32; 2]>,
    keys: Vec<u16>,
    next: [usize; 5],
    pub(super) active: bool,
}
impl Address {
    pub(super) fn view<'a>(&'a self, k: u32, long: &'a [u8]) -> &'a [u8] {
        let k = k as usize;
        let w = k & 15;
        if w != 0 {
            &self.small[2 * k..2 * k + w]
        } else {
            let [p, q] = self.ext[k >> 4];
            &long[p as usize..q as usize]
        }
    }
    // The first 256 slots are the alphabet, followed by at least
    // two bytes per original nonliteral. Edits, even to one byte,
    // transfer only after the last consultation of RLE candidates.
    fn add(&mut self, o: &mut Kernel, i: usize) -> Option<u32> {
        let len = o.lens[i] as usize;
        let k = if (1..=10).contains(&len) {
            let group = [0, 0, 1, 2, 2, 3, 4, 4, 4, 4, 4][len];
            let index = self.next[group];
            if index >= 1024 {
                return None;
            }
            self.next[group] = index + 1;
            if self.next[3] + self.next[2].max(self.next[4]) > 1024 {
                return None;
            }
            let row = if len == 5 { 1023 - index } else { index };
            let k = row * 16 + len;
            self.small[2 * k..2 * k + len].copy_from_slice(&o.inline16[i][..len]);
            k
        } else {
            let k = 16 * self.ext.len();
            if k >= 16383 {
                return None;
            }
            let span = if len == LONG as usize {
                let s = &o.inline16[i];
                [
                    u32::from_le_bytes(s[..4].try_into().unwrap()),
                    u32::from_le_bytes(s[4..8].try_into().unwrap()),
                ]
            } else {
                let p = o.spelling.len();
                o.spelling.extend_from_slice(&o.inline16[i][..len]);
                [p as u32, o.spelling.len() as u32]
            };
            self.ext.push(span);
            k
        };
        self.keys.push(k as u16);
        Some(k as u32)
    }
    pub(super) fn prepare(&mut self, o: &mut Kernel, bits: u32) {
        self.active = false;
        if bits > 18 || !o.rle_meta.positioned || !o.rle_meta.interior_bands.is_empty() {
            return;
        }
        self.keys.clear();
        self.ext.clear();
        self.small.resize(32768 + 16, 0);
        self.next = [256, 0, 0, 0, 0];
        self.keys.reserve(o.lens.len());
        for a in 0..256 {
            let k = 16 * a + 1;
            self.keys.push(k as u16);
            self.small[2 * k] = a as u8;
        }
        let saved = o.spelling.len();
        for i in 256..o.lens.len() {
            if self.add(o, i).is_none() {
                o.spelling.truncate(saved);
                return;
            }
        }
        // The old labels are still intact until the entire dictionary fits.
        for b in &mut o.bands {
            *b = Band::new(b.end(), b.dst(), u32::from(self.keys[b.code() as usize]));
        }
        self.active = true;
    }
    pub(super) fn edited(&mut self, o: &mut Kernel, m: usize, bits: u32) -> Option<()> {
        if !self.active {
            return Some(());
        }
        // edited_length appends exactly one word per modified source row.
        let saved = self.keys.len();
        assert_eq!(saved + o.rle_meta.revert.len(), o.lens.len());
        let long = o.spelling.len();
        for i in saved..o.lens.len() {
            if self.add(o, i).is_none() {
                self.keys.truncate(saved);
                o.spelling.truncate(long);
                let mut rev = [u16::MAX; 16384];
                for (i, &k) in self.keys.iter().enumerate() {
                    rev[k as usize] = i as u16;
                }
                let mask = (1 << bits) - 1;
                // Reconstruct ordinary wire, then reapply original edit indices.
                for &(x, e) in &o.rle_meta.revert {
                    o.edges[x] = e;
                }
                for e in &mut o.edges[..m] {
                    *e = (*e & mask) | (u32::from(rev[(*e >> bits) as usize]) << bits);
                }
                for b in &mut o.bands {
                    *b = Band::new(b.end(), b.dst(), u32::from(rev[b.code() as usize]));
                }
                for (j, &(x, e)) in o.rle_meta.revert.iter().enumerate() {
                    o.edges[x] = (e & mask) | (((saved + j) as u32) << bits);
                }
                self.active = false;
                return Some(());
            }
        }
        for i in saved..o.lens.len() {
            let x = o.rle_meta.revert[i - saved].0;
            let e = o.edges[x];
            assert_eq!((e >> bits) as usize, i);
            let k = u32::from(self.keys[i]);
            o.edges[x] = (e & ((1 << bits) - 1)) | (k << bits);
        }
        Some(())
    }
    // Harness-only. These ordinal names let us price the constructor
    // without prematurely adding a reader.
    pub(super) fn inverse(&self, o: &Kernel) -> [u16; 16384] {
        let mut rev = [u16::MAX; 16384];
        assert_eq!(self.keys.len(), o.lens.len());
        for (i, &key) in self.keys.iter().enumerate() {
            assert!(key < 16383);
            let k = key as usize;
            assert_eq!(std::mem::replace(&mut rev[k], i as u16), u16::MAX);
            let old = if o.lens[i] == LONG {
                super::long_word(&o.inline16[i], &o.spelling)
            } else {
                &o.inline16[i][..o.lens[i] as usize]
            };
            assert!(old == self.view(k as u32, &o.spelling));
        }
        rev
    }
    #[inline(never)]
    pub(super) fn rollback(&mut self, o: &mut Kernel, m: usize, bits: u32) {
        if !self.active {
            return;
        }
        let rev = self.inverse(o);
        for edge in &mut o.edges[..m] {
            let x = rev[(*edge >> bits) as usize];
            assert_ne!(x, u16::MAX);
            *edge = (*edge & ((1 << bits) - 1)) | (u32::from(x) << bits);
        }
        for b in &mut o.bands {
            *b = Band::new(b.end(), b.dst(), u32::from(rev[b.code() as usize]));
        }
        self.active = false;
    }
}
