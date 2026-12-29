// Opportunity only. Uses the finished pages and text, never an input to a candidate.
#![forbid(unsafe_code)]
use std::collections::HashSet;
struct Reader<'a>(&'a [u8]);
impl<'a> Reader<'a> {
    fn bytes(&mut self, n: usize) -> &'a [u8] {
        let (a, b) = self.0.split_at(n);
        self.0 = b;
        a
    }
    fn read(&mut self) -> usize {
        u32::from_le_bytes(self.bytes(4).try_into().unwrap()) as usize
    }
}
fn main() {
    let buf = std::fs::read(std::env::args().nth(1).unwrap()).unwrap();
    let mut r = Reader(&buf);
    let mut i = 0;
    println!("i,n,m,long,k,kind,hits,one,long_saved,bytes");
    while !r.0.is_empty() {
        let [m, root, bits, end, nc] = std::array::from_fn(|_| r.read());
        let edges: Vec<_> = (0..m).map(|_| r.read()).collect();
        let dict: Vec<_> = (0..nc)
            .map(|_| {
                let t = r.read();
                r.bytes(t)
            })
            .collect();
        let marker = r.read();
        let seg = marker & !(1 << 30);
        assert_eq!(seg, 96);
        let mut order = vec![];
        let mut index = vec![usize::MAX; m];
        let mut names = vec![];
        let mut text = vec![];
        let mut body = vec![0usize];
        let mut ones = vec![0usize];
        let mut longs = vec![0usize];
        let mut pages = vec![];
        let mut x = root;
        for _ in 0..seg {
            while r.read() != 65535 {
                let z = r.read();
                assert!(z <= 1024);
                pages.push(names.len()..names.len() + z);
                for pair in r.bytes(z * 2).chunks_exact(2) {
                    let e = edges[x];
                    let label = u16::from_le_bytes(pair.try_into().unwrap());
                    assert_eq!(label as usize, e >> bits);
                    assert_eq!(std::mem::replace(&mut index[x], names.len()), usize::MAX);
                    order.push(x);
                    x = e & ((1 << bits) - 1);
                    names.push(label);
                    let w = dict[label as usize];
                    text.extend_from_slice(w);
                    body.push(text.len());
                    ones.push(ones.last().unwrap() + usize::from(w.len() == 1));
                    longs.push(longs.last().unwrap() + usize::from(w.len() > 16));
                }
            }
        }
        assert_eq!((text.len(), names.len(), x), (end, m, root));
        for k in [2, 4, 8, 16, 32, 64] {
            let mut bycode = HashSet::new();
            let mut bytext = HashSet::new();
            let mut prior = HashSet::new();
            let mut next = 0;
            let mut hits = [[0usize; 4]; 6];
            for p in &pages {
                for at in (p.start..p.end).step_by(k) {
                    if at + k > p.end {
                        continue;
                    }
                    while next + k <= at {
                        prior.insert(&names[next..next + k]);
                        next += 1;
                    }
                    let words = &names[at..at + k];
                    let bytes = &text[body[at]..body[at + k]];
                    let key = order[at];
                    let previous = [key.wrapping_sub(1), key + 1]
                        .into_iter()
                        .filter(|&o| o < m && index[o] + k <= at);
                    let mut equal = false;
                    let mut stride = false;
                    for adj in previous {
                        let a = index[adj];
                        if &names[a..a + k] != words {
                            continue;
                        }
                        equal = true;
                        stride |= (0..k).all(|q| order[at + q] + adj == order[a + q] + key);
                    }
                    for (j, ok) in [
                        true,
                        !bycode.insert(words),
                        !bytext.insert(bytes),
                        prior.contains(words),
                        equal,
                        stride,
                    ]
                    .into_iter()
                    .enumerate()
                    {
                        if ok {
                            let s = &mut hits[j];
                            s[0] += 1;
                            s[1] += ones[at + k] - ones[at];
                            s[2] += longs[at + k] - longs[at];
                            s[3] += bytes.len();
                        }
                    }
                }
            }
            for (tag, [a, b, c, d]) in [
                "whole",
                "aligned",
                "payload",
                "unaligned",
                "neighbor",
                "parallel",
            ]
            .into_iter()
            .zip(hits)
            {
                println!("{i},{end},{m},{},{k},{tag},{a},{b},{c},{d}", longs[m]);
            }
        }
        i += 1;
    }
    assert_eq!(i, 117)
}
