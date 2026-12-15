use bwt::pages::{paged_walk, Input, Pages};
use bwt::{SegScratch, TVector};

enum Source {
    Column(Vec<u8>, [u32; 256]),
    Runs(runs::Runs),
}
struct Case {
    src: Source,
    n: usize,
    p: u32,
}
impl Case {
    fn new(q: &Compact, k: Kernels) -> Self {
        let (src, n) = if runs::takes_runs_compact(q) {
            let mut r = runs::Runs::default();
            let n = runs::front_compact(q, &mut r, k).unwrap();
            (Source::Runs(r), n)
        } else {
            let (mut ll, mut cnt) = (Vec::new(), [0; 256]);
            let n = mtf::mtf_compact(q, &mut ll, &mut cnt, k).unwrap();
            assert_eq!(n, ll.len());
            (Source::Column(ll, cnt), n)
        };
        Self {
            src,
            n,
            p: q.orig_ptr,
        }
    }
    fn standard(&self, t: &mut TVector, k: Kernels) {
        match &self.src {
            Source::Column(ll, cnt) => assert!(bwt::build_lf(ll, cnt, t)),
            Source::Runs(r) => assert!(runs::fill(r, self.n, t, k)),
        }
    }
    fn paged(&self, t: &mut Pages) {
        let (src, cnt) = match &self.src {
            Source::Column(ll, cnt) => (Input::Column(ll), cnt),
            Source::Runs(r) => (Input::Runs(r.records()), r.page_counts()),
        };
        assert!(t.construct(self.n, cnt, src));
    }
}
fn verify(cases: &[Case], k: Kernels) {
    let mut t = TVector::new();
    let mut p = Pages::default();
    let (mut a, mut b) = (Vec::new(), Vec::new());
    let mut s = SegScratch::default();
    let mut rows = 0;
    let mut records = 0;
    for q in cases {
        q.standard(&mut t, k);
        let keep = t.0.clone();
        q.paged(&mut p);
        assert!(p.matches(&t.0), "before walk");
        bwt::walk_back(&t, q.p, &mut a);
        bwt::walk_back_room_with_kernels(&mut t, q.p, &mut b, &mut s, k);
        assert!(t.0 == keep && a == b, "stock");
        bwt::ramp_walk(&mut t, q.p, &mut b, &mut s, k);
        assert!(t.0 == keep && a == b, "distance");
        paged_walk(&mut p, q.p, &mut b, &mut s);
        assert!(p.matches(&keep) && b.len() == q.n && a == b, "bounded");
        if matches!(q.src, Source::Runs(_)) {
            records += 1;
        }
        rows += q.n;
    }
    eprintln!(
        "{} blocks ({} runs), {rows} rows matched",
        cases.len(),
        records
    );
}
fn test() {
    let (mut page, mut t) = (Pages::default(), TVector::new());
    let mut seed = 23471287u32;
    let mut num = 0;
    let (mut a, mut b) = (Vec::new(), Vec::new());
    let mut s = SegScratch::default();
    for n in [131072usize, 131073, 163839, 163840, 262144, 899981, 900000] {
        for mode in 0..5 {
            let mut ll = Vec::new();
            let mut r = Vec::new();
            let mut cnt = [0u32; 256];
            while ll.len() < n {
                seed ^= seed << 13;
                seed ^= seed >> 17;
                seed ^= seed << 5;
                let (c, l) = match mode {
                    0 => (255u8, 127),
                    1 => (0, 1),
                    2 => ((ll.len() % 256) as u8, 1),
                    3 => (seed as u8, (seed >> 16) as usize % 127 + 1),
                    _ => (
                        (ll.len() / 128) as u8,
                        if ll.len() % 128 == 0 { 127 } else { 1 },
                    ),
                };
                let len = l.min(n - ll.len());
                ll.resize(ll.len() + len, c);
                cnt[c as usize] += len as u32;
                r.push((u16::from(c) << 8) | len as u16);
            }
            assert!(bwt::build_lf(&ll, &cnt, &mut t));
            let p = seed % n as u32;
            bwt::walk_back(&t, p, &mut a);
            for input in [Input::Column(&ll), Input::Runs(&r)] {
                assert!(page.construct(n, &cnt, input) && page.matches(&t.0));
                paged_walk(&mut page, p, &mut b, &mut s);
                assert!(page.matches(&t.0) && a == b);
                num += 1;
            }
            let bad = Input::Runs(&r[1..]);
            assert!(!page.construct(n, &cnt, bad));
            let mut wrong = cnt;
            let c = ll[0] as usize;
            wrong[c] -= 1;
            wrong[(c + 1) % 256] += 1;
            assert!(!page.construct(n, &wrong, Input::Column(&ll)));
            assert!(!page.construct(n, &wrong, Input::Runs(&r)));
            for wrong in [0, 128, 255] {
                let old = r[0];
                r[0] = wrong;
                assert!(!page.construct(n, &cnt, Input::Runs(&r)));
                r[0] = old;
            }
        }
    }
    eprintln!(
        "{num} valid and {} invalid constructor cases verified",
        num * 3
    );
}
#[inline(never)]
fn repeat<const MODE: usize, const FULL: bool>(cases: &[Case], reps: usize, k: Kernels) {
    let mut t = TVector::new();
    let mut p = Pages::default();
    let mut s = SegScratch::default();
    let mut out = Vec::new();
    for _ in 0..reps {
        for q in opaque(cases) {
            if MODE == 2 {
                q.paged(&mut p);
                if FULL {
                    paged_walk(&mut p, q.p, &mut out, &mut s);
                }
                opaque(&p);
            } else {
                q.standard(&mut t, k);
                if FULL {
                    if MODE == 0 {
                        bwt::walk_back_room_with_kernels(&mut t, q.p, &mut out, &mut s, k);
                    } else {
                        bwt::ramp_walk(&mut t, q.p, &mut out, &mut s, k);
                    }
                }
                opaque(&t);
            }
            opaque((&s, &out));
        }
    }
}

fn measure<const FULL: bool>(cases: &[Case], reps: usize, k: Kernels, rounds: usize) {
    let orders = [
        [0, 1, 2],
        [2, 1, 0],
        [1, 2, 0],
        [0, 2, 1],
        [2, 0, 1],
        [1, 0, 2],
    ];
    for r in 0..=rounds {
        for &m in &orders[if r == 0 { 5 } else { (r - 1) % 6 }] {
            let begin = std::time::Instant::now();
            let c = thread_cpu_ns();
            match m {
                0 => repeat::<0, FULL>(cases, reps, k),
                1 => repeat::<1, FULL>(cases, reps, k),
                2 => repeat::<2, FULL>(cases, reps, k),
                _ => unreachable!(),
            }
            let cpu = thread_cpu_ns().checked_sub(c).unwrap();
            println!(
                "{} {r} {m} {cpu} {}",
                if FULL { "all" } else { "build" },
                begin.elapsed().as_nanos()
            );
        }
    }
}
fn main() {
    let a = std::env::args().collect::<Vec<_>>();
    if a[1] == "test" {
        return test();
    }
    let train = a[2] == "train";
    assert!(train || a[2] == "hold");
    let k = Kernels::detect();
    let bs = load_dense(
        &std::fs::read(&a[1]).unwrap(),
        if train { 5 } else { usize::MAX },
    );
    let cases: Vec<_> = bs
        .iter()
        .map(|q| Case::new(q, k))
        .filter(|q| q.n >= 131072)
        .skip(if train { 0 } else { 4 })
        .take(if train { 4 } else { usize::MAX })
        .collect();
    drop(bs);
    assert!(!cases.is_empty());
    if train {
        assert_eq!(cases.len(), 4)
    }
    verify(&cases, k);
    let (r, n) = if train { (3, 12) } else { (1, 18) };
    measure::<true>(&cases, r, k, n);
    measure::<false>(&cases, r, k, n);
}
