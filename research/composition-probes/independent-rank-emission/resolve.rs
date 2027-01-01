//! E10 nonconsecutive successors. Offline oracle on fully checked, post-edit specimens.
#![forbid(unsafe_code)]
#[allow(dead_code)]
mod specimen;
use specimen::{blocks, Block};
use std::path::Path;
fn run(b: &Block) -> [usize; 11] {
    let n = b.bands.len();
    let mask = (1u32 << b.bits) - 1;
    let stop = ((u32::MAX >> b.bits) as usize).min(65535);
    let words = b.lens.len();
    let mut extra: Vec<Vec<u8>> = Vec::new();
    let get = |c: usize| b.word(c);
    let mut edges = b.links.clone();
    let mut owner = vec![n; b.m];
    let mut code = Vec::new();
    for (i, &(x, w, _)) in b.bands.iter().enumerate() {
        assert!(owner[x..x + w].iter().all(|&v| v == n));
        owner[x..x + w].fill(i);
        assert!((x + 1..x + w).all(|z| b.target(z - 1) < b.target(z)));
        code.push(
            (x + 1..x + w)
                .all(|z| b.code(z) == b.code(x))
                .then(|| b.code(x)),
        );
    }
    let mut pins: [usize; 96] = std::array::from_fn(|i| (b.root + i * b.m / 96) % b.m);
    pins.sort();
    assert!(pins.windows(2).all(|a| a[0] < a[1]));
    let mut hidden = vec![false; b.m];
    let (mut potential, mut earlier, mut unpinned, mut fit, mut multi, mut deleted) =
        (0, 0, 0, 0, 0, 0);
    for (i, &(x, w, _)) in b.bands.iter().enumerate() {
        let Some(c) = code[i] else { continue };
        let (lo, hi) = (b.target(x), b.target(x + w - 1));
        let j = owner[lo];
        if j != owner[hi] {
            continue;
        }
        let Some(d) = code[j] else { continue };
        potential += w;
        if j >= i {
            continue;
        }
        earlier += w;
        if pins
            .get(pins.partition_point(|&v| v < lo))
            .is_some_and(|&v| v <= hi)
        {
            continue;
        }
        unpinned += w;
        let e = get(c);
        let f = if d < words { get(d) } else { &extra[d - words] };
        if e.len() + f.len() > 16 {
            continue;
        }
        fit += w;
        let new = words + extra.len();
        if new >= stop {
            continue;
        }
        if d >= words {
            multi += w;
        }
        extra.push([e, f].concat());
        code[i] = Some(new);
        let tag = (new as u32) << b.bits;
        for z in x..x + w {
            let y = b.target(z);
            assert_eq!(owner[y], j);
            assert_eq!((edges[y] >> b.bits) as usize, d);
            assert!(!std::mem::replace(&mut hidden[y], true));
            edges[z] = (edges[y] & mask) | tag;
        }
        deleted += w;
    }
    assert!(pins.iter().all(|&p| !hidden[p]));
    let mut output = Vec::with_capacity(b.end);
    let mut x = b.root;
    for _ in 0..b.m {
        output.extend_from_slice(get(b.code(x)));
        x = b.target(x);
    }
    assert_eq!((output.len(), x), (b.end, b.root));
    let (mut p, mut at) = (b.root, 0);
    for _ in 0..b.m - deleted {
        assert!(!std::mem::replace(&mut hidden[p], true));
        let c = (edges[p] >> b.bits) as usize;
        let bytes = if c < words { get(c) } else { &extra[c - words] };
        assert_eq!(bytes, &output[at..at + bytes.len()]);
        at += bytes.len();
        p = (edges[p] & mask) as usize;
    }
    assert_eq!((p, at), (b.root, b.end));
    assert!(hidden.into_iter().all(|v| v));
    [
        b.m,
        n,
        potential,
        earlier,
        unpinned,
        fit,
        deleted,
        multi,
        extra.len(),
        stop - words - extra.len(),
        at,
    ]
}
fn main() {
    println!("visits bands same_band earlier unpinned fit deleted cascaded slots spare bytes");
    for b in blocks(Path::new(&std::env::args().nth(1).unwrap())) {
        println!("{}", run(&b).map(|n| n.to_string()).join(" "));
    }
}
