//! Validation never supplies a representation decision. The worker and
//! the stable-LF oracle take independent scanner and MTF paths.
use super::{
    common, hill, Band, Input, Kernel, ResultSpan, Work, ARMS, CAPTURE, FLAT_ESC, FLAT_MASK, LONG,
};
use crate::{
    bwt::{InverseBwt, RunsInvertResult},
    crc,
    open::{long_word, OpenCells},
    rle, runs,
    stream::{CompactEvent, Scanner, SliceSource},
    Kernels,
};

struct Oracle {
    bytes: Vec<u8>,
    uncoded: Vec<u8>,
    // For each retained L rank, its first return under Psi and its
    // word in the independent, single-cycle pre-RLE1 output.
    next: Vec<usize>,
    span: Vec<std::ops::Range<usize>>,
    source: Vec<usize>,
    root: usize,
}

impl Oracle {
    fn new(c: &common::Column<'_>, b: &Input, k: Kernels) -> Self {
        let mut thin = [0; 256];
        let mut thick = [0; 256];
        let strips = c.strips(false);
        assert_eq!(strips.len(), b.ns);
        let mut rank = vec![usize::MAX; c.bytes.len()];
        let mut m = 0;
        let mut i = 0;
        let mut j = 0;
        while i < c.bytes.len() {
            let a = c.bytes[i] as usize;
            if j < strips.len() && i == strips[j].start {
                let width = strips[j].width;
                assert_eq!(
                    &b.strips[3 * j..3 * j + 3],
                    &[i as u32, thin[a], ((width as u32) << 8) | a as u32]
                );
                thick[a] += 1;
                i += width;
                j += 1;
            } else {
                rank[i] = m;
                thin[a] += 1;
                m += 1;
                i += 1;
            }
        }
        assert_eq!(thin, b.thin);
        assert_eq!(thick, b.thick);
        assert_eq!(m, b.m as usize);
        let source: Vec<_> = c
            .psi
            .iter()
            .map(|&i| rank[i])
            .filter(|&r| r != usize::MAX)
            .collect();
        assert_eq!(source.len(), m);
        let mut uncoded = Vec::with_capacity(b.n as usize);
        let mut next = vec![usize::MAX; m];
        let mut span = vec![0..0; m];
        let mut row = c.primary;
        let root = rank[row];
        for _ in 0..m {
            let dst = rank[row];
            assert_eq!(next[dst], usize::MAX);
            let start = uncoded.len();
            loop {
                row = c.psi[row];
                uncoded.push(c.bytes[row]);
                if rank[row] != usize::MAX {
                    break;
                }
            }
            next[dst] = rank[row];
            span[dst] = start..uncoded.len();
        }
        assert_eq!(row, c.primary);
        assert_eq!(uncoded.len(), c.bytes.len());
        let bytes = c.reference(k);
        Self {
            bytes,
            uncoded,
            next,
            span,
            source,
            root,
        }
    }

    fn check(&self, w: &Kernel, b: &Input, res: &ResultSpan, k: Kernels, crc: u32) {
        let word = |band: Band| {
            let code = band.code() as usize;
            if w.lens[code] == LONG {
                long_word(&w.inline16[code], &w.spelling)
            } else {
                &w.inline16[code][..w.lens[code] as usize]
            }
        };
        let mut links = vec![(usize::MAX, 0); self.next.len()];
        let (mut src, mut limit, mut idx) = (0, 0, 0);
        for (a, &count) in b.thin.iter().enumerate() {
            assert_eq!(res.cursors[a], idx);
            limit += count as usize;
            while src < limit {
                let band = w.bands[idx];
                let end = band.end() as usize;
                assert!(src < end && end <= limit);
                let text = word(band);
                assert_eq!(text.last(), Some(&(a as u8)));
                let mut dst = band.dst() as usize;
                for &r in &self.source[src..end] {
                    assert_eq!(links[dst].0, usize::MAX);
                    assert_eq!(self.next[dst], r);
                    assert_eq!(text, &self.uncoded[self.span[dst].clone()]);
                    links[dst] = (r, idx);
                    dst += 1;
                }
                src = end;
                idx += 1;
            }
        }
        assert_eq!((src, idx), (b.m as usize, w.bands.len()));
        let mut pre = Vec::with_capacity(self.uncoded.len());
        let mut row = self.root;
        for _ in 0..src {
            let (next, i) = links[row];
            pre.extend_from_slice(word(w.bands[i]));
            row = next;
        }
        assert_eq!(row, self.root);
        assert_eq!(pre, self.uncoded);
        let mut out = Vec::new();
        rle::unrle(&pre, &mut out, k).unwrap();
        assert_eq!(out, self.bytes);
        assert_eq!(crc::crc32(&out, k), crc);
    }
}

#[derive(Default)]
struct Profile {
    entries: usize,
    max_entries: usize,
    copies: usize,
    resolved_bytes: usize,
    tape: usize,
    peak: usize,
    peak_together: usize,
    spelling: usize,
    long_bands: usize,
    dag_roots: usize,
    dag_leaves: usize,
}

impl Profile {
    fn record(&mut self, b: &Input, w: &Work, res: &ResultSpan, name: &str) {
        self.spelling += w.k.spelling.len();
        self.long_bands +=
            w.k.bands
                .iter()
                .filter(|band| w.k.lens[band.code() as usize] == LONG)
                .count();
        let Some(stop) = res.stop else {
            return;
        };
        self.tape += stop - 256;
        self.peak = self.peak.max(stop);
        let pairs = name.starts_with(['P', 'H']);
        let dag = name.starts_with('N');
        let count = if pairs {
            w.meta.pairs.len()
        } else if dag {
            w.meta.dag.len()
        } else {
            0
        };
        self.entries += count;
        self.max_entries = self.max_entries.max(count);
        self.peak_together = self
            .peak_together
            .max(stop + count * if dag { 12 } else { 8 });
        if pairs {
            for &[h, rhs] in &w.meta.pairs {
                if rhs == 0 {
                    self.copies += 1;
                    let p = (h & FLAT_MASK) as usize + w.out.len() - b.scratch;
                    let mut len = (h >> 19) as usize;
                    if len == FLAT_ESC {
                        len = u32::from_le_bytes(w.out[p - 4..p].try_into().unwrap()) as usize;
                    }
                    self.resolved_bytes += len;
                }
            }
        }
        if dag {
            // Replay the surviving roots after timing-independent validation.
            // Count repeated roots for nodes split by a byte boundary.
            let live = &w.k.edges[5 * b.ns..];
            let mut id = (live[0] >> 16) as usize;
            let mut end = 0;
            let mut idx = 0;
            let mut stack = Vec::new();
            while id != 0 {
                end += live[id * 4 + 2];
                let h = live[id * 4 + 3];
                loop {
                    if h & hill::DAG_BIT != 0 {
                        self.dag_roots += 1;
                        stack.push(h);
                        while let Some(u) = stack.pop() {
                            if u & hill::DAG_BIT == 0 {
                                self.dag_leaves += 1;
                            } else {
                                let (a, b, _) = w.meta.dag[(u & hill::DAG_MASK) as usize];
                                stack.extend([a, b]);
                            }
                        }
                    }
                    idx += 1;
                    if w.k.bands[idx - 1].end() == end {
                        break;
                    }
                }
                id = (live[4 * id] >> 16) as usize;
            }
            assert_eq!(idx, w.k.bands.len());
        }
    }
}

pub(super) fn load(w: &mut Work, report: bool) -> Vec<Input> {
    let data = std::fs::read(std::env::args().nth(1).unwrap()).unwrap();
    let mut scanner = Scanner::new(SliceSource(&data));
    let mut syms = Default::default();
    let mut runs = runs::Runs::default();
    let mut parent = OpenCells::default();
    let mut out = Vec::new();
    let mut rle_runs = Vec::new();
    let mut inputs = Vec::new();
    let mut prof: [Profile; 11] = std::array::from_fn(|_| Profile::default());
    let (mut rows, mut steps, mut bands, mut raw, mut bytes, mut strips) = (0, 0, 0, 0, 0, 0);
    common::visit(|c, k| {
        let mut input = loop {
            let CompactEvent::Block {
                index, symbols: b, ..
            } = scanner.next_compact(std::mem::take(&mut syms)).unwrap()
            else {
                panic!("missing block")
            };
            if (index as usize) < c.id {
                syms = b.syms;
                continue;
            }
            assert_eq!(index as usize, c.id);
            assert!(runs::takes_runs_compact(&b));
            let n = runs::front_compact(&b, &mut runs, k).unwrap();
            assert_eq!(n, c.bytes.len());
            let res =
                parent.invert_and_unrle_runs(&runs, n, b.orig_ptr, &mut out, &mut rle_runs, k);
            assert!(matches!(res, RunsInvertResult::FinishedCrc(crc) if crc == c.expected));
            syms = b.syms;
            break CAPTURE.with(|x| x.take().expect("did not take retained ranks"));
        };
        input.id = c.id;
        let b = &input;
        assert_eq!(b.ns, c.census["strips"]);
        assert_eq!(b.m as usize, c.census["m"]);
        let oracle = Oracle::new(&c, b, k);
        assert_eq!(oracle.bytes, out);
        let mut layout = Vec::new();
        for ((name, arm), p) in ARMS.into_iter().zip(&mut prof) {
            w.restore(b);
            let res = arm(b, w);
            assert_eq!(res.stats.open_nodes, c.census["init_nodes"]);
            assert_eq!(res.stats.steps, c.census["steps"]);
            assert_eq!(w.k.bands.len(), c.census["bands"]);
            assert!(!res.stats.spirals);
            let spans = w.k.bands.iter().map(|band| (band.end(), band.dst()));
            if name == "ship" {
                layout.extend(spans);
            } else {
                assert!(
                    layout.iter().copied().eq(spans),
                    "band layout {name} {}",
                    b.id
                );
            }
            oracle.check(&w.k, b, &res, k, c.expected);
            p.record(b, w, &res, name);
        }
        rows += b.m as usize;
        strips += b.ns;
        raw += b.n as usize;
        bytes += out.len();
        steps += c.census["steps"];
        bands += c.census["bands"];
        inputs.push(input);
    });
    assert_eq!(inputs.len(), 233);
    if report {
        println!("arm\tblocks\tstrips\tsteps\tbands\trows\tpre_rle\toutput\tentries\tmax_entries\tseal_copies\tseal_bytes\ttape_with_headers\tpeak_tape\tpeak_tape_table\tspelling\tlong_bands\tdag_roots\tdag_leaves");
        for ((name, _), p) in ARMS.iter().zip(prof) {
            println!("{name}\t233\t{strips}\t{steps}\t{bands}\t{rows}\t{raw}\t{bytes}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}",
                p.entries,p.max_entries,p.copies,p.resolved_bytes,p.tape,p.peak,p.peak_together,
                p.spelling,p.long_bands,p.dag_roots,p.dag_leaves);
        }
    }
    inputs
}
