//! Read the observer's post-edit state. This is offline data, never a decoder fast path.
#![forbid(unsafe_code)]
use std::path::Path;

pub struct Block {
    pub m: usize,
    pub root: usize,
    pub bits: usize,
    pub end: usize,
    pub thick: usize,
    pub links: Vec<u32>,
    pub lens: Vec<u8>,
    pub slots: Vec<[u8; 16]>,
    pub long: Vec<u8>,
    pub bands: Vec<(usize, usize, usize)>,
}

impl Block {
    pub fn read(file: &Path) -> Self {
        let bytes = std::fs::read(file).unwrap();
        let head: [usize; 8] = std::array::from_fn(|i| {
            u32::from_le_bytes(bytes[4 * i..4 * i + 4].try_into().unwrap()) as usize
        });
        let [m, root, bits, end, words, ls, nb, thick] = head;
        assert_eq!(bytes.len(), 32 + 4 * m + 17 * words + ls + 8 * nb);
        assert!((96..=900000).contains(&m) && root < m && (1..=20).contains(&bits));
        let mut tail = &bytes[32..];
        let mut take = |n: usize| {
            let (head, rest) = tail.split_at(n);
            tail = rest;
            head
        };
        let links = take(4 * m)
            .as_chunks::<4>()
            .0
            .iter()
            .map(|&w| u32::from_le_bytes(w))
            .collect();
        let lens = take(words).to_vec();
        let slots = take(16 * words).as_chunks::<16>().0.to_vec();
        let long = take(ls).to_vec();
        let mut k = 0;
        let mut bands = Vec::new();
        for &b in take(8 * nb).as_chunks::<8>().0 {
            let b = u64::from_le_bytes(b) as usize;
            let hi = b & 0xfffff;
            let dst = (b >> 20) & 0xfffff;
            let span = hi - k;
            assert!(hi > k && hi <= m && dst + span <= m && (b >> 40) < words);
            bands.push((dst, span, b >> 40));
            k = hi;
        }
        assert_eq!(k, m);
        let out = Self {
            m,
            root,
            bits,
            end,
            thick,
            links,
            lens,
            slots,
            long,
            bands,
        };
        assert!(m <= (1 << bits) && words <= ((u32::MAX >> bits) as usize).min(65535));
        assert!((256..=65535).contains(&words) && (1..=1_800_000).contains(&end));
        assert!((0..256).all(|i| out.word(i) == [i as u8]));
        assert!(out.lens.iter().all(|&l| l <= 16 || l == 255));
        // A return to root exactly at m proves all m vertices were checked.
        let mut x = root;
        let mut count = 0;
        for i in 0..m {
            assert!(i == 0 || x != root);
            count += out.word(out.code(x)).len();
            x = out.target(x);
        }
        assert_eq!((x, count), (root, end));
        out
    }

    pub fn target(&self, x: usize) -> usize {
        self.links[x] as usize & ((1 << self.bits) - 1)
    }
    pub fn code(&self, x: usize) -> usize {
        self.links[x] as usize >> self.bits
    }
    pub fn word(&self, c: usize) -> &[u8] {
        let slot = &self.slots[c];
        let len = self.lens[c] as usize;
        if len == 255 {
            let lo = u32::from_le_bytes(slot[0..4].try_into().unwrap()) as usize;
            let hi = u32::from_le_bytes(slot[4..8].try_into().unwrap()) as usize;
            &self.long[lo..hi]
        } else {
            &slot[..len]
        }
    }
}
pub fn blocks(dir: &Path) -> Vec<Block> {
    let mut blocks: Vec<_> = std::fs::read_dir(dir)
        .unwrap()
        .map(|f| Block::read(&f.unwrap().path()))
        .collect();
    blocks.sort_by_key(|b| (b.root, b.m, b.end));
    assert!(!blocks.is_empty());
    blocks
}
