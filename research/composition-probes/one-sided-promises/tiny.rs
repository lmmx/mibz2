//! Independent pointwise translation, for arbitrary partial permutations,
//! plus fully marked LF columns and a public-width guard.
#![forbid(unsafe_code)]
mod order;
use order::{acquire, final_slot, run, slots, CERT};
type Path = Vec<(usize, Vec<u8>)>;

fn header(p: &[Option<(usize, u8)>]) -> (usize, Vec<u32>) {
    let mut h = vec![];
    let mut i = 0;
    while i < p.len() {
        let Some((j, c)) = p[i] else {
            i += 1;
            continue;
        };
        let mut w = 1;
        while p.get(i + w) == Some(&Some((j + w, c))) {
            w += 1;
        }
        h.extend([i as u32, j as u32, (w as u32) * 256 + u32::from(c)]);
        i += w;
    }
    let s = h.len() / 3;
    let mut ord = (0..s as u32).collect::<Vec<_>>();
    ord.sort_unstable_by_key(|&k| h[3 * k as usize + 1]);
    h.extend(ord);
    (s, h)
}
fn plain(p: &[Option<(usize, u8)>]) -> Path {
    let mut incoming = vec![false; p.len()];
    let mut rank = vec![];
    let mut q = 0;
    for a in p {
        rank.push(q);
        if let Some((j, _)) = a {
            assert!(!std::mem::replace(&mut incoming[*j], true));
        } else {
            q += 1;
        }
    }
    let mut out = vec![];
    for (mut i, b) in incoming.into_iter().enumerate() {
        if b {
            continue;
        }
        let mut path = vec![];
        while let Some((j, c)) = p[i] {
            path.push(c);
            assert!(path.len() < p.len());
            i = j;
        }
        path.reverse();
        out.push((rank[i], path));
    }
    assert_eq!(q, out.len());
    out
}

#[derive(Default)]
struct Tests {
    count: usize,
    off: usize,
    same: usize,
    fast: usize,
    split: usize,
    ties: usize,
    poisoned: usize,
}
impl Tests {
    fn trial<const F: bool>(&mut self, p: &[Option<(usize, u8)>], oracle: &Path, fill: u32) {
        let n = p.len();
        let m = oracle.len();
        let (s, h) = header(p);
        let mut store = vec![[fill; 4]; slots(s).unwrap()];
        let mut ret = [u32::MAX; 257];
        let mut first = [0u32; 256];
        for (j, v) in first.iter_mut().enumerate() {
            *v = (j * n / 256) as u32;
        }
        let mut a = acquire::<F>(
            n as u32,
            m as u32,
            s,
            &h,
            &mut store,
            &first,
            &mut ret,
            |c| u32::from(c) + 1,
        )
        .unwrap();
        assert_eq!(ret[256], m as u32);
        let mut last = 0;
        let mut good = 0;
        for (&k, &answer) in first.iter().zip(&ret) {
            while last < k as usize {
                good += u32::from(p[last].is_none());
                last += 1;
            }
            assert_eq!(answer, good);
        }
        let mut book = vec![vec![]];
        for c in 0..=4u8 {
            book.push(vec![c]);
        }
        run::<F, true>(&mut a, &mut store, |x, y| {
            if x == 0 || y == 0 {
                return Some(x | y);
            }
            let mut z = book[x as usize].clone();
            z.extend_from_slice(&book[y as usize]);
            book.push(z);
            Some((book.len() - 1) as u32)
        })
        .unwrap_or_else(|| panic!("rejected {p:?}"));
        let mut i = a.first;
        let mut result = vec![];
        let mut f = 0;
        while i != 0 {
            let (next, w, dst, id) = final_slot(store[i as usize]);
            assert!(w > 0 && (w + dst) as usize <= m);
            for d in dst..dst + w {
                result.push((d as usize, book[id as usize].clone()));
            }
            f += 1;
            assert!(f <= m);
            i = next;
        }
        assert_eq!(&result, oracle, "{p:?} forward={F}");
        assert_eq!(f, a.bill.final_count);
        assert_eq!(a.bill.initial, s + a.bill.domain_gaps + a.bill.image_gaps);
        if F {
            self.same += usize::from(a.bill.same > 0);
            self.fast += usize::from(a.bill.adjacency > 0);
            self.split += usize::from(a.bill.reverse_split > 0);
            self.ties += usize::from(a.bill.ties > 0);
            self.poisoned += usize::from(fill != 0);
        }
    }
    fn check(&mut self, p: &[Option<(usize, u8)>]) {
        let oracle = plain(p);
        if oracle.is_empty() {
            return;
        }
        self.off += usize::from(oracle.iter().map(|z| 1 + z.1.len()).sum::<usize>() < p.len());
        self.count += 1;
        self.trial::<true>(p, &oracle, 0xa5a5_a5a5);
        self.trial::<false>(p, &oracle, 0xffff_ffff);
    }
    fn partial(&mut self, p: &mut [Option<(usize, u8)>], i: usize, bits: u32) {
        if i == p.len() {
            self.check(p);
            return;
        }
        p[i] = None;
        self.partial(p, i + 1, bits);
        for j in 0..p.len() {
            if bits & (1 << j) != 0 {
                continue;
            }
            p[i] = Some((j, ((i + p.len() - j) % 4) as u8));
            self.partial(p, i + 1, bits | (1 << j));
        }
    }
    fn bwt(&mut self, col: &[u8], mark: usize, limit: usize) {
        let n = col.len();
        let mut psi = (0..n).collect::<Vec<_>>();
        psi.sort_by_key(|&i| col[i]);
        let mut p = vec![None; n];
        let mut kept = vec![true; n];
        let mut lf = vec![0; n];
        for (k, &i) in psi.iter().enumerate() {
            lf[i] = k;
        }
        let mut i = 0;
        while i < n {
            let mut j = i + 1;
            while j < n && col[j] == col[i] {
                j += 1;
            }
            if j - i > limit {
                for x in i..j {
                    if x != mark {
                        p[x] = Some((lf[x], col[x]));
                        kept[x] = false;
                    }
                }
            }
            i = j;
        }
        self.check(&p);
        // Also recover n coded bytes on a possibly repeating marked cycle.
        let mut ord = vec![0; n];
        let mut m = 0;
        for u in 0..n {
            if kept[u] {
                ord[u] = m;
                m += 1;
            }
        }
        let mut jump = vec![(n, Vec::new()); m];
        for (row, (at, mut w)) in psi.iter().copied().filter(|&i| kept[i]).zip(plain(&p)) {
            w.push(col[row]);
            jump[at] = (ord[row], w);
        }
        let mut a = mark;
        let mut b = ord[mark];
        let mut k = 0;
        while k < n {
            for &byte in &jump[b].1 {
                a = psi[a];
                assert_eq!(col[a], byte);
                k += 1;
                if k == n {
                    break;
                }
            }
            b = jump[b].0;
        }
    }
}

fn witnesses() {
    // The rightmost strip goes 1→0. Its product with the image gap
    // replaces the B cell which the very next comparison must use.
    let immediate = [None, Some((0, 1))];
    let mut a = Tests::default();
    a.check(&immediate);
    assert_eq!(a.fast, 1);
    assert_eq!(plain(&immediate), vec![(0, vec![1])]);
    println!("B passive at birth, first product is next B, original 1->0");
    // Both terminal orders split. A forward list must put the original
    // left remainder first, even though the right suffix was born earlier.
    let split = [Some((2, 1)), None, None];
    let mut b = Tests::default();
    b.check(&split);
    assert_eq!(b.split, 1);
    let exits = plain(&split);
    assert_eq!(exits, vec![(1, vec![1]), (0, vec![])]);
    assert!(!exits.iter().eq(exits.iter().rev()));
    println!("reversed output would swap ranks on 0->2: {exits:?}");
    // A owns this diagonal. B still contains the poison.
    let mut d = Tests::default();
    d.check(&[None, Some((1, 0))]);
    assert_eq!(d.same, 1);
    println!("diagonal ignores unowned B on 1->1");
    let (s, h) = header(&immediate);
    let mut r = vec![[0; 4]; slots(s).unwrap()];
    let mut state =
        acquire::<true>(2, 1, s, &h, &mut r, &[0; 256], &mut [0; 257], u32::from).unwrap();
    assert!(run::<true, false>(&mut state, &mut r, |_, _| None).is_none());
}

fn main() {
    witnesses();
    assert_eq!(slots(13106), Some(65534));
    assert_eq!(slots(13107), None);
    for w in [CERT, CERT + 1] {
        let mut r = [[0; 4]; 4];
        let ok = acquire::<true>(w, w, 0, &[], &mut r, &[0; 256], &mut [0; 257], u32::from);
        assert_eq!(ok.is_some(), w == CERT);
    }
    let mut t = Tests::default();
    for n in 1..=7 {
        t.partial(&mut vec![None; n], 0, 0);
    }
    println!("partial {}", t.count);
    for (a, hi) in [(2usize, 9u32), (3, 7)] {
        let initial = t.count;
        for n in 1..=hi {
            for mut k in 0..a.pow(n) {
                let col = (0..n)
                    .map(|_| {
                        let b = k % a;
                        k /= a;
                        b as u8
                    })
                    .collect::<Vec<_>>();
                for mark in 0..col.len() {
                    for lim in [1, 2, 3, 16] {
                        t.bwt(&col, mark, lim);
                    }
                }
            }
        }
        println!("alphabet {a} to {hi} {}", t.count - initial);
    }
    let mut state = 147u64;
    for _ in 0..2000 {
        let mut col = vec![];
        for _ in 0..50 {
            state ^= state << 13;
            state ^= state >> 7;
            state ^= state << 17;
            col.extend(std::iter::repeat_n(
                (state % 5) as u8,
                1 + (state >> 8) as usize % 48,
            ));
        }
        t.bwt(&col, (state as usize) % col.len(), 16);
    }
    println!(
        "total {} off-cycle {} self {} immediate {} source split {} tie {} poison {}",
        t.count, t.off, t.same, t.fast, t.split, t.ties, t.poisoned
    );
}
