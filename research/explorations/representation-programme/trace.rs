// Untimed. Appended to the scratch programme module by trace.sh.
// Cache counts only. No constructor timing and no output production.
struct Cache<const W: usize> {
    sets: Vec<[usize; W]>,
    misses: u64,
}
impl<const W: usize> Cache<W> {
    fn new(kib: usize) -> Self {
        Self {
            sets: vec![[usize::MAX; W]; kib * 16 / W],
            misses: 0,
        }
    }
    #[inline(always)]
    fn touch(&mut self, line: usize) {
        let s = line % self.sets.len();
        let mut v = line;
        for x in &mut self.sets[s] {
            std::mem::swap(x, &mut v);
            if v == line {
                return;
            }
        }
        self.misses += 1;
    }
}
struct Trace {
    l1: Cache<8>,
    l2: Cache<4>,
    llc: Cache<16>,
    probes: u64,
    paired: [u64; 3],
}
impl Trace {
    fn new() -> Self {
        Self {
            l1: Cache::new(32),
            l2: Cache::new(256),
            llc: Cache::new(2048),
            probes: 0,
            paired: [0; 3],
        }
    }
    #[inline(always)]
    fn pair(&mut self, piece: usize, hint: usize) {
        // The two addresses are ready together. Count only the slower
        // tier on the latency path, while both use lookup service.
        let before = [self.l1.misses, self.l2.misses, self.llc.misses];
        self.read(piece);
        self.read(hint);
        for (i, end) in [self.l1.misses, self.l2.misses, self.llc.misses]
            .into_iter()
            .enumerate()
        {
            self.paired[i] += u64::from(end - before[i] == 2);
        }
    }
    fn read(&mut self, line: usize) {
        self.probes += 1;
        self.l1.touch(line);
        self.l2.touch(line);
        self.llc.touch(line);
    }
}

// Same 511 cuts as the room walk plus the primary. Each lane gets the
// next available segment at a cut. Assume free joins, flags and starts.
fn tour(next: &[usize], primary: usize, lanes: usize) -> Vec<usize> {
    let n = next.len();
    let mut starts = Vec::new();
    crate::bwt::random_rows(n, 511, &mut starts);
    starts.push(primary as u32);
    starts.sort_unstable();
    starts.dedup();
    let mut cut = vec![false; n];
    for &i in &starts {
        cut[i as usize] = true;
    }
    let mut work = starts.into_iter().map(|x| x as usize);
    let mut live: Vec<_> = work.by_ref().take(lanes).collect();
    let mut order = Vec::with_capacity(n);
    while !live.is_empty() {
        live.retain_mut(|i| {
            order.push(*i);
            *i = next[*i];
            if !cut[*i] {
                return true;
            }
            if let Some(j) = work.next() {
                *i = j;
                true
            } else {
                false
            }
        });
    }
    assert_eq!(order.len(), n);
    let mut seen = vec![false; n];
    for &i in &order {
        assert!(!std::mem::replace(&mut seen[i], true));
    }
    order
}
fn predecessor(x: &[Piece], row: usize, t: &mut Trace) -> usize {
    let (mut lo, mut hi) = (0, x.len());
    while hi - lo > 1 {
        let mid = (lo + hi) / 2;
        t.read(mid / 8);
        if x[mid].0 as usize <= row {
            lo = mid;
        } else {
            hi = mid;
        }
    }
    lo
}
fn census(id: usize, b: &Block, psi: &[u32], lanes: usize) {
    let n = b.n;
    let r = b.runs.records().len();
    let fwd: Vec<_> = psi.iter().map(|v| (v >> 8) as usize).collect();
    let mut back = vec![0; n];
    for (i, &j) in fwd.iter().enumerate() {
        back[j] = i;
    }
    let p = b.symbols.orig_ptr as usize;
    let mut aff = Affine::default();
    aff.build::<false, false>(&b.runs);
    let mut wave = Wave::default();
    wave.build(&b.runs);
    let [mut a, mut q, mut m, mut w, mut d] = std::array::from_fn(|_| Trace::new());
    let stride = r.div_ceil(16);
    for row in tour(&back, p, lanes) {
        let i = predecessor(&aff.pieces, row, &mut a);
        let (start, to) = aff.pieces[i];
        assert_eq!(back[row], (to >> 8) as usize + row - start as usize);
        let mut j = i;
        for k in 0..8 {
            w.read(k * stride + j / 16);
            let v = wave.levels[k][j] as usize;
            j = if v & 1 == 0 {
                j - (v >> 1)
            } else {
                wave.zeros[k] + (v >> 1)
            };
        }
        w.read(8 * stride + j / 16);
    }
    aff.build::<true, true>(&b.runs);
    let x = &aff.pieces;
    let mut skips = 0u64;
    for row in tour(&fwd, p, lanes) {
        let i = predecessor(x, row, &mut q);
        let (start, to) = x[i];
        let dest = (to >> 8) as usize + row - start as usize;
        assert_eq!(dest, fwd[row]);
        m.pair(i / 8, r.div_ceil(8) + i / 16);
        let mut j = aff.hints[i] as usize;
        while j + 1 < r {
            m.read((j + 1) / 8);
            if x[j + 1].0 as usize > dest {
                break;
            }
            skips += 1;
            j += 1;
        }
        assert!(x[j].0 as usize <= dest);
        d.read(row / 16);
    }
    for (name, t) in [("A", a), ("Q", q), ("M", m), ("W", w), ("D", d)] {
        println!(
            "{id}\t{lanes}\t{name}\t{n}\t{r}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}",
            t.probes,
            t.l1.misses,
            t.l2.misses,
            t.llc.misses,
            if name == "M" { skips } else { 0 },
            t.paired[0],
            t.paired[1],
            t.paired[2]
        );
    }
}
