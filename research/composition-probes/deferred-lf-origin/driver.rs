use bwt::pages::{column as dates_column, paged_walk, Input, Pages};
use bwt::{SegScratch, TVector};

struct Work {
    t: TVector,
    page: Pages,
    ll: Vec<u8>,
    freq: [u32; 256],
    scratch: SegScratch,
    out: Vec<u8>,
}
impl Work {
    fn fresh() -> Self {
        Self {
            t: TVector::new(),
            page: Pages::default(),
            ll: Vec::new(),
            freq: [0; 256],
            scratch: SegScratch::default(),
            out: Vec::new(),
        }
    }
    fn run<const M: usize, const FULL: bool>(&mut self, b: &Compact, k: Kernels) {
        if M == 3 {
            let n = self.page.direct(b).unwrap();
            assert!(n >= 131072);
        } else {
            if M == 0 {
                mtf::mtf_compact(b, &mut self.ll, &mut self.freq, k).unwrap();
            } else {
                // SAFETY: main checks AVX2 and BMI2.
                unsafe { dates_column(b, &mut self.ll, &mut self.freq) }.unwrap();
            }
            if M == 2 {
                assert!(self
                    .page
                    .construct(self.ll.len(), &self.freq, Input::Column(&self.ll)));
            } else {
                assert!(bwt::build_lf(&self.ll, &self.freq, &mut self.t));
            }
        }
        if FULL {
            if M >= 2 {
                paged_walk(&mut self.page, b.orig_ptr, &mut self.out, &mut self.scratch);
            } else if M == 1 {
                bwt::ramp_walk(&mut self.t, b.orig_ptr, &mut self.out, &mut self.scratch, k);
            } else {
                bwt::walk_back_room_with_kernels(
                    &mut self.t,
                    b.orig_ptr,
                    &mut self.out,
                    &mut self.scratch,
                    k,
                );
            }
        }
        if M >= 2 {
            opaque(&self.page);
        } else {
            opaque(&self.t);
        }
        opaque((&self.out, &self.scratch));
    }
}

fn verify(bs: &[Compact], k: Kernels) {
    let [mut a, mut b, mut c, mut d] = std::array::from_fn(|_| Work::fresh());
    let mut rows = 0;
    for q in bs {
        assert!(!runs::takes_runs_compact(q));
        a.run::<0, false>(q, k);
        let all = &a.t.0;
        d.run::<3, false>(q, k);
        assert!(d.page.matches(all));
        bwt::walk_back(&a.t, q.orig_ptr, &mut a.out);
        b.run::<1, true>(q, k);
        c.run::<2, true>(q, k);
        d.run::<3, true>(q, k);
        assert!(b.t.0 == *all && c.page.matches(all) && d.page.matches(all));
        assert!(a.out == b.out && a.out == c.out && a.out == d.out);
        assert_eq!(a.out.len(), all.len());
        rows += all.len();
    }
    eprintln!("Check {} blocks {rows} links and bytes", bs.len());
}
#[inline(never)]
fn repeat<const MODE: usize, const FULL: bool>(bs: &[Compact], reps: usize, k: Kernels) {
    let mut w = Work::fresh();
    for _ in 0..reps {
        for q in opaque(bs) {
            w.run::<MODE, FULL>(q, k);
        }
    }
}

fn measure<const FULL: bool>(bs: &[Compact], reps: usize, k: Kernels, rounds: usize) {
    let orders = [[0, 1, 3, 2], [1, 2, 0, 3], [2, 3, 1, 0], [3, 0, 2, 1]];
    for r in 0..=rounds {
        for &m in &orders[(r + 3) % 4] {
            let begin = std::time::Instant::now();
            let c = thread_cpu_ns();
            match m {
                0 => repeat::<0, FULL>(bs, reps, k),
                1 => repeat::<1, FULL>(bs, reps, k),
                2 => repeat::<2, FULL>(bs, reps, k),
                3 => repeat::<3, FULL>(bs, reps, k),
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
fn check() {
    let mut w = Work::fresh();
    let mut ref_ll = Vec::new();
    let mut cnt = [0u32; 256];
    let mut ok = 0usize;
    let mut errs = 0usize;
    let mut seed = 17u64;
    let mut roll = || {
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        seed as usize
    };
    for m in [
        0, 1, 15, 127, 128, 129, 2048, 32767, 32768, 32769, 65536, 65537, 131072, 350000, 900000,
    ] {
        for form in 0..18 {
            let mut q = Compact {
                crc: 0,
                orig_ptr: 0,
                seq_to_unseq: std::array::from_fn(|i| i as u8),
                syms: block::SymBuf::default(),
                eob: 257,
                max_len: m,
            };
            let mut n = 0usize;
            let lit = |q: &mut Compact, c: usize| {
                if c == 256 {
                    q.syms.pos256.push(q.syms.bytes.len() as u32);
                }
                q.syms.bytes.push(c.min(255) as u8);
            };
            while n < m {
                if form % 3 == 0 && form < 15 {
                    let a = (match form {
                        0 => m,
                        3 => 128,
                        6 => 32769,
                        9 => 127,
                        _ => roll() % 10000 + 1,
                    })
                    .min(m - n);
                    let mut t = a + 1;
                    while t > 1 {
                        lit(&mut q, t & 1);
                        t >>= 1;
                    }
                    n += a;
                    if n == m {
                        break;
                    }
                }
                lit(
                    &mut q,
                    match form {
                        1 | 3 => 2,
                        2 | 6 => 256,
                        4 => 255,
                        _ => 2 + roll() % 255,
                    },
                );
                n += 1;
            }
            if form > 13 {
                match form {
                    14 => lit(&mut q, 2),
                    15 => q.syms.bytes.extend([0; 25]),
                    16 => q.syms.pos256.push(q.syms.bytes.len() as u32),
                    _ => {
                        q.syms.pos256.insert(0, 1);
                        q.syms.pos256.insert(0, 2);
                    }
                }
            }
            // SAFETY: main checks the two target features.
            let a = unsafe { dates_column(&q, &mut ref_ll, &mut cnt) };
            let b = w.page.direct(&q);
            assert_eq!(a, b, "m {m} form {form}");
            if let Ok(n) = a {
                ok += 1;
                assert_eq!(n, m);
                if n > 0 {
                    assert!(bwt::build_lf(&ref_ll, &cnt, &mut w.t));
                    assert!(w.page.matches(&w.t.0));
                }
            } else {
                errs += 1;
            }
        }
    }
    eprintln!("synthetic {ok} accepted {errs} rejected");
}
fn main() {
    assert!(is_x86_feature_detected!("avx2") && is_x86_feature_detected!("bmi2"));
    let a = std::env::args().collect::<Vec<_>>();
    if a[1] == "test" {
        return check();
    }
    let train = a[2] == "train";
    assert!(train || a[2] == "hold");
    let k = Kernels::detect();
    let mut bs = load_dense(
        &std::fs::read(&a[1]).unwrap(),
        if train { 4 } else { usize::MAX },
    );
    if !train {
        bs.drain(..4);
    }
    bs.retain(|b| b.syms.bytes.len() >= 131072);
    assert!(!bs.is_empty());
    if train {
        assert_eq!(bs.len(), 4);
    }
    verify(&bs, k);
    let (reps, rounds) = if train { (2, 12) } else { (1, 20) };
    measure::<true>(&bs, reps, k, rounds);
    measure::<false>(&bs, reps, k, rounds);
}
