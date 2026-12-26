//! usage: valgrind --redzone-size=4096 mem SECTION [N] (feature `guard`) : every access of the builder looked at by memcheck.
//!
//! Before each build all scratch is undefined and what lies between its fields out of bounds; the table goes to allocations of just the
//! size that `Parts` asks for; what stands past the alphabet is undefined. After it all that a table promises must be defined.
//! Sections: random (N sets), flat, chain, over (N sets with more codes than patterns), full (N sets that want more cells than there are).
use cfe_tables::fast::{Maker, Parts};
use cfe_tables::sets::{cells, kraft, random, Rng};
use cfe_tables::{memcheck, Lane, Layout, Lean, Lens, Wide, BLOCK, ROOT, SPARE};

#[derive(Default)]
struct Count {
    builds: u64,
    over: u64,
    full: u64,
    undefined: u64,
}

fn room<T>(n: usize) -> *mut T {
    let mut v: Vec<T> = Vec::with_capacity(n);
    let p = v.as_mut_ptr();
    std::mem::forget(v);
    p
}

fn give<T>(p: *mut T, n: usize) {
    // SAFETY: from `room` with the same `n`
    drop(unsafe { Vec::from_raw_parts(p, 0, n) });
}

fn one<L: Layout>(m: &mut Maker, l: &[u8], (pairs, triples): (bool, bool), c: &mut Count) {
    let n = l.len();
    let mut b = Box::new(Lens([0; 288]));
    b.0[..n].copy_from_slice(l);
    let (cs, ps) = (L::FIRST_CELL + L::CELLS + SPARE, n.next_multiple_of(16));
    let p = Parts { root: room(ROOT + BLOCK), sub: room(cs), lens: room(256), limit: room(24), base: room(24), perm: room(ps) };
    m.forget();
    memcheck::undefined(b.0[n..].as_ptr(), 288 - n);
    // SAFETY: the sizes that `Parts` asks for
    let made = unsafe { m.parts::<L>(p, &b, n, pairs, triples) }.expect("lengths of 1 to 20");
    c.builds += 1;
    let mut bad = Vec::new();
    let mut look = |what: &str, p: *const u8, k: usize| {
        let at = memcheck::check(p, k);
        if at != 0 {
            bad.push(format!("{what} from byte {}", at.wrapping_sub(p as usize)));
        }
    };
    look("root", p.root.cast(), 4 * ROOT);
    look("cells", p.sub.cast(), 2 * (L::FIRST_CELL + made.cells as usize));
    look("lengths", p.lens, 256);
    if L::ARRAYS.is_some() {
        look("limits", p.limit.cast(), 96);
        look("bases", p.base.cast(), 96);
        look("order", p.perm.cast(), 2 * n);
    }
    look("numbers", (&raw const made).cast(), std::mem::size_of_val(&made));
    if !bad.is_empty() {
        c.undefined += 1;
        println!("undefined {bad:?}: pairs {pairs} triples {triples} {l:?}");
    }
    (give(p.root, ROOT + BLOCK), give(p.sub, cs), give(p.lens, 256), give(p.limit, 24), give(p.base, 24), give(p.perm, ps));
}

fn main() {
    assert!(memcheck::errors() != usize::MAX, "to be run under valgrind");
    let a: Vec<String> = std::env::args().skip(1).collect();
    let n = a.get(1).map_or(2000, |x| x.parse::<u64>().unwrap());
    let mut m = Maker::new().unwrap();
    let mut r = Rng(0x9e37_79b9 ^ n);
    let mut c = Count::default();
    let mut go = |l: &[u8], i: u64| {
        let f = [(true, true), (true, false), (false, false), (false, true)][(i % 4) as usize];
        c.over += u64::from(kraft(l) > 1 << 20);
        c.full += u64::from(cells(l) > 1024);
        one::<Wide>(&mut m, l, f, &mut c);
        one::<Lean>(&mut m, l, f, &mut c);
        one::<Lane>(&mut m, l, f, &mut c);
    };
    match a[0].as_str() {
        "random" => (0..n).for_each(|i| go(&random(&mut r, i % 8), i / 8)),
        "over" | "full" => {
            let mut i = 0;
            while i < n {
                let kind = r.below(8);
                let l = random(&mut r, kind);
                if if a[0] == "over" { kraft(&l) > 1 << 20 } else { cells(&l) > 1024 } {
                    go(&l, i);
                    i += 1;
                }
            }
        }
        "flat" => {
            for n in 3..=258usize {
                for l in [1u8, 2, 5, 6, 7, 8, 9, 10, 11, 12, 15, 18, 20] {
                    go(&vec![l; n], 0);
                    for o in [1u8, 3, 10, 11, 20] {
                        let mut v = vec![l; n];
                        v[n - 1] = o;
                        go(&v, 0);
                        v[0] = 2;
                        go(&v, 0);
                    }
                }
            }
        }
        // some lengths from `from` to `k`, one symbol each, and more of the last
        "chain" => {
            for k in 2..=20u8 {
                for from in 1..=k {
                    for more in [0usize, 1, 2, 3, 7, 8, 9, 47, 48, 49, 63, 64, 65] {
                        let mut v: Vec<u8> = (from..=k).collect();
                        v.extend(std::iter::repeat_n(k, more));
                        while v.len() < 3 {
                            v.push(k);
                        }
                        (0..4).for_each(|q| go(&v, q));
                        v.reverse();
                        go(&v, 0);
                    }
                }
            }
        }
        x => panic!("no section {x}"),
    }
    println!("{}: {} builds ({} sets over-subscribed, {} without room for all cells), {} with undefined output; errors {}", a[0], c.builds, c.over, c.full, c.undefined, memcheck::errors() as i64);
}
