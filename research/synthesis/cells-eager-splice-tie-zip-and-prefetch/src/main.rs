use cells_eager_splice_tie_zip_and_prefetch::{
    column_to_recs, lf_walk_oracle, CensusStats, PrefetchSiteStats, ProbeKernel,
};
use mibz2::bits::Bits;
use mibz2::block::{read_item, Item, BLOCK_MAGIC};
use mibz2::mtf;
use mibz2::stream::{Event, Scanner, SliceSource};
use mibz2::{combine, decode_block, Kernels, Scratch};
use std::hint::black_box;
use std::path::Path;
use std::time::Instant;

struct Block {
    idx: usize,
    n: usize,
    p: u32,
    recs: Vec<u16>,
    expected: Vec<u8>,
}

fn load_blocks(path: &Path, min_rows: usize, keep_expected: bool) -> Vec<Block> {
    let data = std::fs::read(path).expect("read bz2 file");
    let k = Kernels::detect();
    let mut sc = Scanner::new(SliceSource(&data));
    let mut ll = Vec::new();
    let mut counts = [0u32; 256];
    let mut syms = Vec::new();
    let mut blocks = Vec::new();
    let mut idx = 0usize;
    while let Event::Block { symbols: b, .. } = sc.next(std::mem::take(&mut syms)).unwrap() {
        mtf::mtf(&b, &mut ll, &mut counts, k).unwrap();
        if ll.len() >= min_rows {
            let n = ll.len();
            let recs = column_to_recs(&ll);
            let expected = if keep_expected {
                lf_walk_oracle(&ll, b.orig_ptr)
            } else {
                Vec::new()
            };
            blocks.push(Block {
                idx,
                n,
                p: b.orig_ptr,
                recs,
                expected,
            });
            idx += 1;
        }
        syms = b.syms;
    }
    blocks
}

#[derive(Default)]
struct BitWriter {
    bytes: Vec<u8>,
    acc: u64,
    bits: u32,
}

impl BitWriter {
    fn put(&mut self, val: u64, n: u32) {
        self.acc = (self.acc << n) | (val & ((1u64 << n) - 1));
        self.bits += n;
        while self.bits >= 8 {
            self.bits -= 8;
            self.bytes.push((self.acc >> self.bits) as u8);
        }
    }
    fn finish(mut self) -> Vec<u8> {
        if self.bits > 0 {
            self.bytes.push((self.acc << (8 - self.bits)) as u8);
        }
        self.bytes
    }
}

fn extract_wikidata(windows_dir: &Path, out_bz2: &Path) {
    let mut out_all = Vec::new();
    let mut total_blocks = 0usize;
    let mut total_decoded = 0usize;
    for wi in 0..12 {
        let wpath = windows_dir.join(format!("w{wi:02}.bin"));
        let data = std::fs::read(&wpath).unwrap_or_else(|e| panic!("read {wpath:?}: {e}"));
        let first = (0..data.len() as u64 * 8 - 48)
            .find(|&b| {
                let mut br = Bits::at(&data, b);
                ((br.bits(24) as u64) << 24) | br.bits(24) as u64 == BLOCK_MAGIC
            })
            .expect("block magic");
        let mut bit = first;
        let mut level = 9u32;
        let mut blocks: Vec<(u64, u64, u32)> = Vec::new();
        let mut want = Vec::new();
        let mut scratch: Scratch = Scratch::default();
        let mut syms = Vec::new();
        loop {
            let mut br = Bits::at(&data, bit);
            let item = read_item(&mut br, level, syms);
            if br.overran() {
                break;
            }
            let end = br.bit_pos();
            match item {
                Ok(Item::Block(b)) => {
                    let crc = decode_block(&b, Kernels::detect(), &mut scratch, &mut want)
                        .unwrap_or_else(|k| panic!("w{wi:02} bit {bit}: {k}"));
                    total_decoded += want.len();
                    blocks.push((bit, end, crc));
                    syms = b.syms;
                    bit = end;
                }
                Ok(Item::End(_)) => {
                    let at = end.div_ceil(8) as usize;
                    match data.get(at..at + 4) {
                        Some([b'B', b'Z', b'h', l @ b'1'..=b'9']) => {
                            level = (l - b'0') as u32;
                            bit = (at as u64 + 4) * 8;
                            syms = Vec::new();
                        }
                        _ => break,
                    }
                }
                Err((k, _)) => panic!("w{wi:02} bit {bit}: {k}"),
            }
        }
        let mut w = BitWriter::default();
        for &c in b"BZh9" {
            w.put(c as u64, 8);
        }
        for &(s, e, _) in &blocks {
            let mut br = Bits::at(&data, s);
            let mut left = e - s;
            while left > 0 {
                let n = left.min(32) as u32;
                w.put(br.bits(n) as u64, n);
                left -= n as u64;
            }
        }
        w.put(0x1772_4538_5090, 48);
        w.put(combine(blocks.iter().map(|b| b.2)) as u64, 32);
        let stream = w.finish();
        total_blocks += blocks.len();
        out_all.extend_from_slice(&stream);
    }
    if let Some(p) = out_bz2.parent() {
        std::fs::create_dir_all(p).unwrap();
    }
    std::fs::write(out_bz2, &out_all).unwrap();
    eprintln!(
        "extracted {} blocks, {} compressed bytes, {} decoded bytes -> {}",
        total_blocks,
        out_all.len(),
        total_decoded,
        out_bz2.display()
    );
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Arm {
    Control,
    SpliceGeo,
    NoAhead,
    FreshAhead,
    WordAhead,
    PtrAhead,
    TieV,
    FreshAheadTieV,
    PtrAheadTieV,
    Tie2Zip,
    Tie2ZipNoAhead,
    Tie2ZipFreshAhead,
}

const ALL_ARMS: [Arm; 12] = [
    Arm::Control,
    Arm::SpliceGeo,
    Arm::NoAhead,
    Arm::FreshAhead,
    Arm::WordAhead,
    Arm::PtrAhead,
    Arm::TieV,
    Arm::FreshAheadTieV,
    Arm::PtrAheadTieV,
    Arm::Tie2Zip,
    Arm::Tie2ZipNoAhead,
    Arm::Tie2ZipFreshAhead,
];

impl Arm {
    fn name(self) -> &'static str {
        match self {
            Arm::Control => "control",
            Arm::SpliceGeo => "splice_geo",
            Arm::NoAhead => "no_ahead",
            Arm::FreshAhead => "fresh_ahead",
            Arm::WordAhead => "word_ahead",
            Arm::PtrAhead => "ptr_ahead",
            Arm::TieV => "tie_v",
            Arm::FreshAheadTieV => "fresh_ahead_tie_v",
            Arm::PtrAheadTieV => "ptr_ahead_tie_v",
            Arm::Tie2Zip => "tie2_zip",
            Arm::Tie2ZipNoAhead => "tie2_zip_no_ahead",
            Arm::Tie2ZipFreshAhead => "tie2_zip_fresh_ahead",
        }
    }

    fn parse(s: &str) -> Self {
        ALL_ARMS
            .iter()
            .copied()
            .find(|a| a.name() == s)
            .unwrap_or_else(|| panic!("unknown arm {s}"))
    }

    fn run(self, kern: &mut ProbeKernel, budget: usize, out: &mut Vec<u8>) -> (u32, u32, usize) {
        match self {
            Arm::Control => kern.induce_cells_control(budget, out).unwrap(),
            Arm::SpliceGeo => kern.induce_cells_splice_geo(budget, out).unwrap(),
            Arm::NoAhead => kern.induce_cells_splice_geo_no_ahead(budget, out).unwrap(),
            Arm::FreshAhead => kern.induce_cells_splice_geo_fresh_ahead(budget, out).unwrap(),
            Arm::WordAhead => kern.induce_cells_splice_geo_word_ahead(budget, out).unwrap(),
            Arm::PtrAhead => kern.induce_cells_splice_geo_ptr_ahead(budget, out).unwrap(),
            Arm::TieV => kern.induce_cells_splice_geo_tie_v(budget, out).unwrap(),
            Arm::FreshAheadTieV => kern.induce_cells_splice_geo_fresh_ahead_tie_v(budget, out).unwrap(),
            Arm::PtrAheadTieV => kern.induce_cells_splice_geo_ptr_ahead_tie_v(budget, out).unwrap(),
            Arm::Tie2Zip => kern.induce_cells_splice_geo_tie2_zip(budget, out).unwrap(),
            Arm::Tie2ZipNoAhead => kern.induce_cells_splice_geo_tie2_zip_no_ahead(budget, out).unwrap(),
            Arm::Tie2ZipFreshAhead => kern.induce_cells_splice_geo_tie2_zip_fresh_ahead(budget, out).unwrap(),
        }
    }
}

#[repr(C)]
struct Timespec {
    tv_sec: i64,
    tv_nsec: i64,
}

#[cfg(target_os = "linux")]
extern "C" {
    fn clock_gettime(clk_id: i32, tp: *mut Timespec) -> i32;
}

#[cfg(target_os = "linux")]
fn thread_cpu_ns() -> u128 {
    const CLOCK_THREAD_CPUTIME_ID: i32 = 3;
    let mut ts = Timespec {
        tv_sec: 0,
        tv_nsec: 0,
    };
    // SAFETY: valid mutable pointer to `Timespec`; Linux `clock_gettime` writes tv_sec/tv_nsec.
    let rc = unsafe { clock_gettime(CLOCK_THREAD_CPUTIME_ID, &mut ts) };
    assert_eq!(rc, 0, "clock_gettime(CLOCK_THREAD_CPUTIME_ID) failed");
    (ts.tv_sec as u128) * 1_000_000_000 + (ts.tv_nsec as u128)
}

#[cfg(not(target_os = "linux"))]
fn thread_cpu_ns() -> u128 {
    0
}

fn fmt_site(name: &str, s: &PrefetchSiteStats) -> String {
    let pct = |x: u64| 100.0 * (x as f64) / (s.calls.max(1) as f64);
    format!(
        "{name:16} calls={:10} exact_k={:10} ({:5.2}%) within_2k={:10} ({:5.2}%) live_other={:10} ({:5.2}%) dead_or_pad={:10} ({:5.2}%)",
        s.calls,
        s.exact_k_match, pct(s.exact_k_match),
        s.within_2k_match, pct(s.within_2k_match),
        s.live_other, pct(s.live_other),
        s.dead_or_pad, pct(s.dead_or_pad),
    )
}

fn run_census(path: &Path, min_rows: usize, tsv_out: Option<&Path>) {
    let blocks = load_blocks(path, min_rows, false);
    let mut kern = ProbeKernel::default();
    let mut out = Vec::new();
    let mut agg = CensusStats::default();
    let mut total_rows = 0u64;
    let mut tsv = vec![
        "block\tn\tletters\tcells\tequal\tw1_ties\tfresh_ties\ttie2_hits\tlag1_top\tlag1_bot\tclose_next\tstrict_next\treuse_lag1\treuse_lag2\treuse_lag3\treuse_lag4\treuse_lag5p\ttop_f_calls\ttop_f_exact\ttop_f_dead\tbot_f_calls\tbot_f_exact\tbot_f_dead\tbot_p_calls\tbot_p_exact\tbot_p_dead\ttop_p_calls\ttop_p_exact\ttop_p_dead".to_string(),
    ];

    for b in &blocks {
        total_rows += b.n as u64;
        kern.slots(b.n, &b.recs, b.p, b.n, &mut out).unwrap();
        let st = kern.census_tie_and_prefetch(b.n, &mut out).unwrap();
        agg.add_assign(&st);
        tsv.push(format!(
            "{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}",
            b.idx, b.n, st.letters, st.cells, st.equal_cuts, st.width1_ties, st.fresh_ties,
            st.tie2_hits, st.fresh_tie_lag1_top, st.fresh_tie_lag1_bot,
            st.fresh_tie_next_close, st.fresh_tie_next_strict,
            st.streak_reuse_lag[0], st.streak_reuse_lag[1], st.streak_reuse_lag[2],
            st.streak_reuse_lag[3], st.streak_reuse_lag[4],
            st.top_fresh_far.calls, st.top_fresh_far.exact_k_match, st.top_fresh_far.dead_or_pad,
            st.bot_fresh_far.calls, st.bot_fresh_far.exact_k_match, st.bot_fresh_far.dead_or_pad,
            st.bot_phase_far.calls, st.bot_phase_far.exact_k_match, st.bot_phase_far.dead_or_pad,
            st.top_phase_far.calls, st.top_phase_far.exact_k_match, st.top_phase_far.dead_or_pad,
        ));
    }

    if let Some(p) = tsv_out {
        if let Some(parent) = p.parent() {
            std::fs::create_dir_all(parent).unwrap();
        }
        std::fs::write(p, tsv.join("\n") + "\n").unwrap();
    }

    let pct = |x: u64, d: u64| 100.0 * (x as f64) / (d.max(1) as f64);
    let tot_reuse: u64 = agg.streak_reuse_lag.iter().sum();
    println!("=== CENSUS: {} ({} blocks, min_rows={}) ===", path.display(), blocks.len(), min_rows);
    println!("rows={total_rows} letters={} cells={}", agg.letters, agg.cells);
    println!(
        "ties: total={} ({:.2}% of cells) | width1={} ({:.2}% of ties) | fresh={} ({:.2}% of ties) | phase_exit_top={} | phase_exit_bot={}",
        agg.equal_cuts, pct(agg.equal_cuts, agg.cells),
        agg.width1_ties, pct(agg.width1_ties, agg.equal_cuts),
        agg.fresh_ties, pct(agg.fresh_ties, agg.equal_cuts),
        agg.phase_exit_ties_top, agg.phase_exit_ties_bot,
    );
    println!(
        "tie2_zip from fresh: hits={} (covers {} ties = {:.2}% of all ties, {:.2}% of all cells) | lag1_top={} lag1_bot={} | next_close={} next_strict={}",
        agg.tie2_hits, agg.tie2_hits * 2,
        pct(agg.tie2_hits * 2, agg.equal_cuts),
        pct(agg.tie2_hits * 2, agg.cells),
        agg.fresh_tie_lag1_top, agg.fresh_tie_lag1_bot,
        agg.fresh_tie_next_close, agg.fresh_tie_next_strict,
    );
    println!(
        "tie streaks: {} (mean len {:.2}) | streak survivor reuse: total={} ({:.3}% of ties; top={} bot={}) | lag 1/2/3/4/5+: {}/{}/{}/{}/{}",
        agg.tie_streaks, agg.equal_cuts as f64 / agg.tie_streaks.max(1) as f64,
        tot_reuse, pct(tot_reuse, agg.equal_cuts),
        agg.streak_reuse_top, agg.streak_reuse_bot,
        agg.streak_reuse_lag[0], agg.streak_reuse_lag[1], agg.streak_reuse_lag[2],
        agg.streak_reuse_lag[3], agg.streak_reuse_lag[4],
    );
    println!("--- Linear-offset prefetch accuracy (FAR=12, NEAR=6) ---");
    println!("{}", fmt_site("top_fresh_far", &agg.top_fresh_far));
    println!("{}", fmt_site("bot_fresh_far", &agg.bot_fresh_far));
    println!("{}", fmt_site("bot_fresh_near", &agg.bot_fresh_near));
    println!("{}", fmt_site("bot_phase_far", &agg.bot_phase_far));
    println!("{}", fmt_site("bot_phase_near", &agg.bot_phase_near));
    println!("{}", fmt_site("top_phase_far", &agg.top_phase_far));
    let mut tot_far = PrefetchSiteStats::default();
    for s in [&agg.top_fresh_far, &agg.bot_fresh_far, &agg.bot_phase_far, &agg.top_phase_far] {
        tot_far.add_assign(s);
    }
    println!("{}", fmt_site("ALL_FAR_TOTAL", &tot_far));
}

fn run_verify(path: &Path, min_rows: usize) {
    let blocks = load_blocks(path, min_rows, true);
    let mut k0 = ProbeKernel::default();
    let mut k1 = ProbeKernel::default();
    let mut out0 = Vec::new();
    let mut out1 = Vec::new();
    let mut total_cells = 0u64;
    for b in &blocks {
        k0.slots(b.n, &b.recs, b.p, b.n, &mut out0).unwrap();
        let (w0, l0, c0) = k0.induce_cells_control(b.n, &mut out0).unwrap();
        let rules0 = k0.rule_bytes().to_vec();
        let arena0 = k0.arena_bytes().to_vec();
        k0.write_owned(w0, l0, b.n, &mut out0);
        assert_eq!(out0, b.expected, "control failed block {}", b.idx);

        for &arm in &ALL_ARMS[1..] {
            k1.slots(b.n, &b.recs, b.p, b.n, &mut out1).unwrap();
            let (w1, l1, c1) = arm.run(&mut k1, b.n, &mut out1);
            assert_eq!((w1, l1, c1), (w0, l0, c0), "{} header mismatch block {}", arm.name(), b.idx);
            assert_eq!(k1.rule_bytes(), rules0.as_slice(), "{} rules mismatch block {}", arm.name(), b.idx);
            assert_eq!(k1.arena_bytes(), arena0.as_slice(), "{} arena mismatch block {}", arm.name(), b.idx);
            k1.write_owned(w1, l1, b.n, &mut out1);
            assert_eq!(out1, b.expected, "{} bytes mismatch block {}", arm.name(), b.idx);
        }
        total_cells += c0 as u64;
    }
    println!(
        "VERIFY PASS: {} ({} blocks, {} cells): all {} arms 100% bit-exact rules+arena and byte-exact vs LF walk",
        path.display(),
        blocks.len(),
        total_cells,
        ALL_ARMS.len()
    );
}

fn time_arm(
    arm: Arm,
    blocks: &[Block],
    kern: &mut ProbeKernel,
    out: &mut Vec<u8>,
) -> (u128, u128, u64) {
    let mut wall_ns = 0u128;
    let mut cpu_ns = 0u128;
    let mut total_cells = 0u64;
    for b in blocks {
        kern.slots(b.n, &b.recs, b.p, b.n, out).unwrap();
        let c0 = thread_cpu_ns();
        let t0 = Instant::now();
        let (w, l, c) = arm.run(kern, b.n, out);
        wall_ns += t0.elapsed().as_nanos();
        cpu_ns += thread_cpu_ns() - c0;
        black_box((w, l, c));
        total_cells += c as u64;
    }
    (cpu_ns, wall_ns, total_cells)
}

fn run_bench(path: &Path, rounds: usize, min_rows: usize, tsv_out: Option<&Path>) {
    let blocks = load_blocks(path, min_rows, false);
    let mut kern = ProbeKernel::default();
    let mut out = Vec::new();
    for &arm in &ALL_ARMS {
        let _ = time_arm(arm, &blocks[..blocks.len().min(8)], &mut kern, &mut out);
    }

    let n_arms = ALL_ARMS.len();
    let mut cpu_times = vec![vec![0u128; rounds]; n_arms];
    let mut wall_times = vec![vec![0u128; rounds]; n_arms];
    let mut tsv_lines = vec![
        "round\torder\tarm\tcpu_ms\twall_ms\tcpu_vs_splice_geo\tcpu_vs_control\twall_vs_splice_geo".to_string(),
    ];

    for r in 0..rounds {
        let mut order: Vec<usize> = (0..n_arms).collect();
        order.rotate_left(r % n_arms);
        if r % 2 == 1 {
            order.reverse();
        }
        for &idx in &order {
            let (cns, wns, _) = time_arm(ALL_ARMS[idx], &blocks, &mut kern, &mut out);
            cpu_times[idx][r] = cns;
            wall_times[idx][r] = wns;
        }
        let base_geo_c = cpu_times[1][r] as f64;
        let base_ctrl_c = cpu_times[0][r] as f64;
        let base_geo_w = wall_times[1][r] as f64;
        let ord_str = if r % 2 == 0 { "fwd" } else { "rev" };
        for idx in 0..n_arms {
            let cms = cpu_times[idx][r] as f64 / 1e6;
            let wms = wall_times[idx][r] as f64 / 1e6;
            tsv_lines.push(format!(
                "{}\t{}\t{}\t{:.3}\t{:.3}\t{:.5}\t{:.5}\t{:.5}",
                r + 1,
                ord_str,
                ALL_ARMS[idx].name(),
                cms,
                wms,
                cpu_times[idx][r] as f64 / base_geo_c,
                cpu_times[idx][r] as f64 / base_ctrl_c,
                wall_times[idx][r] as f64 / base_geo_w,
            ));
        }
    }

    if let Some(p) = tsv_out {
        if let Some(parent) = p.parent() {
            std::fs::create_dir_all(parent).unwrap();
        }
        std::fs::write(p, tsv_lines.join("\n") + "\n").unwrap();
    }

    println!(
        "=== PAIRED CONTAINER BENCH (CLOCK_THREAD_CPUTIME_ID + wall): {} ({} blocks, {} rounds; 2-vCPU Xeon container, NOT i9) ===",
        path.display(),
        blocks.len(),
        rounds
    );
    println!(
        "{:<22} {:>9} {:>22} {:>24} {:>24} {:>6} {:>9}",
        "arm", "cpu_med", "[min, max] cpu_ms", "cpu vs splice_geo", "cpu vs control", "<geo", "wall_geo"
    );
    for idx in 0..n_arms {
        let mut ms_sorted: Vec<f64> = cpu_times[idx].iter().map(|&v| v as f64 / 1e6).collect();
        ms_sorted.sort_by(|a, b| a.total_cmp(b));
        let mut rg: Vec<f64> = (0..rounds)
            .map(|r| cpu_times[idx][r] as f64 / cpu_times[1][r] as f64)
            .collect();
        let faster_geo = rg.iter().filter(|&&x| x < 1.0).count();
        rg.sort_by(|a, b| a.total_cmp(b));
        let mut rc: Vec<f64> = (0..rounds)
            .map(|r| cpu_times[idx][r] as f64 / cpu_times[0][r] as f64)
            .collect();
        rc.sort_by(|a, b| a.total_cmp(b));
        let mut wg: Vec<f64> = (0..rounds)
            .map(|r| wall_times[idx][r] as f64 / wall_times[1][r] as f64)
            .collect();
        wg.sort_by(|a, b| a.total_cmp(b));
        let mid = rounds / 2;
        println!(
            "{:<22} {:>9.2} [{:>8.2}, {:>8.2}] {:>7.4}x [{:.4}, {:.4}] {:>7.4}x [{:.4}, {:.4}] {:>3}/{} {:>8.4}x",
            ALL_ARMS[idx].name(),
            ms_sorted[mid],
            ms_sorted[0],
            ms_sorted[rounds - 1],
            rg[mid],
            rg[0],
            rg[rounds - 1],
            rc[mid],
            rc[0],
            rc[rounds - 1],
            faster_geo,
            rounds,
            wg[mid],
        );
    }
}

fn run_callgrind_target(arm_name: &str, path: &Path, every: usize, min_rows: usize) {
    let arm = Arm::parse(arm_name);
    let blocks = load_blocks(path, min_rows, false);
    let mut kern = ProbeKernel::default();
    let mut out = Vec::new();
    let mut nblocks = 0usize;
    let mut total_cells = 0u64;
    for (i, b) in blocks.iter().enumerate() {
        if i % every != 0 {
            continue;
        }
        kern.slots(b.n, &b.recs, b.p, b.n, &mut out).unwrap();
        let (w, l, c) = arm.run(&mut kern, b.n, &mut out);
        black_box((w, l, c));
        nblocks += 1;
        total_cells += c as u64;
    }
    eprintln!(
        "callgrind-target arm={} blocks={} cells={}",
        arm.name(),
        nblocks,
        total_cells
    );
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.len() < 2 {
        eprintln!("usage: extract-wikidata | census | verify | bench | callgrind-target");
        std::process::exit(1);
    }
    match args[1].as_str() {
        "extract-wikidata" => {
            extract_wikidata(Path::new(&args[2]), Path::new(&args[3]));
        }
        "census" => {
            let min_rows: usize = args.get(3).map_or(65536, |s| s.parse().unwrap());
            let tsv = args.get(4).map(Path::new);
            run_census(Path::new(&args[2]), min_rows, tsv);
        }
        "verify" => {
            let min_rows: usize = args.get(3).map_or(1, |s| s.parse().unwrap());
            run_verify(Path::new(&args[2]), min_rows);
        }
        "bench" => {
            let rounds: usize = args.get(3).map_or(7, |s| s.parse().unwrap());
            let min_rows: usize = args.get(4).map_or(65536, |s| s.parse().unwrap());
            let tsv = args.get(5).map(Path::new);
            run_bench(Path::new(&args[2]), rounds, min_rows, tsv);
        }
        "callgrind-target" => {
            let every: usize = args.get(4).map_or(10, |s| s.parse().unwrap());
            let min_rows: usize = args.get(5).map_or(65536, |s| s.parse().unwrap());
            run_callgrind_target(&args[2], Path::new(&args[3]), every, min_rows);
        }
        other => {
            eprintln!("unknown subcommand {other}");
            std::process::exit(1);
        }
    }
}
