//! Compiled only inside a private archive of #3812. Worker Pass 1 is
//! captured in memory. Each measured call starts at induction and returns
//! the cursors and a complete wired-ready dictionary and band sequence.
#![forbid(unsafe_code)]

use super::{
    begin_inline_reset, long_hash, retained, Band, Counts, FlatSlice, FlatSliceElim, Kernel, Links,
    Narrow, CERTIFIED_WIDTH, FLAT_ESC, FLAT_MASK, FLAT_SPACE, INLINE, LONG,
};
use std::{cell::RefCell, hint::black_box, time::Instant};
use tape::join;

#[allow(dead_code)]
mod common;
mod hill;
mod tape;
mod verify;

#[cfg(any(not(target_feature = "avx2"), feature = "split-flatq"))]
compile_error!("requires the AVX2 worker stack without FlatQ");

struct Input {
    id: usize,
    ns: usize,
    n: u32,
    m: u32,
    thin: [u32; 256],
    thick: [u32; 256],
    strips: Vec<u32>,
    edges: usize,
    scratch: usize,
}

thread_local! {static CAPTURE: RefCell<Option<Input>> = const { RefCell::new(None) };}

pub(in crate::open) fn capture(
    k: &Kernel,
    ns: usize,
    n: u32,
    m: u32,
    thin: [u32; 256],
    thick: [u32; 256],
    scratch: usize,
) {
    let input = Input {
        id: 0,
        ns,
        n,
        m,
        thin,
        thick,
        strips: k.edges[..3 * ns].to_vec(),
        edges: k.edges.len(),
        scratch,
    };
    CAPTURE.with(|c| assert!(c.replace(Some(input)).is_none()));
}

#[derive(Default)]
struct Meta {
    pairs: Vec<[u32; 2]>,
    dag: Vec<(u32, u32, u32)>,
    stack: Vec<u32>,
}

#[derive(Default)]
struct Work {
    k: Kernel,
    out: Vec<u8>,
    meta: Meta,
}

impl Work {
    // The worker already has these strips and capacities at induction.
    fn restore(&mut self, b: &Input) {
        self.k.edges.resize(b.edges, 0);
        self.k.edges[..b.strips.len()].copy_from_slice(&b.strips);
        self.out.resize(b.n as usize + INLINE, 0);
    }

    #[inline(always)]
    fn reset(&mut self, b: &Input) -> Counts {
        self.k.bands.clear();
        self.k.spelling.clear();
        self.k.spelling.reserve_exact(48 * 1024);
        self.k.rle_meta.reset();
        Counts {
            n: b.n as usize,
            retained: b.m as usize,
            thick: b.ns,
            ..Counts::default()
        }
    }
}

struct ResultSpan {
    cursors: [usize; 256],
    stats: Counts,
    // Exact final stop for the matched arms. Worker does not expose this.
    stop: Option<usize>,
}

#[inline(never)]
fn ship(b: &Input, w: &mut Work) -> ResultSpan {
    let mut stats = w.reset(b);
    let scratch = w.out.len() - b.scratch;
    let cursors =
        w.k.induced_rank_edges(
            b.ns,
            b.n,
            b.m,
            &b.thin,
            &b.thick,
            &mut stats,
            &mut w.out[scratch..],
        )
        .expect("shipping path fell back");
    ResultSpan {
        cursors,
        stats,
        stop: None,
    }
}

// N2's inline copies use 16 bytes, N1 and BM8 use 32. Only P and H
// defer on SUM. Every safe arm uses the same hill-climb link schedule.
#[inline(always)]
fn span<const CUT: usize, const COPY: usize, const HILL: bool, const DAG: bool>(
    b: &Input,
    w: &mut Work,
) -> ResultSpan {
    type L = Narrow;
    let mut stats = w.reset(b);
    let Work { k, out, meta } = w;
    if CUT != 0 {
        meta.pairs.clear();
    }
    if DAG {
        meta.dag.clear();
    }
    let (ns, n, m, thin) = (b.ns, b.n, b.m, &b.thin);
    assert!(!k.wide(ns));
    let Kernel {
        edges,
        bands,
        inline16,
        lens,
        spelling,
        rle_meta,
        ..
    } = k;
    rle_meta.reset();
    let collect_meta = rle_meta.enabled;
    assert!(!collect_meta);
    let scratch = out.len() - b.scratch;
    let mut tape = FlatSlice::create(&mut out[scratch..]).unwrap();
    if HILL {
        let cap = if DAG {
            hill::DAG_BIT as usize
        } else {
            FLAT_SPACE
        };
        tape.limit = tape.limit.min(cap - 64).min(tape.v.len() - 64);
    }
    let hdr_words = 5 * ns;
    let (hdr, arena) = edges.split_at_mut(hdr_words);
    let (strips, image) = hdr.split_at_mut(3 * ns);
    let (nodes, widest) =
        retained::rank_nodes_from_edges(ns, n, m, thin, &b.thick, strips, image, arena, tape.limit);
    assert!(widest <= CERTIFIED_WIDTH);
    stats.open_nodes = nodes as usize - 1;
    let mut e = FlatSliceElim::<L> {
        a: arena,
        tape,
        nodes,
        _links: std::marker::PhantomData,
    };
    let mut steps = 0;
    let a = &mut e;
    include!("eliminate.in");
    stats.steps = steps;
    if CUT == 0 {
        e.assign_bottom(m);
    } else {
        e.assign_pairs::<COPY>(meta, m);
    }
    let stop = Some(e.tape.stop);
    let cursors = include!("seal.in");
    ResultSpan {
        cursors,
        stats,
        stop,
    }
}

type Arm = fn(&Input, &mut Work) -> ResultSpan;
macro_rules! treatments {
    ($( $name:ident($cut:literal, $width:literal, $hill:literal, $dag:literal) ),*) => {
        $(
            #[allow(non_snake_case)]
            #[inline(never)]
            fn $name(b: &Input, w: &mut Work) -> ResultSpan {
                span::<$cut, $width, $hill, $dag>(b, w)
            }
        )*
        const ARMS: [(&str, Arm); 11] = [("ship", ship), $((stringify!($name), $name)),*];
    };
}

treatments!(
    flat(0, 16, false, false),
    D1_bm8(0, 32, true, false),
    N1_hybrid32_dag(0, 32, true, true),
    N2_hybrid16_dag(0, 16, true, true),
    P17(17, 16, false, false),
    P33(33, 16, false, false),
    P65(65, 16, false, false),
    H17(17, 32, true, false),
    H33(33, 32, true, false),
    H65(65, 32, true, false)
);

const ORDER: [usize; 11] = [0, 1, 10, 2, 9, 3, 8, 4, 7, 5, 6];

fn pinned() {
    let status = std::fs::read_to_string("/proc/self/status").unwrap();
    assert!(status.lines().any(|s| s == "Cpus_allowed_list:\t2"));
}

pub fn driver() {
    pinned();
    let scoring = match std::env::args().nth(2).as_deref() {
        Some("verify") => false,
        Some("measure") => true,
        _ => panic!("usage: pair_price wikidata.bz2 verify|measure"),
    };
    // The very same function pointers as the scored sweeps. Always run
    // the full test first, even when a separate preflight is archived.
    let mut work = Work::default();
    let blocks = verify::load(&mut work, !scoring);
    assert_eq!(blocks.len(), 233);
    if !scoring {
        return;
    }
    println!("round\tslot\tarm\tstart\tblocks\tsteps\tbands\tns");
    for pass in 0..24 {
        pinned();
        let r = if pass < 2 { pass } else { pass - 2 };
        let start = 37 * r % blocks.len();
        for slot in 0..ARMS.len() {
            let col = if r >= 11 { 10 - slot } else { slot };
            let (name, arm) = ARMS[(r + ORDER[col]) % ARMS.len()];
            let mut ns = 0;
            let mut steps = 0;
            let mut bands = 0;
            for b in blocks[start..].iter().chain(&blocks[..start]) {
                work.restore(b);
                let t = Instant::now();
                let res = black_box(arm(b, &mut work));
                black_box((
                    &work.k.bands,
                    &work.k.lens,
                    &work.k.inline16,
                    &work.k.spelling,
                ));
                ns += t.elapsed().as_nanos();
                steps += res.stats.steps;
                bands += work.k.bands.len();
            }
            assert_eq!((steps, bands), (2_668_970, 827_858));
            if pass >= 2 {
                println!("{r}\t{slot}\t{name}\t{start}\t233\t{steps}\t{bands}\t{ns}");
            }
        }
    }
    pinned();
}
