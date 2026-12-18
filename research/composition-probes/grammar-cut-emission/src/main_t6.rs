// ---------------------------------------------------------------------------------------------
// T6: emission from nine grammar cuts (README.md, protocol frozen at ae1c9574)
// ---------------------------------------------------------------------------------------------

use std::sync::atomic::AtomicU32;

/// Segments per block: nine cuts at ceil(jD/10)
const SEGS: usize = 10;

/// One segment's cut tuple, in the coordinates of Open's walk
#[derive(Clone, Copy, Default, Debug)]
struct SegPlan {
    /// retained row whose word holds the segment's first encoded byte
    row: u32,
    /// offset of that byte in the word
    off: u32,
    /// encoded (pre-RLE1) start and length
    enc: u32,
    enc_len: u32,
    /// decoded start and length
    dec: u32,
    dec_len: u32,
    /// entering RLE1 state: previous byte, equal-literal streak (4: a count is pending)
    prev: u8,
    streak: u8,
    /// the next segment's entering streak (4: this piece ends on a run's four literals)
    end_streak: u8,
}

fn word_len(perm: &LabelledPerm, e: u32) -> usize {
    let code = ((e & !TAG) >> perm.bits) as usize;
    let l = perm.lens[code];
    if l != LONG {
        usize::from(l)
    } else {
        let (s, e) = long_bounds(&perm.inline16[code]);
        e - s
    }
}

/// The oracle: the nine cut tuples of the block whose exact pre-RLE1 output is `pre`
/// (untimed; the grammar route's descent returns the same tuples). Returns the plan and D.
fn plan(perm: &LabelledPerm, pre: &[u8]) -> (Vec<SegPlan>, usize) {
    let n = pre.len();
    let mut dec: Vec<u64> = Vec::with_capacity(n + 1);
    let mut st: Vec<(u8, u8)> = Vec::with_capacity(n + 1);
    let (mut d, mut prev, mut streak) = (0u64, 0u8, 0u8);
    for &b in pre {
        dec.push(d);
        st.push((prev, streak));
        if streak == 4 {
            d += u64::from(b);
            streak = 0;
        } else {
            d += 1;
            if streak > 0 && b == prev {
                streak += 1;
            } else {
                streak = 1;
            }
            prev = b;
        }
    }
    dec.push(d);
    st.push((prev, streak));
    // earliest encoded boundary attaining or exceeding each threshold
    let mut e = vec![0usize];
    for j in 1..SEGS {
        let t = (j as u64 * d).div_ceil(SEGS as u64);
        e.push(dec.partition_point(|&x| x < t));
    }
    e.push(n);
    // Open's coordinates by one walk of the induced cycle from the mark
    let mask = (1u32 << perm.bits) - 1;
    let mut coords = vec![(perm.mark, 0u32); SEGS];
    let (mut r, mut cum, mut k) = (perm.mark, 0usize, 0usize);
    while k < SEGS && cum < n {
        let edge = perm.edges[r as usize];
        let len = word_len(perm, edge);
        while k < SEGS && e[k] < cum + len {
            coords[k] = (r, (e[k] - cum) as u32);
            k += 1;
        }
        cum += len;
        r = edge & mask;
    }
    let plans = (0..SEGS)
        .map(|s| SegPlan {
            row: coords[s].0,
            off: coords[s].1,
            enc: e[s] as u32,
            enc_len: (e[s + 1] - e[s]) as u32,
            dec: dec[e[s]] as u32,
            dec_len: (dec[e[s + 1]] - dec[e[s]]) as u32,
            prev: st[e[s]].0,
            streak: st[e[s]].1,
            end_streak: st[e[s + 1]].1,
        })
        .collect();
    (plans, d as usize)
}

/// RLE1 undone on one piece from its entering state: a stateful scalar head until the parse is
/// resynchronised, then shipped `unrle` (its run test looks ahead, so it must start fresh and
/// must not end on a run's four literals whose count lies in the next piece)
fn rle1_piece(src: &[u8], p: &SegPlan, piece: &mut Vec<u8>, k: Kernels) -> bool {
    piece.clear();
    let (prev, mut streak) = (p.prev, p.streak);
    let mut i = 0;
    while i < src.len() {
        let b = src[i];
        if streak == 0 || (streak < 4 && b != prev) {
            break;
        }
        i += 1;
        if streak == 4 {
            let l = piece.len();
            piece.resize(l + usize::from(b), prev);
            streak = 0;
        } else {
            piece.push(b);
            streak += 1;
        }
    }
    let rest = &src[i..];
    if rest.is_empty() {
        return true;
    }
    if p.end_streak == 4 {
        if rest.len() < 4 {
            return false;
        }
        let (a, run) = rest.split_at(rest.len() - 4);
        if mibz2::rle::unrle(a, piece, k).is_err() {
            return false;
        }
        piece.extend_from_slice(run);
        true
    } else {
        mibz2::rle::unrle(rest, piece, k).is_ok()
    }
}

/// x·r mod P (CRC-32/BZIP2, MSB first)
#[inline]
fn mulx(r: u32) -> u32 {
    if r & 0x8000_0000 != 0 {
        (r << 1) ^ mibz2::crc::POLY
    } else {
        r << 1
    }
}

/// a·b mod P
fn mulmod(a: u32, b: u32) -> u32 {
    let mut r = 0u32;
    for i in (0..32).rev() {
        r = mulx(r);
        if (b >> i) & 1 == 1 {
            r ^= a;
        }
    }
    r
}

/// x^(8·len) mod P
fn xpow8(mut len: usize) -> u32 {
    let mut result = 1u32;
    let mut base = 1u32 << 8;
    while len > 0 {
        if len & 1 == 1 {
            result = mulmod(result, base);
        }
        base = mulmod(base, base);
        len >>= 1;
    }
    result
}

/// The block CRC from each piece's register taken from zero, in order: the register after
/// `a` then `b` from `s` is `update(0, b) ^ update(s, a)·x^(8|b|)`
fn combine_regs(regs: &[AtomicU32; SEGS], plan: &[SegPlan]) -> u32 {
    let mut r = !0u32;
    for (q, p) in regs.iter().zip(plan) {
        r = mulmod(r, xpow8(p.dec_len as usize)) ^ q.load(Ordering::Acquire);
    }
    !r
}

/// One segment's work: its staging (pre-RLE1 bytes), its decoded piece and its output range
struct Job<'a> {
    s: usize,
    stage: &'a mut Vec<u8>,
    piece: &'a mut Vec<u8>,
    dst: &'a mut [u8],
}

struct GCtx<'a> {
    edges: &'a [u32],
    spelling: &'a [u8],
    inline: &'a [[u8; INLINE]],
    lens: &'a [u8],
    bits: u32,
    mask: u32,
    plan: &'a [SegPlan],
    k: Kernels,
    regs: [AtomicU32; SEGS],
    bad: AtomicBool,
}

impl GCtx<'_> {
    fn new<'a>(perm: &'a LabelledPerm, plan: &'a [SegPlan], k: Kernels) -> GCtx<'a> {
        GCtx {
            edges: &perm.edges[..perm.m as usize],
            spelling: &perm.spelling,
            inline: &perm.inline16,
            lens: &perm.lens,
            bits: perm.bits,
            mask: (1u32 << perm.bits) - 1,
            plan,
            k,
            regs: std::array::from_fn(|_| AtomicU32::new(0)),
            bad: AtomicBool::new(false),
        }
    }

    /// Append the word of `edge` to `buf` at `*cur` (as #2789's `Ctx::word`)
    #[inline(always)]
    fn word(&self, edge: u32, buf: &mut Vec<u8>, cur: &mut usize) {
        let code = ((edge & !TAG) >> self.bits) as usize;
        let len = self.lens[code];
        if len != LONG {
            if *cur + INLINE > buf.len() {
                grow(buf, *cur + INLINE);
            }
            buf[*cur..*cur + INLINE].copy_from_slice(&self.inline[code]);
            *cur += usize::from(len);
        } else {
            let (s, e) = long_bounds(&self.inline[code]);
            let w = &self.spelling[s..e];
            if *cur + w.len() + INLINE > buf.len() {
                grow(buf, *cur + w.len() + INLINE);
            }
            buf[*cur..*cur + w.len()].copy_from_slice(w);
            *cur += w.len();
        }
    }

    /// A thread's part: walk its segments as interleaved lanes, then finish each piece
    fn run(&self, jobs: &mut [Job]) {
        let l = jobs.len();
        let mut row = [0u32; SEGS];
        let mut cur = [0usize; SEGS];
        let mut end = [0usize; SEGS];
        let mut active = 0;
        for (i, j) in jobs.iter().enumerate() {
            let p = &self.plan[j.s];
            row[i] = p.row;
            if p.enc_len > 0 {
                end[i] = (p.off + p.enc_len) as usize;
                active += 1;
            }
        }
        while active > 0 {
            for i in 0..l {
                if cur[i] < end[i] {
                    let e = self.edges[row[i] as usize];
                    self.word(e, jobs[i].stage, &mut cur[i]);
                    row[i] = e & self.mask;
                    if cur[i] >= end[i] {
                        active -= 1;
                    }
                }
            }
        }
        for j in jobs.iter_mut() {
            let p = &self.plan[j.s];
            let src = &j.stage[p.off as usize..(p.off + p.enc_len) as usize];
            if !rle1_piece(src, p, j.piece, self.k) || j.piece.len() != j.dst.len() {
                self.bad.store(true, Ordering::Relaxed);
                continue;
            }
            let q = mibz2::crc::update_with(0, j.piece, self.k);
            self.regs[j.s].store(q, Ordering::Release);
            j.dst.copy_from_slice(j.piece);
        }
    }
}

/// Reusable per-segment buffers
struct GBufs {
    stages: Vec<Vec<u8>>,
    pieces: Vec<Vec<u8>>,
    out: Vec<u8>,
}

impl GBufs {
    fn new() -> Self {
        GBufs {
            stages: (0..SEGS).map(|_| Vec::new()).collect(),
            pieces: (0..SEGS).map(|_| Vec::new()).collect(),
            out: Vec::new(),
        }
    }
}

/// `G_W`: the ten segments on `w` threads (segment `s` on thread `s mod w`), helpers already
/// spinning. Returns (timed µs, CRC, exact-so-far). The output is `bufs.out`.
fn g_pooled(perm: &LabelledPerm, plan: &[SegPlan], d: usize, w: usize, bufs: &mut GBufs) -> (f64, u32, bool) {
    let k = Kernels::detect();
    if bufs.out.len() != d {
        bufs.out.clear();
        bufs.out.resize(d, 0);
    }
    let ctx = GCtx::new(perm, plan, k);
    let mut rest: &mut [u8] = &mut bufs.out;
    let mut dsts = Vec::with_capacity(SEGS);
    for p in plan {
        let (a, b) = std::mem::take(&mut rest).split_at_mut(p.dec_len as usize);
        dsts.push(a);
        rest = b;
    }
    let mut per: Vec<Vec<Job>> = (0..w).map(|_| Vec::new()).collect();
    for (s, ((stage, piece), dst)) in bufs
        .stages
        .iter_mut()
        .zip(bufs.pieces.iter_mut())
        .zip(dsts)
        .enumerate()
    {
        per[s % w].push(Job { s, stage, piece, dst });
    }
    if w == 1 {
        let t0 = Instant::now();
        ctx.run(&mut per[0]);
        let crc = combine_regs(&ctx.regs, plan);
        let t = us(t0);
        return (t, crc, !ctx.bad.load(Ordering::Relaxed));
    }
    let ready = AtomicUsize::new(0);
    let epoch = AtomicUsize::new(0);
    let done = AtomicUsize::new(0);
    let mut it = per.into_iter();
    let mut j0 = it.next().expect("thread 0 jobs");
    let mut timed = 0.0;
    let mut crc = 0;
    std::thread::scope(|sc| {
        for mut jobs in it {
            let (ctx, ready, epoch, done) = (&ctx, &ready, &epoch, &done);
            sc.spawn(move || {
                ready.fetch_add(1, Ordering::AcqRel);
                while epoch.load(Ordering::Acquire) == 0 {
                    std::hint::spin_loop();
                }
                ctx.run(&mut jobs);
                done.fetch_add(1, Ordering::AcqRel);
            });
        }
        while ready.load(Ordering::Acquire) < w - 1 {
            std::hint::spin_loop();
        }
        let t0 = Instant::now();
        epoch.store(1, Ordering::Release);
        ctx.run(&mut j0);
        while done.load(Ordering::Acquire) < w - 1 {
            std::hint::spin_loop();
        }
        crc = combine_regs(&ctx.regs, plan);
        timed = us(t0);
    });
    (timed, crc, !ctx.bad.load(Ordering::Relaxed))
}

/// `S_s`: each segment alone, one lane, one thread (µs per segment), and the combine (µs)
fn g_spans(perm: &LabelledPerm, plan: &[SegPlan], d: usize, bufs: &mut GBufs) -> ([f64; SEGS], f64, bool) {
    let k = Kernels::detect();
    if bufs.out.len() != d {
        bufs.out.clear();
        bufs.out.resize(d, 0);
    }
    let ctx = GCtx::new(perm, plan, k);
    let mut rest: &mut [u8] = &mut bufs.out;
    let mut spans = [0.0; SEGS];
    for (s, (stage, piece)) in bufs.stages.iter_mut().zip(bufs.pieces.iter_mut()).enumerate() {
        let (dst, b) = std::mem::take(&mut rest).split_at_mut(plan[s].dec_len as usize);
        rest = b;
        let mut jobs = [Job { s, stage, piece, dst }];
        let t0 = Instant::now();
        ctx.run(&mut jobs);
        spans[s] = us(t0);
    }
    let t0 = Instant::now();
    let crc = combine_regs(&ctx.regs, plan);
    let comb = us(t0);
    std::hint::black_box(crc);
    (spans, comb, !ctx.bad.load(Ordering::Relaxed))
}

/// The shipped emission `E0`: four-lane walk, then RLE1 and CRC (µs, CRC)
fn e0(perm: &mut LabelledPerm, n: usize, arena: &mut LanesArena, pre: &mut Vec<u8>, decoded: &mut Vec<u8>) -> (f64, u32) {
    let k = Kernels::detect();
    let t0 = Instant::now();
    walk_perm(perm, n, arena, pre);
    decoded.clear();
    mibz2::rle::unrle(pre, decoded, k).expect("unrle");
    let crc = mibz2::crc::crc32(decoded, k);
    (us(t0), crc)
}

/// `Q4`: #2789's `P_4`, then RLE1 and CRC on the caller (µs, CRC)
fn q4(perm: &mut LabelledPerm, n: usize, stages: &mut [Stage], pre: &mut Vec<u8>, decoded: &mut Vec<u8>) -> (f64, u32) {
    let k = Kernels::detect();
    let (took, t) = walk_pooled(perm, n, 4, stages, pre);
    assert!(took, "Q4 fell back");
    let t0 = Instant::now();
    decoded.clear();
    mibz2::rle::unrle(pre, decoded, k).expect("unrle");
    let crc = mibz2::crc::crc32(decoded, k);
    (t + us(t0), crc)
}

const GW: [usize; 3] = [1, 2, 4];

/// Check every G arm and the spans against the reference decoded bytes and CRC
fn check_g(perm: &LabelledPerm, pre: &[u8], bufs: &mut GBufs, what: &str) {
    let k = Kernels::detect();
    let mut want = Vec::new();
    mibz2::rle::unrle(pre, &mut want, k).expect("reference unrle");
    let want_crc = mibz2::crc::crc32(&want, k);
    let (plan, d) = plan(perm, pre);
    assert_eq!(d, want.len(), "{what}: D");
    for &w in &GW {
        bufs.out.iter_mut().for_each(|b| *b = 0xA5);
        let (_, crc, ok) = g_pooled(perm, &plan, d, w, bufs);
        assert!(ok, "{what}: G{w} piece failed");
        assert!(bufs.out == want, "{what}: G{w} bytes");
        assert_eq!(crc, want_crc, "{what}: G{w} crc");
    }
    bufs.out.iter_mut().for_each(|b| *b = 0x5A);
    let (_, _, ok) = g_spans(perm, &plan, d, bufs);
    assert!(ok && bufs.out == want, "{what}: spans");
}

struct GRow {
    index: usize,
    n: usize,
    m: usize,
    d: usize,
    pending_cuts: usize,
    e0: f64,
    q4: f64,
    g: [f64; 3],
    p10: f64,
    sum_s: f64,
}

fn measure_g(c: &Case, stages: &mut [Stage], bufs: &mut GBufs) -> Option<GRow> {
    let mut kern = Open1Kernel::default();
    let mut perm = LabelledPerm::default();
    kern.construct(c.runs.records(), c.n as u32, c.orig_ptr, LIMIT, &mut perm);
    if !lanes_fits(&perm) || (perm.m as usize) < 4 * S {
        return None;
    }
    let mut arena = LanesArena::default();
    let (mut pre, mut decoded) = (Vec::new(), Vec::new());
    walk_perm(&mut perm, c.n, &mut arena, &mut pre);
    assert_eq!(pre, c.expected, "A0 block {}", c.index);
    check_g(&perm, &pre, bufs, &format!("block {}", c.index));
    let (plan, d) = plan(&perm, &pre);
    let pending_cuts = plan[1..].iter().filter(|p| p.streak == 4).count();
    let (_, want_crc) = e0(&mut perm, c.n, &mut arena, &mut pre, &mut decoded);
    let (_, qcrc) = q4(&mut perm, c.n, stages, &mut pre, &mut decoded);
    assert_eq!(qcrc, want_crc);
    let (mut ve, mut vq, mut vp, mut vs) = (vec![], vec![], vec![], vec![]);
    let mut vg: [Vec<f64>; 3] = Default::default();
    let steps = 6;
    for round in 0..ROUNDS {
        for step in 0..steps {
            match (step + round) % steps {
                0 => ve.push(e0(&mut perm, c.n, &mut arena, &mut pre, &mut decoded).0),
                1 => vq.push(q4(&mut perm, c.n, stages, &mut pre, &mut decoded).0),
                2..=4 => {
                    let wi = (step + round) % steps - 2;
                    let (t, crc, ok) = g_pooled(&perm, &plan, d, GW[wi], bufs);
                    assert!(ok && crc == want_crc);
                    vg[wi].push(t);
                }
                _ => {
                    let (spans, comb, ok) = g_spans(&perm, &plan, d, bufs);
                    assert!(ok);
                    let mx = spans.iter().cloned().fold(0.0, f64::max);
                    vp.push(mx + comb);
                    vs.push(spans.iter().sum::<f64>() + comb);
                }
            }
        }
    }
    Some(GRow {
        index: c.index,
        n: c.n,
        m: perm.m as usize,
        d,
        pending_cuts,
        e0: median(&mut ve),
        q4: median(&mut vq),
        g: std::array::from_fn(|i| median(&mut vg[i])),
        p10: median(&mut vp),
        sum_s: median(&mut vs),
    })
}

fn report_g(label: &str, rows: &[GRow]) {
    println!("# {label}: {} blocks", rows.len());
    println!("index\tn\tm\tD\tpending_cuts\tE0_us\tQ4_us\tG1_us\tG2_us\tG4_us\tP10_us\tsumS_us");
    for r in rows {
        println!(
            "{}\t{}\t{}\t{}\t{}\t{:.1}\t{:.1}\t{:.1}\t{:.1}\t{:.1}\t{:.1}\t{:.1}",
            r.index, r.n, r.m, r.d, r.pending_cuts, r.e0, r.q4, r.g[0], r.g[1], r.g[2], r.p10, r.sum_s
        );
    }
    let col = |f: &dyn Fn(&GRow) -> f64| {
        let mut v: Vec<f64> = rows.iter().map(f).collect();
        median(&mut v)
    };
    println!("# medians over blocks");
    println!(
        "E0 {:.1} us  Q4 {:.1} us  G1 {:.1}  G2 {:.1}  G4 {:.1}  P10 {:.1}  sumS {:.1}",
        col(&|r| r.e0),
        col(&|r| r.q4),
        col(&|r| r.g[0]),
        col(&|r| r.g[1]),
        col(&|r| r.g[2]),
        col(&|r| r.p10),
        col(&|r| r.sum_s)
    );
    for (i, w) in GW.iter().enumerate() {
        println!(
            "W={w}: median(E0/G) {:.3}  median(Q4/G) {:.3}  blocks G<E0 {}/{}  G<Q4 {}/{}",
            col(&|r| r.e0 / r.g[i]),
            col(&|r| r.q4 / r.g[i]),
            rows.iter().filter(|r| r.g[i] < r.e0).count(),
            rows.len(),
            rows.iter().filter(|r| r.g[i] < r.q4).count(),
            rows.len()
        );
    }
    println!(
        "median(E0/Q4) {:.3}  projection median(E0/P10) {:.3}  median(sumS/G1) {:.3}",
        col(&|r| r.e0 / r.q4),
        col(&|r| r.e0 / r.p10),
        col(&|r| r.sum_s / r.g[0])
    );
    let r4 = col(&|r| r.e0 / r.g[2]);
    let q = col(&|r| r.q4 / r.g[2]);
    let v1 = if r4 >= 1.10 {
        "FASTER"
    } else if r4 < 0.95 {
        "SLOWER"
    } else {
        "NEUTRAL"
    };
    let v2 = if q >= 1.05 {
        "BEATS-ANCHOR-GLUE"
    } else if q <= 0.95 {
        "LOSES"
    } else {
        "TIES"
    };
    println!("VERDICT r4={r4:.3} {v1}; q4={q:.3} {v2}");
}

fn exact_g(all: &[Case]) {
    let mut bufs = GBufs::new();
    let (mut taken, mut skipped, mut pending) = (0, 0, 0);
    for c in all {
        let mut kern = Open1Kernel::default();
        let mut perm = LabelledPerm::default();
        kern.construct(c.runs.records(), c.n as u32, c.orig_ptr, LIMIT, &mut perm);
        if !lanes_fits(&perm) || perm.wide {
            skipped += 1;
            continue;
        }
        let mut pre = Vec::new();
        perm.emit_reference(c.n, &mut pre);
        assert_eq!(pre, c.expected, "reference block {}", c.index);
        check_g(&perm, &pre, &mut bufs, &format!("wikidata block {}", c.index));
        pending += plan(&perm, &pre).0[1..].iter().filter(|p| p.streak == 4).count();
        taken += 1;
    }
    println!("EXACT_WIKIDATA blocks={} g_taken={taken} skipped={skipped} pending_count_cuts={pending}", all.len());
    let mut checked = 0;
    for (name, bz2) in build_guard_corpora(&PathBuf::from("../../..")) {
        let mut kern = Open1Kernel::default();
        let mut perm = LabelledPerm::default();
        for b in corpora::extract_blocks(&bz2) {
            kern.construct(b.runs.records(), b.n as u32, b.orig_ptr, LIMIT, &mut perm);
            if !lanes_fits(&perm) || perm.wide {
                continue;
            }
            let mut pre = Vec::new();
            perm.emit_reference(b.n, &mut pre);
            assert_eq!(sha256_hex(&pre), b.expected_ibwt_sha256, "guard {name}");
            check_g(&perm, &pre, &mut bufs, &format!("guard {name} block {}", b.index));
            checked += 1;
        }
        println!("guard {name}: ok");
    }
    println!("EXACT_GUARDS blocks={checked}");
}

/// Synthetic RLE1 states at every cut position: every boundary of short texts rich in runs
fn exact_synthetic() {
    let k = Kernels::detect();
    let (mut checked, mut pending) = (0, 0);
    // RLE1-encode decoded texts dense in runs of every length 1..=300 (bzip2's encoder)
    let enc = |text: &[u8]| -> Vec<u8> {
        let mut o = Vec::new();
        let mut i = 0;
        while i < text.len() {
            let c = text[i];
            let mut j = i;
            while j < text.len() && text[j] == c && j - i < 259 {
                j += 1;
            }
            let r = j - i;
            if r >= 4 {
                o.extend_from_slice(&[c, c, c, c, (r - 4) as u8]);
            } else {
                o.extend(std::iter::repeat(c).take(r));
            }
            i = j;
        }
        o
    };
    let mut seed = 0x2545_F491_u32;
    let mut rnd = move || {
        seed ^= seed << 13;
        seed ^= seed >> 17;
        seed ^= seed << 5;
        seed
    };
    let mut texts: Vec<Vec<u8>> = vec![b"aaaa\x00bbbb\x05cccc\x01aaaa\x00aaaa\x03xyzzzz\x02z".to_vec()];
    for alpha in [1u32, 2, 3, 5] {
        let mut t = Vec::new();
        while t.len() < 3000 {
            let c = (rnd() % alpha) as u8;
            let r = match rnd() % 4 {
                0 => 1,
                1 => 1 + rnd() % 8,
                2 => 3 + rnd() % 3,
                _ => 1 + rnd() % 300,
            };
            t.extend(std::iter::repeat(c).take(r as usize));
        }
        texts.push(enc(&t));
    }
    for pre in texts {
        let mut want = Vec::new();
        mibz2::rle::unrle(&pre, &mut want, k).expect("synthetic text is valid RLE1");
        // every split point of the pre-RLE1 text into two pieces
        for cut in 0..=pre.len() {
            let mut d = 0u64;
            let (mut prev, mut streak) = (0u8, 0u8);
            let mut states = Vec::new();
            for &b in &pre {
                states.push((d, prev, streak));
                if streak == 4 {
                    d += u64::from(b);
                    streak = 0;
                } else {
                    d += 1;
                    streak = if streak > 0 && b == prev { streak + 1 } else { 1 };
                    prev = b;
                }
            }
            states.push((d, prev, streak));
            let mk = |a: usize, b: usize| SegPlan {
                prev: states[a].1,
                streak: states[a].2,
                end_streak: states[b].2,
                dec: states[a].0 as u32,
                dec_len: (states[b].0 - states[a].0) as u32,
                ..Default::default()
            };
            let (p0, p1) = (mk(0, cut), mk(cut, pre.len()));
            pending += usize::from(states[cut].2 == 4);
            let (mut a, mut b) = (Vec::new(), Vec::new());
            assert!(rle1_piece(&pre[..cut], &p0, &mut a, k), "piece 0 at {cut}");
            assert!(rle1_piece(&pre[cut..], &p1, &mut b, k), "piece 1 at {cut}");
            a.extend_from_slice(&b);
            assert!(a == want, "synthetic split at {cut}");
            checked += 1;
        }
    }
    println!("EXACT_SYNTHETIC splits={checked} pending_count_splits={pending}");
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let mode = args.get(1).map(String::as_str).unwrap_or("dev");
    if mode == "synthetic" {
        exact_synthetic();
        return;
    }
    let windows = PathBuf::from(args.get(2).expect("windows_dir"));
    let cache = PathBuf::from(args.get(3).expect("cache_bz2"));
    let bz2 = load_or_build_wikidata_bz2(&windows, &cache);
    let all = cases(&bz2);
    let open: Vec<&Case> = all.iter().filter(|c| c.open).collect();
    assert_eq!(open.len(), 233);
    let pick: Vec<&Case> = match mode {
        "exact" => {
            exact_synthetic();
            exact_g(&all);
            return;
        }
        "dev" => open[..16].to_vec(),
        "confirm" => open[117..].to_vec(),
        _ => panic!("mode"),
    };
    let mut stages: Vec<Stage> = (0..4).map(|_| Stage::default()).collect();
    let mut bufs = GBufs::new();
    let mut rows = Vec::new();
    let mut skipped = 0;
    for c in pick {
        match measure_g(c, &mut stages, &mut bufs) {
            Some(r) => rows.push(r),
            None => skipped += 1,
        }
    }
    println!("# skipped (m < 4S or lanes do not fit): {skipped}");
    report_g(mode, &rows);
}
