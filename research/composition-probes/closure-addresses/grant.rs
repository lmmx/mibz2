//! Read private, locally reproduced programs, outside the measured intervals.
use std::io::{BufReader, Read};

#[derive(Debug, Clone, Copy)]
pub struct Edge {
    pub next: u32,
    pub word: u32,
}

pub struct Grant {
    pub edges: Vec<Edge>,
    pub lengths: Vec<u8>,
    pub text: Vec<u8>,
    pub raw: Vec<u8>,
    pub crc: u32,
    pub root: u32,
}

fn u(input: &mut impl Read) -> u32 {
    let mut b = [0; 4];
    input.read_exact(&mut b).unwrap();
    u32::from_le_bytes(b)
}

fn get(input: &mut impl Read, count: usize) -> Vec<u8> {
    let mut b = vec![0; count];
    input.read_exact(&mut b).unwrap();
    b
}

pub fn each(path: &str, mut run: impl FnMut(usize, &Grant)) {
    let mut f = BufReader::new(std::fs::File::open(path).unwrap());
    let (mut visits, mut records, mut total, mut raw_bytes) = (0, 0, 0, 0);
    for block in 0..431 {
        assert_eq!(u(&mut f) as usize, block);
        let n = u(&mut f) as usize;
        let root = u(&mut f);
        let m = u(&mut f) as usize;
        let w = u(&mut f) as usize;
        let crc = u(&mut f);
        assert!(m <= 131072 && w <= 32768 && root < m as u32);
        let edges: Vec<_> = (0..m)
            .map(|_| Edge {
                next: u(&mut f),
                word: u(&mut f),
            })
            .collect();
        let lengths = get(&mut f, w);
        let size: usize = lengths.iter().map(|&x| x as usize).sum();
        assert!(size < 1 << 24 && !lengths.contains(&0));
        let text = get(&mut f, size);
        let raw = get(&mut f, n);
        let mut x = root;
        let mut seen = vec![false; m];
        let mut refs = vec![false; w];
        let mut sum = 0;
        for _ in 0..m {
            assert!(!std::mem::replace(&mut seen[x as usize], true));
            let e = edges[x as usize];
            refs[e.word as usize] = true;
            sum += lengths[e.word as usize] as usize;
            x = e.next;
        }
        assert_eq!((x, sum), (root, n));
        assert!(!refs.contains(&false));
        run(
            block,
            &Grant {
                edges,
                lengths,
                text,
                raw,
                crc,
                root,
            },
        );
        visits += m;
        records += w;
        total += size;
        raw_bytes += n;
    }
    assert_eq!(
        (visits, records, total, raw_bytes),
        (19051907, 2339896, 38642706, 209706557)
    );
    assert_eq!(f.read(&mut [0; 1]).unwrap(), 0);
}
