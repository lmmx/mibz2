use cells_phase_chain_splice::{column_to_recs, lf_walk_oracle, EagerCensus, LazyCensus, ProbeKernel};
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

fn run_census(path: &Path, min_rows: usize, tsv_out: Option<&Path>) {
    let blocks = load_blocks(path, min_rows, false);
    let mut kern = ProbeKernel::default();
    let mut out = Vec::new();
    let mut agg_e = EagerCensus::default();
    let mut agg_l = LazyCensus::default();
    let mut total_rows = 0u64;
    let mut total_recs = 0u64;
    let mut tsv_lines = Vec::new();
    tsv_lines.push(
        "block\tn\trecs\tletters\tcells\trules\tsmall\tequal\ttop_ph\tbot_ph\ttop_int\tbot_int\ttop_alias\tbot_alias\tmax_ph\tphys_inl\tval_inl\tphys_long\tlazy_top_slot\tlazy_top_stream\tlazy_top_s2s\tlazy_bot_slot\tlazy_bot_stream\tlazy_bot_s2s"
            .to_string(),
    );

    for b in &blocks {
        total_rows += b.n as u64;
        total_recs += b.recs.len() as u64;
        kern.slots(b.n, &b.recs, b.p, b.n, &mut out).unwrap();
        let e = kern.census_eager(b.n, &mut out).unwrap();
        kern.slots_lazy(b.n, &b.recs, b.p, b.n, &mut out).unwrap();
        let l = kern.census_lazy(b.n, &mut out).unwrap();
        assert_eq!(e.cells, l.cells, "block {} cells mismatch", b.idx);

        agg_e.letters += e.letters;
        agg_e.cells += e.cells;
        agg_e.rules += e.rules;
        agg_e.small_words += e.small_words;
        agg_e.equal_cuts += e.equal_cuts;
        agg_e.top_phases_ge2 += e.top_phases_ge2;
        agg_e.bot_phases_ge2 += e.bot_phases_ge2;
        agg_e.top_interior_cuts += e.top_interior_cuts;
        agg_e.bot_interior_cuts += e.bot_interior_cuts;
        agg_e.top_alias_breaks += e.top_alias_breaks;
        agg_e.bot_alias_breaks += e.bot_alias_breaks;
        agg_e.loser1_stale_top += e.loser1_stale_top;
        agg_e.loser1_stale_bot += e.loser1_stale_bot;
        agg_e.max_phase_len = agg_e.max_phase_len.max(e.max_phase_len);
        for i in 0..5 {
            agg_e.phase_hist[i] += e.phase_hist[i];
        }
        agg_e.phys_inline_hits += e.phys_inline_hits;
        agg_e.val_inline_hits += e.val_inline_hits;
        agg_e.phys_long_hits += e.phys_long_hits;
        agg_e.phys_inline_bytes_saved += e.phys_inline_bytes_saved;

        agg_l.cells += l.cells;
        agg_l.top_interior_total += l.top_interior_total;
        agg_l.top_interior_slot += l.top_interior_slot;
        agg_l.top_interior_stream += l.top_interior_stream;
        agg_l.top_interior_slot_to_slot += l.top_interior_slot_to_slot;
        agg_l.bot_interior_total += l.bot_interior_total;
        agg_l.bot_interior_slot += l.bot_interior_slot;
        agg_l.bot_interior_stream += l.bot_interior_stream;
        agg_l.bot_interior_slot_to_slot += l.bot_interior_slot_to_slot;
        agg_l.top_alias_breaks += l.top_alias_breaks;
        agg_l.bot_alias_breaks += l.bot_alias_breaks;

        tsv_lines.push(format!(
            "{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}",
            b.idx, b.n, b.recs.len(), e.letters, e.cells, e.rules, e.small_words, e.equal_cuts,
            e.top_phases_ge2, e.bot_phases_ge2, e.top_interior_cuts, e.bot_interior_cuts,
            e.top_alias_breaks, e.bot_alias_breaks, e.max_phase_len,
            e.phys_inline_hits, e.val_inline_hits, e.phys_long_hits,
            l.top_interior_slot, l.top_interior_stream, l.top_interior_slot_to_slot,
            l.bot_interior_slot, l.bot_interior_stream, l.bot_interior_slot_to_slot,
        ));
    }

    if let Some(p) = tsv_out {
        std::fs::write(p, tsv_lines.join("\n") + "\n").unwrap();
    }

    let tot_int = agg_e.top_interior_cuts + agg_e.bot_interior_cuts;
    let pct = |x: u64, d: u64| 100.0 * (x as f64) / (d.max(1) as f64);

    // Exact memory operation savings in eager `splice_geo`:
    // - Top-winner interior cut (i >= 2): eliminates wr32(ts+4), wr_other(ts), rd32(bb,bs),
    //   wr32(bb,fb), wr64(bb,bs), while adding one wr32(bb,fb_k,fb1) per phase >= 2.
    let bb_writes_eliminated_top = 2 * agg_e.top_interior_cuts - agg_e.top_phases_ge2;
    // - Bot-winner interior cut (i >= 2): eliminates rd_other(fa), wr32(bb,bs+4),
    //   rd32(base,ts), wr32(base,fa), wr32(base,ts), wr32(base,ts+4), wr_other(ts),
    //   while adding one wr32(base,fa_k,fa1) per phase >= 2.
    let bb_scatter_eliminated_bot = agg_e.bot_interior_cuts;
    let base_writes_eliminated =
        2 * agg_e.top_interior_cuts + 4 * agg_e.bot_interior_cuts - agg_e.bot_phases_ge2;
    let loads_eliminated = agg_e.top_interior_cuts + 2 * agg_e.bot_interior_cuts;

    println!("=== CENSUS: {} ({} blocks, min_rows={}) ===", path.display(), blocks.len(), min_rows);
    println!("rows={total_rows} recs={total_recs} letters={} cells={}", agg_e.letters, agg_e.cells);
    println!(
        "words: small={} ({:.2}%) rules={} ({:.2}%) equal_cuts={} ({:.2}%)",
        agg_e.small_words, pct(agg_e.small_words, agg_e.cells),
        agg_e.rules, pct(agg_e.rules, agg_e.cells),
        agg_e.equal_cuts, pct(agg_e.equal_cuts, agg_e.cells),
    );
    println!(
        "eager non-aliasing interior cuts: total={} ({:.2}% of cells) | top(ra>rb)={} ({:.2}%, phases={}) | bot(rb>ra)={} ({:.2}%, phases={})",
        tot_int, pct(tot_int, agg_e.cells),
        agg_e.top_interior_cuts, pct(agg_e.top_interior_cuts, agg_e.cells), agg_e.top_phases_ge2,
        agg_e.bot_interior_cuts, pct(agg_e.bot_interior_cuts, agg_e.cells), agg_e.bot_phases_ge2,
    );
    println!(
        "alias breaks: top(nb==bs0)={} bot(na==ts0)={} | loser1 stale transitions: top={} bot={} | max_phase_len={}",
        agg_e.top_alias_breaks, agg_e.bot_alias_breaks,
        agg_e.loser1_stale_top, agg_e.loser1_stale_bot, agg_e.max_phase_len,
    );
    println!(
        "phase length hist: k=1:{}  2..3:{}  4..7:{}  8..31:{}  >=32:{}",
        agg_e.phase_hist[0], agg_e.phase_hist[1], agg_e.phase_hist[2], agg_e.phase_hist[3], agg_e.phase_hist[4]
    );
    println!(
        "eliminated slot ops (eager splice_geo): bb_writes(top)={} bb_scatter_writes(bot)={} base_slot_writes={} slot_loads(prev+other)={}",
        bb_writes_eliminated_top, bb_scatter_eliminated_bot, base_writes_eliminated, loads_eliminated,
    );
    println!(
        "consecutive same-loser inside phases: phys_inline={} ({:.2}% of small, {} arena B) | val_inline={} ({:.2}% of small) | phys_long={} ({:.2}% of rules)",
        agg_e.phys_inline_hits, pct(agg_e.phys_inline_hits, agg_e.small_words), agg_e.phys_inline_bytes_saved,
        agg_e.val_inline_hits, pct(agg_e.val_inline_hits, agg_e.small_words),
        agg_e.phys_long_hits, pct(agg_e.phys_long_hits, agg_e.rules),
    );
    let lazy_tot = agg_l.top_interior_total + agg_l.bot_interior_total;
    let lazy_slot = agg_l.top_interior_slot + agg_l.bot_interior_slot;
    let lazy_s2s = agg_l.top_interior_slot_to_slot + agg_l.bot_interior_slot_to_slot;
    println!(
        "lazy interior cuts: total={} ({:.2}%) | slot-born={} ({:.2}% of cells; top={}, bot={}) | slot-to-slot={} ({:.2}% of cells; top={}, bot={}) | stream-born={} (top={}, bot={})",
        lazy_tot, pct(lazy_tot, agg_l.cells),
        lazy_slot, pct(lazy_slot, agg_l.cells), agg_l.top_interior_slot, agg_l.bot_interior_slot,
        lazy_s2s, pct(lazy_s2s, agg_l.cells), agg_l.top_interior_slot_to_slot, agg_l.bot_interior_slot_to_slot,
        agg_l.top_interior_stream + agg_l.bot_interior_stream, agg_l.top_interior_stream, agg_l.bot_interior_stream,
    );
}

fn run_verify(path: &Path, min_rows: usize) {
    let blocks = load_blocks(path, min_rows, true);
    let mut k_ctrl = ProbeKernel::default();
    let mut k_geo = ProbeKernel::default();
    let mut k_win = ProbeKernel::default();
    let mut k_lazy = ProbeKernel::default();
    let mut out0 = Vec::new();
    let mut out1 = Vec::new();
    let mut out2 = Vec::new();
    let mut out3 = Vec::new();
    let mut total_cells = 0u64;
    for b in &blocks {
        out0.clear();
        out0.extend(b.expected.iter().map(|x| !x));
        k_ctrl.slots(b.n, &b.recs, b.p, b.n, &mut out0).unwrap();
        let (w0, l0, c0) = k_ctrl.induce_cells_control(b.n, &mut out0).unwrap();
        let rules0 = k_ctrl.rule_bytes().to_vec();
        let arena0 = k_ctrl.arena_bytes().to_vec();
        k_ctrl.write_owned(w0, l0, b.n, &mut out0);
        assert_eq!(out0, b.expected, "control mismatch block {}", b.idx);

        out1.clear();
        out1.extend(b.expected.iter().map(|x| !x));
        k_geo.slots(b.n, &b.recs, b.p, b.n, &mut out1).unwrap();
        let (w1, l1, c1) = k_geo.induce_cells_splice_geo(b.n, &mut out1).unwrap();
        assert_eq!((w1, l1, c1), (w0, l0, c0), "splice_geo header mismatch block {}", b.idx);
        assert_eq!(k_geo.rule_bytes(), rules0.as_slice(), "splice_geo rules mismatch block {}", b.idx);
        assert_eq!(k_geo.arena_bytes(), arena0.as_slice(), "splice_geo arena mismatch block {}", b.idx);
        k_geo.write_owned(w1, l1, b.n, &mut out1);
        assert_eq!(out1, b.expected, "splice_geo bytes mismatch block {}", b.idx);

        out2.clear();
        out2.extend(b.expected.iter().map(|x| !x));
        k_win.slots(b.n, &b.recs, b.p, b.n, &mut out2).unwrap();
        let (w2, l2, c2) = k_win.induce_cells_splice_winreg(b.n, &mut out2).unwrap();
        assert_eq!((l2, c2), (l0, c0), "splice_winreg len/cells mismatch block {}", b.idx);
        k_win.write_owned(w2, l2, b.n, &mut out2);
        assert_eq!(out2, b.expected, "splice_winreg bytes mismatch block {}", b.idx);

        out3.clear();
        out3.extend(b.expected.iter().map(|x| !x));
        k_lazy.slots_lazy(b.n, &b.recs, b.p, b.n, &mut out3).unwrap();
        let (w3, l3, c3) = k_lazy.induce_lazy_control(b.n, &mut out3).unwrap();
        let rules3 = k_lazy.rule_bytes().to_vec();
        let arena3 = k_lazy.arena_bytes().to_vec();
        assert_eq!((l3, c3), (l0, c0), "lazy_control len/cells mismatch block {}", b.idx);
        k_lazy.write_owned(w3, l3, b.n, &mut out3);
        assert_eq!(out3, b.expected, "lazy_control bytes mismatch block {}", b.idx);

        out3.clear();
        out3.extend(b.expected.iter().map(|x| !x));
        k_lazy.slots_lazy(b.n, &b.recs, b.p, b.n, &mut out3).unwrap();
        let (w4, l4, c4) = k_lazy.induce_lazy_splice(b.n, &mut out3).unwrap();
        assert_eq!((w4, l4, c4), (w3, l3, c3), "lazy_splice header mismatch block {}", b.idx);
        assert_eq!(k_lazy.rule_bytes(), rules3.as_slice(), "lazy_splice rules mismatch block {}", b.idx);
        assert_eq!(k_lazy.arena_bytes(), arena3.as_slice(), "lazy_splice arena mismatch block {}", b.idx);
        k_lazy.write_owned(w4, l4, b.n, &mut out3);
        assert_eq!(out3, b.expected, "lazy_splice bytes mismatch block {}", b.idx);

        total_cells += c0 as u64;
    }
    println!(
        "VERIFY PASS: {} ({} blocks, {} cells): control, splice_geo (bit-exact rules+arena), splice_winreg, lazy_control, lazy_splice (bit-exact rules+arena) all 100% byte-exact vs LF walk",
        path.display(),
        blocks.len(),
        total_cells
    );
}

#[derive(Clone, Copy)]
enum Arm {
    Control,
    SpliceGeo,
    SpliceWinReg,
    LazyControl,
    LazySplice,
}

impl Arm {
    fn name(self) -> &'static str {
        match self {
            Arm::Control => "control",
            Arm::SpliceGeo => "splice_geo",
            Arm::SpliceWinReg => "splice_winreg",
            Arm::LazyControl => "lazy_control",
            Arm::LazySplice => "lazy_splice",
        }
    }
}

fn time_arm(arm: Arm, blocks: &[Block], kern: &mut ProbeKernel, out: &mut Vec<u8>) -> (u128, u128, u64) {
    let mut slots_ns = 0u128;
    let mut induce_ns = 0u128;
    let mut fold = 0u64;
    for b in blocks {
        let t0 = Instant::now();
        match arm {
            Arm::LazyControl | Arm::LazySplice => kern.slots_lazy(b.n, &b.recs, b.p, b.n, out).unwrap(),
            _ => kern.slots(b.n, &b.recs, b.p, b.n, out).unwrap(),
        }
        let t1 = Instant::now();
        let (w, l, c) = match arm {
            Arm::Control => black_box(kern.induce_cells_control(b.n, out).unwrap()),
            Arm::SpliceGeo => black_box(kern.induce_cells_splice_geo(b.n, out).unwrap()),
            Arm::SpliceWinReg => black_box(kern.induce_cells_splice_winreg(b.n, out).unwrap()),
            Arm::LazyControl => black_box(kern.induce_lazy_control(b.n, out).unwrap()),
            Arm::LazySplice => black_box(kern.induce_lazy_splice(b.n, out).unwrap()),
        };
        let t2 = Instant::now();
        slots_ns += (t1 - t0).as_nanos();
        induce_ns += (t2 - t1).as_nanos();
        fold = fold
            .wrapping_mul(31)
            .wrapping_add(((w as u64) << 32) ^ (l as u64) ^ (c as u64));
    }
    (slots_ns, induce_ns, fold)
}

fn run_bench(path: &Path, min_rows: usize, rounds: usize) {
    let blocks = load_blocks(path, min_rows, false);
    let mut kern = ProbeKernel::default();
    let mut out = Vec::new();
    // Warmup
    let _ = time_arm(Arm::Control, &blocks, &mut kern, &mut out);
    let _ = time_arm(Arm::SpliceGeo, &blocks, &mut kern, &mut out);
    let _ = time_arm(Arm::SpliceWinReg, &blocks, &mut kern, &mut out);
    let _ = time_arm(Arm::LazyControl, &blocks, &mut kern, &mut out);
    let _ = time_arm(Arm::LazySplice, &blocks, &mut kern, &mut out);

    let arms = [
        Arm::Control,
        Arm::SpliceGeo,
        Arm::SpliceWinReg,
        Arm::LazyControl,
        Arm::LazySplice,
    ];
    let mut results: [Vec<f64>; 5] = Default::default();
    let mut ratios_geo = Vec::new();
    let mut ratios_win = Vec::new();
    let mut ratios_lazy = Vec::new();

    println!(
        "=== CONTAINER PAIRED BENCH: {} ({} blocks, {} rounds; NOT workstation i9) ===",
        path.display(),
        blocks.len(),
        rounds
    );
    for r in 0..rounds {
        let mut order: Vec<usize> = (0..5).collect();
        order.rotate_left(r % 5);
        if r % 2 == 1 {
            order.reverse();
        }
        let mut round_ms = [0.0f64; 5];
        let mut folds = [0u64; 5];
        for &idx in &order {
            let (_s_ns, i_ns, fold) = time_arm(arms[idx], &blocks, &mut kern, &mut out);
            round_ms[idx] = i_ns as f64 / 1e6;
            folds[idx] = fold;
        }
        assert_eq!(folds[0], folds[1], "control vs splice_geo fold mismatch");
        assert_eq!(folds[3], folds[4], "lazy_control vs lazy_splice fold mismatch");
        for idx in 0..5 {
            results[idx].push(round_ms[idx]);
        }
        let rg = round_ms[1] / round_ms[0];
        let rw = round_ms[2] / round_ms[0];
        let rl = round_ms[4] / round_ms[3];
        ratios_geo.push(rg);
        ratios_win.push(rw);
        ratios_lazy.push(rl);
        println!(
            "round {:>2}: ctrl={:6.2}ms  geo={:6.2}ms({:.4}x)  win={:6.2}ms({:.4}x) | lazy_ctrl={:6.2}ms  lazy_sp={:6.2}ms({:.4}x)",
            r + 1, round_ms[0], round_ms[1], rg, round_ms[2], rw, round_ms[3], round_ms[4], rl
        );
    }

    let stats = |v: &mut Vec<f64>| -> (f64, f64, f64) {
        v.sort_by(|a, b| a.total_cmp(b));
        let med = v[v.len() / 2];
        (med, v[0], v[v.len() - 1])
    };
    let (m0, lo0, hi0) = stats(&mut results[0]);
    let (m1, lo1, hi1) = stats(&mut results[1]);
    let (m2, lo2, hi2) = stats(&mut results[2]);
    let (m3, lo3, hi3) = stats(&mut results[3]);
    let (m4, lo4, hi4) = stats(&mut results[4]);
    let (mg, log, hig) = stats(&mut ratios_geo);
    let (mw, low, hiw) = stats(&mut ratios_win);
    let (ml, lol, hil) = stats(&mut ratios_lazy);
    println!("--- summary (induce_ns median [min, max]) ---");
    println!("control:       {m0:7.2} ms [{lo0:.2}, {hi0:.2}] (max/min {:.4}x)", hi0 / lo0);
    println!("splice_geo:    {m1:7.2} ms [{lo1:.2}, {hi1:.2}] | paired ratio median={mg:.4}x [{log:.4}, {hig:.4}]");
    println!("splice_winreg: {m2:7.2} ms [{lo2:.2}, {hi2:.2}] | paired ratio median={mw:.4}x [{low:.4}, {hiw:.4}]");
    println!("lazy_control:  {m3:7.2} ms [{lo3:.2}, {hi3:.2}] (max/min {:.4}x)", hi3 / lo3);
    println!("lazy_splice:   {m4:7.2} ms [{lo4:.2}, {hi4:.2}] | paired ratio median={ml:.4}x [{lol:.4}, {hil:.4}]");
}

fn run_callgrind_target(arm_name: &str, path: &Path, every: usize, min_rows: usize) {
    let all = load_blocks(path, min_rows, false);
    let blocks: Vec<&Block> = all.iter().enumerate().filter(|(i, _)| i % every == 0).map(|(_, b)| b).collect();
    let arm = match arm_name {
        "control" => Arm::Control,
        "splice_geo" => Arm::SpliceGeo,
        "splice_winreg" => Arm::SpliceWinReg,
        "lazy_control" => Arm::LazyControl,
        "lazy_splice" => Arm::LazySplice,
        other => panic!("unknown arm {other}"),
    };
    let mut kern = ProbeKernel::default();
    let mut out = Vec::new();
    let mut fold = 0u64;
    let mut cells = 0u64;
    for b in &blocks {
        match arm {
            Arm::LazyControl | Arm::LazySplice => kern.slots_lazy(b.n, &b.recs, b.p, b.n, &mut out).unwrap(),
            _ => kern.slots(b.n, &b.recs, b.p, b.n, &mut out).unwrap(),
        }
        let (w, l, c) = match arm {
            Arm::Control => black_box(kern.induce_cells_control(b.n, &mut out).unwrap()),
            Arm::SpliceGeo => black_box(kern.induce_cells_splice_geo(b.n, &mut out).unwrap()),
            Arm::SpliceWinReg => black_box(kern.induce_cells_splice_winreg(b.n, &mut out).unwrap()),
            Arm::LazyControl => black_box(kern.induce_lazy_control(b.n, &mut out).unwrap()),
            Arm::LazySplice => black_box(kern.induce_lazy_splice(b.n, &mut out).unwrap()),
        };
        cells += c as u64;
        fold = fold.wrapping_mul(31).wrapping_add(((w as u64) << 32) ^ (l as u64));
    }
    println!("arm={} blocks={} cells={} fold={}", arm.name(), blocks.len(), cells, fold);
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.len() < 2 {
        eprintln!("usage: cells-phase-chain-splice <extract-wikidata|census|verify|bench|callgrind-target> ...");
        std::process::exit(2);
    }
    match args[1].as_str() {
        "extract-wikidata" => {
            extract_wikidata(Path::new(&args[2]), Path::new(&args[3]));
        }
        "census" => {
            let min_rows: usize = args.get(3).map(|s| s.parse().unwrap()).unwrap_or(1);
            let tsv = args.get(4).map(|s| Path::new(s.as_str()));
            run_census(Path::new(&args[2]), min_rows, tsv);
        }
        "verify" => {
            let min_rows: usize = args.get(3).map(|s| s.parse().unwrap()).unwrap_or(1);
            run_verify(Path::new(&args[2]), min_rows);
        }
        "bench" => {
            let rounds: usize = args.get(3).map(|s| s.parse().unwrap()).unwrap_or(7);
            let min_rows: usize = args.get(4).map(|s| s.parse().unwrap()).unwrap_or(65536);
            run_bench(Path::new(&args[2]), min_rows, rounds);
        }
        "callgrind-target" => {
            let arm = &args[2];
            let path = Path::new(&args[3]);
            let every: usize = args.get(4).map(|s| s.parse().unwrap()).unwrap_or(10);
            let min_rows: usize = args.get(5).map(|s| s.parse().unwrap()).unwrap_or(65536);
            run_callgrind_target(arm, path, every, min_rows);
        }
        other => {
            eprintln!("unknown subcommand {other}");
            std::process::exit(2);
        }
    }
}
