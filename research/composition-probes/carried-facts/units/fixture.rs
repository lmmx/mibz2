//! Only the first 117 Open blocks. Keep distributions, never decoder addresses.
use std::io::Read;

#[derive(Default)]
pub struct Input {
    pub words: Vec<(u64, u64)>,
    pub thin: Vec<u16>,
    pub filled: Vec<u32>,
    pub clips: Vec<u32>,
    pub sequence: Vec<(u32, u32)>,
    pub codes: Vec<u16>,
    pub marked: Vec<u16>,
    pub pairs: Vec<u32>,
    pub widths: Vec<u8>,
    pub longs: Vec<usize>,
    pub moves: usize,
}

fn load(v: &[u32]) -> Input {
    let mut x = Input::default();
    let mut k = 0;
    while k < v.len() {
        let (kind, n) = (v[k], v[k + 1] as usize);
        let entries = &v[k + 2..k + 2 + n];
        match kind {
            3 => {
                for w in entries[1..].chunks_exact(64) {
                    let mut a = 0;
                    let mut b = 0;
                    for (idx, &s) in w.iter().enumerate() {
                        a |= u64::from(s > 1) << idx;
                        b |= u64::from(s == 1) << idx;
                    }
                    x.words.push((a, b));
                }
            }
            4 => {
                let mut hist = [0u32; 256];
                for &r in &entries[1..] {
                    let a = r >> 8;
                    let w = r & 255;
                    let h = &mut hist[a as usize];
                    x.thin.push(r as u16);
                    x.filled.push((*h << 12) | ((w - 1) << 8) | a);
                    *h += w;
                }
            }
            7 => {
                let mut d = entries[0];
                for group in entries[2..].chunk_by(|a, b| a >> 17 == b >> 17) {
                    x.clips.push(group.len() as u32);
                    x.sequence.push((d, group.len() as u32));
                    d += group.len() as u32;
                }
            }
            9 => {
                let slots = entries[1] as usize;
                assert!(slots <= 8192);
                if x.widths.is_empty() {
                    x.widths.resize(slots, 0);
                }
                for &e in &entries[2..] {
                    let c = e as u16;
                    let l = e >> 16;
                    x.widths[c as usize] = if l > 16 { 255 } else { l as u8 };
                    x.codes.push(c);
                    x.marked.push(c | if l > 16 { 8192 } else { 0 });
                }
                for pair in entries[2..].chunks_exact(2) {
                    x.pairs.push((pair[0] & 65535) | (pair[1] << 16));
                }
            }
            11 => {}
            12 => {
                for p in entries.chunks_exact(2) {
                    let l = p[0] as usize;
                    if l.next_multiple_of(32) - l <= p[1] as usize {
                        x.longs.push(l);
                        x.moves += if l <= 64 { 4 } else { 2 * (l / 64 + 1) };
                    }
                }
            }
            _ => panic!("unexpected record"),
        }
        k += 2 + n;
    }
    assert_eq!(
        x.codes.len(),
        x.clips.iter().map(|&w| w as usize).sum::<usize>()
    );
    x
}

pub fn read() -> Vec<Input> {
    let path = std::env::args().nth(1).unwrap();
    let mut f = std::io::BufReader::new(std::fs::File::open(path).unwrap());
    let rows = include_str!("../results/counts.tsv");
    let m = rows
        .lines()
        .next()
        .unwrap()
        .split('\t')
        .position(|k| k == "m")
        .unwrap();
    let mut all = vec![];
    for line in rows
        .lines()
        .skip(1)
        .filter(|r| r.split('\t').nth(m) != Some("0"))
        .take(117)
    {
        let want = line.split('\t').next().unwrap().parse::<u32>().unwrap();
        let mut h = [0u8; 8];
        f.read_exact(&mut h).unwrap();
        assert_eq!(u32::from_le_bytes(h[..4].try_into().unwrap()), want);
        let n = u32::from_le_bytes(h[4..].try_into().unwrap()) as usize;
        let mut a = vec![0u8; 4 * n];
        f.read_exact(&mut a).unwrap();
        let v = a
            .as_chunks::<4>()
            .0
            .iter()
            .copied()
            .map(u32::from_le_bytes)
            .collect::<Vec<_>>();
        all.push(load(&v));
    }
    assert_eq!(all.len(), 117);
    assert_eq!(f.read(&mut [0; 1]).unwrap(), 0);
    all
}
