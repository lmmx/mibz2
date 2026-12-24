//! Directed adjacency budgets for two powers. Only compares exact orders.
use super::*;
use std::collections::BTreeMap;
use std::io::{BufWriter, Write};

/// Ordered rows A, their image B under g, and the pullback Z of queue
/// neighbours through f. Here f=g=Psi_m. Null is a genuine end of path.
fn chart(s: &OpenState) -> [usize; 10] {
    let m = s.m;
    let mut b = vec![m; m];
    let mut z = vec![m; m];
    let mut queues = 0;
    for row in s.psi_m.windows(2) {
        b[row[0] as usize] = row[1] as usize;
    }
    for ends in s.flatq_off.windows(2) {
        let q = &s.flatq[ends[0] as usize..ends[1] as usize];
        queues += usize::from(!q.is_empty());
        for y in q.windows(2) {
            z[s.lf_m[y[0] as usize] as usize] = s.lf_m[y[1] as usize] as usize;
        }
    }
    assert_eq!(b.iter().filter(|&&v| v == m).count(), 1);
    assert_eq!(z.iter().filter(|&&v| v == m).count(), queues);
    let mut d = m;
    let mut p = m;
    let mut r = m;
    let mut lost = 0;
    let mut wasted = 0;
    let mut broken = 0;
    let mut repaired = 0;
    let mut color = 0;
    let mut runs = [m, m];
    for i in 0..m {
        let a = i + 1;
        let ab = a != m && a == b[i];
        let az = a != m && a == z[i];
        let bz = b[i] != m && b[i] == z[i];
        d -= usize::from(ab);
        p -= usize::from(az);
        r -= usize::from(bz);
        lost += usize::from(ab && !az);
        wasted += usize::from(z[i] != m && !az && !bz);
        broken += usize::from(a != m && !ab && !az);
        repaired += usize::from(bz && !ab);
        let label = |u: usize| s.l_s[s.psi_m[u] as usize];
        for (j, t) in [a, b[i]].into_iter().enumerate() {
            runs[j] -= usize::from(t != m && label(i) == label(t));
        }
        color += usize::from(ab && label(i) != label(a));
    }
    assert_eq!(p + r, d + queues + lost + wasted);
    assert_eq!(r + broken + repaired + 1, d + p);
    assert!(p + r >= queues + d.max(queues));
    assert!(lost >= color && p >= runs[0] && r >= runs[1]);
    [
        queues,
        d,
        p,
        r,
        lost,
        wasted,
        broken,
        repaired,
        color,
        runs[0] + runs[1],
    ]
}

#[derive(Default)]
struct Splits {
    pieces: BTreeMap<usize, usize>,
    bands: BTreeMap<(usize, usize), usize>,
}

impl Splits {
    // Optimistic P5 count. No discovery, feasibility or compatibility check
    // is charged against the selection of the largest pieces.
    fn count(&mut self, s: &OpenState) -> (usize, usize) {
        let bands = build_d2_word_bands(s);
        let mut target = vec![0; s.m];
        for (i, b) in bands.iter().enumerate() {
            let at = b.dst as usize;
            target[at..at + b.span as usize].fill(i);
        }
        let mut pieces = 0;
        let mut lit = 0;
        for b in bands.iter().filter(|b| b.is_lit) {
            let at = b.dst as usize;
            let z = &s.psi_m[at..at + b.span as usize];
            let mut begin = 0;
            let mut cuts = 0;
            for j in 1..=z.len() {
                if j == z.len()
                    || z[j] != z[j - 1] + 1
                    || target[z[j] as usize] != target[z[j - 1] as usize]
                {
                    *self.pieces.entry(j - begin).or_default() += 1;
                    begin = j;
                    cuts += 1;
                }
            }
            pieces += cuts;
            lit += z.len();
            *self.bands.entry((z.len(), cuts)).or_default() += 1;
        }
        (lit, pieces)
    }
}

fn kept(raw: &BlockRaw) -> usize {
    let mut m = 0;
    let mut i = 0;
    while i < raw.n {
        let mut j = i + 1;
        while j < raw.n && raw.l[i] == raw.l[j] {
            j += 1;
        }
        m += if j - i <= PROD_LIMIT as usize {
            j - i
        } else {
            usize::from((i..j).contains(&(raw.p as usize)))
        };
        i = j;
    }
    m
}

pub(super) fn run() {
    let args: Vec<_> = std::env::args().collect();
    assert_eq!(args.len(), 5, "CORPUS ROUTES OUTPUT_PREFIX wd|prefix");
    let wd = match args[4].as_str() {
        "wd" => true,
        "prefix" => false,
        _ => panic!("unknown corpus"),
    };
    let data = std::fs::read(&args[1]).unwrap();
    let route = std::fs::read_to_string(&args[2]).unwrap();
    let mut entries = route.lines();
    let output = |suffix: &str| {
        BufWriter::new(std::fs::File::create(format!("{}.{}", args[3], suffix)).unwrap())
    };
    let mut log = output("rows");
    let mut histogram = output("splits");
    writeln!(log,"id n out m stock shape bands q d p r lost wasted broken repaired color runs lit pieces nl pin eq1 eq2 eq4 eq8 miss1 miss2 miss4 miss8").unwrap();
    let mut sc = Scanner::new(SliceSource(&data));
    let mut raw = BlockRaw {
        l: Vec::new(),
        counts: [0; 256],
        n: 0,
        p: 0,
    };
    let mut syms = Vec::new();
    let mut stats: [PowerStats; 5] = Default::default();
    let mut bc = BandCompStats::default();
    let mut qs = QuotientStats::default();
    let mut l2 = LruCache::new(256 * 1024, 4);
    let mut tables = vec![Splits::default(), Splits::default()];
    let mut idx = 0usize;
    let mut open = 0usize;
    let mut shaped = 0usize;
    let k = Kernels::detect();
    let mut tt = mibz2::bwt::TVector::new();
    let mut pre = Vec::new();
    let mut expanded = Vec::new();
    while let Event::Block {
        index,
        bit,
        end,
        symbols: b,
        ..
    } = sc.next(std::mem::take(&mut syms)).unwrap()
    {
        let row: Vec<usize> = entries
            .next()
            .unwrap()
            .split_whitespace()
            .map(|t| t.parse().unwrap())
            .collect();
        let [id, start, finish, crc, out, program, bands, mark]: [usize; 8] =
            row.try_into().unwrap();
        assert_eq!(
            (id, index, start as u64, finish as u64, crc as u32),
            (idx, idx as u64, bit, end, b.crc)
        );
        idx += 1;
        raw.p = b.orig_ptr;
        raw.n = mtf::mtf(&b, &mut raw.l, &mut raw.counts, k).unwrap();
        syms = b.syms;
        assert!((raw.p as usize) < raw.n);
        mibz2::bwt::build(&raw.l, &raw.counts, &mut tt);
        mibz2::bwt::walk(&tt, raw.p, &mut pre);
        expanded.clear();
        mibz2::rle::unrle(&pre, &mut expanded, k).unwrap();
        assert_eq!(
            (expanded.len(), mibz2::crc::crc32(&expanded, k)),
            (out, b.crc)
        );
        let m = kept(&raw);
        let shape = 4 * m <= raw.n;
        let active = program != 0;
        write!(
            log,
            "{id} {} {out} {m} {} {} {bands}",
            raw.n,
            usize::from(active),
            usize::from(shape)
        )
        .unwrap();
        if !active && !shape {
            for _ in 0..22 {
                write!(log, " 0").unwrap();
            }
            writeln!(log).unwrap();
            continue;
        }
        let s = build_open_state(&raw).expect("non-single orbit in the included panel");
        assert_eq!(m, s.m);
        if active {
            assert_eq!((program, mark), (m, s.start_k));
        }
        let mut x = s.start_k;
        let mut offset = 0usize;
        for _ in 0..m {
            let w = word_slice(&s, x);
            assert_eq!(&pre[offset..offset + w.len()], w);
            offset += w.len();
            x = s.psi_m[x] as usize;
        }
        assert_eq!((x, offset), (s.start_k, pre.len()));
        let a = chart(&s);
        for v in a {
            write!(log, " {v}").unwrap();
        }
        let mut dummy = Splits::default();
        let table = if active {
            &mut tables[usize::from(wd && open >= 117)]
        } else {
            &mut dummy
        };
        let (lit, pieces) = table.count(&s);
        let nl = m - lit;
        let pin = usize::from(s.is_lit[s.start_k]);
        write!(log, " {lit} {pieces} {nl} {pin}").unwrap();
        let old = stats
            .each_ref()
            .map(|w| (w.eq_word_pairs, w.boundary_hash_misses));
        let before = (
            stats[0].d1_pieces,
            stats[0].d2_pieces,
            stats[1].d2_pieces,
            bc.total_d1_band_pieces,
            qs.m_nl_total,
        );
        process_block(&s, &mut stats, &mut bc, &mut qs, &mut l2);
        assert_eq!(
            (
                stats[0].d1_pieces - before.0,
                stats[0].d2_pieces - before.1,
                stats[1].d2_pieces - before.2,
                bc.total_d1_band_pieces - before.3,
                qs.m_nl_total - before.4
            ),
            (
                a[1] as u64,
                a[2] as u64,
                a[3] as u64,
                pieces as u64,
                (nl + pin) as u64
            )
        );
        for (p, h) in stats[..4].iter().zip(old) {
            assert_eq!(p.eq_word_violations, 0);
            assert_eq!(
                p.div_crossed_f + p.div_same_f_mixed + p.div_same_f_both_nl,
                p.unforced_desc
            );
            write!(log, " {}", p.eq_word_pairs - h.0).unwrap();
        }
        for (p, h) in stats[..4].iter().zip(old) {
            write!(log, " {}", p.boundary_hash_misses - h.1).unwrap();
        }
        writeln!(log).unwrap();
        open += usize::from(active);
        shaped += usize::from(shape);
    }
    assert!(entries.next().is_none());
    assert_eq!((idx, open), if wd { (431, 233) } else { (1833, 1446) });
    assert_eq!(qs.exact_ok, qs.blocks);
    for (i, t) in tables.iter().enumerate() {
        for (w, n) in &t.pieces {
            writeln!(histogram, "{i} piece {w} 1 {n}").unwrap();
        }
        for ((w, c), n) in &t.bands {
            writeln!(histogram, "{i} band {w} {c} {n}").unwrap();
        }
    }
    log.flush().unwrap();
    histogram.flush().unwrap();
    println!("all {idx} direct {open} shape {shaped} union {}", qs.blocks);
    print_report(
        "direct OR fourth-width shape",
        qs.blocks as usize,
        0,
        &stats,
        &bc,
        &qs,
    );
}
