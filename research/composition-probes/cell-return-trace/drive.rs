//! Called only in a temporary source export. Every dispatched block
//! receives the unmodified production output, including the public errors.
#![forbid(unsafe_code)]
use super::{long_word, Counts, Kernel, LONG};
use crate::placed::contiguous;
use std::{
    cell::RefCell,
    hint::black_box,
    sync::atomic::{AtomicUsize, Ordering},
    time::Instant,
};
mod cells;
mod verify;
use cells::{Chart, Input, Product};
static MODE: AtomicUsize = AtomicUsize::new(0);
static INDEX: AtomicUsize = AtomicUsize::new(0);

#[derive(Default)]
struct Lab {
    chart: Chart,
    product: Product,
}
thread_local! { static LAB:RefCell<Lab>=RefCell::default(); }

/// Compare all end positions, destination ranks and every complete word.
fn compare(k: &Kernel, p: &Product, stats: &Counts) {
    assert_eq!(k.bands.len(), p.paths.len());
    assert_eq!(stats.retained, p.reached as usize);
    let mut mass = 0usize;
    let mut base = 0;
    let mut size = 0;
    for (i, b) in k.bands.iter().enumerate() {
        let j = b.code() as usize;
        let word = if k.lens[j] == LONG {
            long_word(&k.inline16[j], &k.spelling)
        } else {
            &k.inline16[j][..k.lens[j] as usize]
        };
        let a = p.paths[i];
        assert_eq!((a.end, a.dst), (b.end(), b.dst()));
        assert_eq!(word, p.word(i));
        assert!(base < a.end);
        mass += (a.end - base) as usize * word.len();
        size += word.len();
        base = a.end;
    }
    assert_eq!(base, p.reached);
    assert_eq!(size, p.bytes_used());
    assert!(mass <= stats.n);
    if k.rle_meta.valid {
        assert_eq!(mass, k.rle_meta.raw_mass);
    }
}

#[inline(never)]
pub(super) fn pair(
    k: &mut Kernel,
    ns: usize,
    n: u32,
    thin: &[u32; 256],
    stats: &mut Counts,
    tail: &mut [u8],
) -> [usize; 256] {
    let mode = MODE.load(Ordering::Relaxed);
    if mode == 0 || !k.rle_meta.enabled {
        return k.induced_out_scratch_flat(ns, n, thin, stats, tail);
    }
    let index = INDEX.fetch_add(1, Ordering::Relaxed);
    assert!(k.elim_avx2);
    let hdr = k.edges[..4 * ns].to_vec();
    let first = k.rle_meta.first;
    let g = Input {
        n,
        strips: ns,
        header: &hdr,
        first: &first,
    };
    // Disallow accidental credit for any bypass on the measured panel.
    if !g.fits() {
        eprintln!("bypass {index} {ns} {n}");
        assert_eq!(mode, 1);
        return k.induced_out_scratch_flat(ns, n, thin, stats, tail);
    }
    let reset = |k: &mut Kernel| {
        k.edges[..hdr.len()].copy_from_slice(&hdr);
        k.spelling.clear();
        k.bands.clear();
    };
    LAB.with_borrow_mut(|lab| {
        let Lab { chart, product } = lab;
        match mode {
            1 => {
                let cursors = k.induced_out_scratch_flat(ns, n, thin, stats, tail);
                cells::trace::<true>(g, chart, product).expect("admitted shape");
                compare(k, product, stats);
                let check = verify::dense(g, product, chart);
                assert!(check.promoted <= 2);
                let b = product.paths.len();
                let u = product.bytes_used() - b;
                println!(
                    "{index} {n} {} {ns} {b} {u} {} {} {} {} {} {} {} {} {} {} {} {} {} {} {} {} {} {} {} {}",
                    stats.retained,
                    check.gaps,
                    check.actions,
                    check.area,
                    check.nonempty,
                    check.ones,
                    check.longest,
                    check.cuts,
                    check.multi,
                    check.repaired,
                    check.repairs,
                    chart.allocated(),
                    product.allocated(),
                    stats.steps,
                    usize::from(k.rle_meta.valid),
                    usize::from(stats.spirals),
                    tail.len(),
                    check.promoted,
                    check.escaped,
                    check.gaps_read,
                    check.ticks
                );
                cursors
            }
            2 => {
                let mut pairs = [[0u128; 2]; 13];
                for (r, t) in pairs.iter_mut().enumerate() {
                    let mut counts = stats.clone();
                    for j in 0..2 {
                        let arm = (index + j + r) % 2;
                        reset(k);
                        if arm == 0 {
                            let start = Instant::now();
                            let c = k.induced_out_scratch_flat(ns, n, thin, &mut counts, tail);
                            black_box(c);
                            black_box((&k.spelling, &k.bands, &k.inline16, &k.lens, &k.rle_meta));
                            t[arm] = start.elapsed().as_nanos();
                        } else {
                            let trial = Input {
                                header: &k.edges[..hdr.len()],
                                ..g
                            };
                            let start = Instant::now();
                            let ok = cells::trace::<false>(trial, chart, product);
                            black_box((&product.paths, &product.bytes));
                            t[arm] = start.elapsed().as_nanos();
                            assert_eq!(ok, Some(()));
                        }
                    }
                    // If trial ran last, reset() cleared the old output.
                    // Compare against the independently rebuilt stock below.
                    if (index + r) % 2 == 1 {
                        compare(k, product, &counts);
                    }
                }
                reset(k);
                let cursors = k.induced_out_scratch_flat(ns, n, thin, stats, tail);
                compare(k, product, stats);
                let b = product.paths.len();
                let u = product.bytes_used() - b;
                let mut line = format!("{index} {n} {} {ns} {b} {u} 1", stats.retained);
                for [a, b] in pairs {
                    use std::fmt::Write;
                    write!(&mut line, " {a} {b}").unwrap();
                }
                println!("{line}");
                cursors
            }
            _ => unreachable!(),
        }
    })
}

pub fn run(b: &[u8], mode: usize) {
    assert!(mode == 1 || mode == 2);
    let expected = crate::decode_parallel(b, 1).expect("valid comparison input");
    MODE.store(mode, Ordering::Relaxed);
    let result = contiguous::budget::attempt_budget(b, 1, contiguous::MAX_OUTPUT);
    MODE.store(0, Ordering::Relaxed);
    let (got, workers) = result.unwrap_or_else(|| (crate::decode_parallel(b, 1).unwrap(), 0));
    assert!(got == expected);
    eprintln!(
        "exact {} {} {workers} {}",
        b.len(),
        got.len(),
        INDEX.load(Ordering::Relaxed)
    );
}
