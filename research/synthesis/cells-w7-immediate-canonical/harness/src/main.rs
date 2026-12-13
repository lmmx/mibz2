mod census;
mod kernels;

use std::fs::File;
use std::io::{BufWriter, Write};
use std::path::{Path, PathBuf};
use std::time::Instant;

use mibz2::bits::Bits;
use mibz2::block::{read_item, Item, BLOCK_MAGIC};
use mibz2::bwt::{Cells, InverseBwt, LazyCells, Plain};
use mibz2::runs::{front, Runs};
use mibz2::Kernels;

use crate::census::{run_block_census, BlockCensus};
use crate::kernels::{Kernel, Refusal};

struct LoadedBlock {
    idx: usize,
    window: String,
    recs: Vec<u16>,
    n: usize,
    p: u32,
}

fn load_wikidata_blocks(windows_dir: &Path) -> Vec<LoadedBlock> {
    let mut entries: Vec<PathBuf> = std::fs::read_dir(windows_dir)
        .unwrap_or_else(|e| panic!("read_dir {}: {e}", windows_dir.display()))
        .filter_map(|e| e.ok().map(|x| x.path()))
        .filter(|p| p.extension().and_then(|s| s.to_str()) == Some("bin"))
        .collect();
    entries.sort();

    let mut out = Vec::new();
    let mut runs = Runs::default();
    let k = Kernels::detect();

    for path in entries {
        let data = std::fs::read(&path).unwrap();
        let name = path
            .file_stem()
            .unwrap()
            .to_string_lossy()
            .to_string();
        let first = (0..data.len() as u64 * 8 - 48).find(|&b| {
            let mut br = Bits::at(&data, b);
            ((br.bits(24) as u64) << 24 | br.bits(24) as u64) == BLOCK_MAGIC
        });
        let Some(mut bit) = first else { continue };
        let mut level = 9u32;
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
                    let n = front(&b, &mut runs, k).expect("runs::front failed");
                    out.push(LoadedBlock {
                        idx: out.len(),
                        window: name.clone(),
                        recs: runs.records().to_vec(),
                        n,
                        p: b.orig_ptr,
                    });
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
                Err((err, _)) => panic!("{name}: block parse error at bit {bit}: {err}"),
            }
        }
    }
    out
}

fn column_to_recs(ll: &[u8]) -> Vec<u16> {
    let mut recs = Vec::new();
    let mut i = 0;
    while i < ll.len() {
        let c = ll[i];
        let mut j = i + 1;
        while j < ll.len() && ll[j] == c {
            j += 1;
        }
        let mut left = j - i;
        while left > 0 {
            let take = left.min(127);
            recs.push(((c as u16) << 8) | take as u16);
            left -= take;
        }
        i = j;
    }
    recs
}

fn plain_oracle(ll: &[u8], p: u32) -> Vec<u8> {
    let mut counts = [0u32; 256];
    for &c in ll {
        counts[c as usize] += 1;
    }
    let mut out = Vec::new();
    Plain::default().invert(ll, &counts, p, &mut out);
    out
}

fn run_verify(windows_dir: Option<&Path>) {
    let mut k_eb = Kernel::default();
    let mut k_ew7 = Kernel::default();
    let mut k_ew7p = Kernel::default();
    let mut k_ew7g = Kernel::default();
    let mut k_ew7v2 = Kernel::default();
    let mut k_ew7na = Kernel::default();
    let mut k_ew7nai = Kernel::default();
    let mut k_lb = Kernel::default();
    let mut k_lw7 = Kernel::default();
    let mut k_lw7p = Kernel::default();
    let mut k_lw7v2 = Kernel::default();
    let mut k_lw7na = Kernel::default();
    let mut k_lw7nai = Kernel::default();

    let mut total_cases = 0usize;
    let mut short_period_cases = 0usize;

    let mut check_col = |ll: &[u8]| {
        let recs = column_to_recs(ll);
        let n = ll.len();
        for p in 0..n as u32 {
            let want = plain_oracle(ll, p);
            let inv: Vec<u8> = want.iter().map(|b| !b).collect();

            let mut out = inv.clone();
            let sb = k_eb.run_eager_base(&recs, n, p, true, &mut out).unwrap();
            assert_eq!(out, want, "eager_base mismatch ll={ll:?} p={p}");
            if sb.period < n {
                short_period_cases += 1;
            }

            out.clone_from(&inv);
            let s1 = k_ew7.run_eager_w7::<false, false>(&recs, n, p, true, &mut out).unwrap();
            assert_eq!(out, want, "eager_w7 mismatch ll={ll:?} p={p}");
            assert_eq!(s1.cells, sb.cells);
            assert_eq!(s1.rules, sb.rules);

            out.clone_from(&inv);
            let s2 = k_ew7p.run_eager_w7::<true, false>(&recs, n, p, true, &mut out).unwrap();
            assert_eq!(out, want, "eager_w7_prev mismatch ll={ll:?} p={p}");
            assert_eq!(s2.cells, sb.cells);
            assert_eq!(s2.rules, sb.rules);

            out.clone_from(&inv);
            let s3 = k_ew7g.run_eager_w7::<false, true>(&recs, n, p, true, &mut out).unwrap();
            assert_eq!(out, want, "eager_w7_guard mismatch ll={ll:?} p={p}");
            assert_eq!(s3.cells, sb.cells);

            out.clone_from(&inv);
            let sv2 = k_ew7v2.run_eager_w7_v2(&recs, n, p, true, &mut out).unwrap();
            assert_eq!(out, want, "eager_w7_v2 mismatch ll={ll:?} p={p}");
            assert_eq!(sv2.cells, sb.cells);
            assert_eq!(sv2.rules, sb.rules);

            out.clone_from(&inv);
            let sna = k_ew7na.run_eager_w7_noarena(&recs, n, p, true, &mut out).unwrap();
            assert_eq!(out, want, "eager_w7_noarena mismatch ll={ll:?} p={p}");
            assert_eq!(sna.cells, sb.cells);

            out.clone_from(&inv);
            let snai = k_ew7nai.run_eager_w7_noarena_inl(&recs, n, p, true, &mut out).unwrap();
            assert_eq!(out, want, "eager_w7_noarena_inl mismatch ll={ll:?} p={p}");
            assert_eq!(snai.cells, sb.cells);

            out.clone_from(&inv);
            let s4 = k_lb.run_lazy_base(&recs, n, p, true, &mut out).unwrap();
            assert_eq!(out, want, "lazy_base mismatch ll={ll:?} p={p}");
            assert_eq!(s4.cells, sb.cells);

            out.clone_from(&inv);
            let s5 = k_lw7.run_lazy_w7::<false>(&recs, n, p, true, &mut out).unwrap();
            assert_eq!(out, want, "lazy_w7 mismatch ll={ll:?} p={p}");
            assert_eq!(s5.cells, sb.cells);
            assert_eq!(s5.rules, sb.rules);

            out.clone_from(&inv);
            let s6 = k_lw7p.run_lazy_w7::<true>(&recs, n, p, true, &mut out).unwrap();
            assert_eq!(out, want, "lazy_w7_prev mismatch ll={ll:?} p={p}");
            assert_eq!(s6.cells, sb.cells);
            assert_eq!(s6.rules, sb.rules);

            out.clone_from(&inv);
            let slv2 = k_lw7v2.run_lazy_w7_v2(&recs, n, p, true, &mut out).unwrap();
            assert_eq!(out, want, "lazy_w7_v2 mismatch ll={ll:?} p={p}");
            assert_eq!(slv2.cells, sb.cells);
            assert_eq!(slv2.rules, sb.rules);

            out.clone_from(&inv);
            let slna = k_lw7na.run_lazy_w7_noarena(&recs, n, p, true, &mut out).unwrap();
            assert_eq!(out, want, "lazy_w7_noarena mismatch ll={ll:?} p={p}");
            assert_eq!(slna.cells, sb.cells);

            out.clone_from(&inv);
            let slnai = k_lw7nai.run_lazy_w7_noarena_inl(&recs, n, p, true, &mut out).unwrap();
            assert_eq!(out, want, "lazy_w7_noarena_inl mismatch ll={ll:?} p={p}");
            assert_eq!(slnai.cells, sb.cells);

            total_cases += 1;
        }
    };

    // Exhaustive binary columns n = 1..=10
    for n in 1..=10usize {
        let mut col = vec![0u8; n];
        for mask in 0..(1usize << n) {
            for (i, slot) in col.iter_mut().enumerate() {
                *slot = if (mask >> i) & 1 != 0 { b'b' } else { b'a' };
            }
            check_col(&col);
        }
    }
    // Exhaustive ternary columns n = 1..=7
    for n in 1..=7usize {
        let total = 3usize.pow(n as u32);
        let mut col = vec![0u8; n];
        for mut idx in 0..total {
            for slot in &mut col {
                *slot = b'a' + (idx % 3) as u8;
                idx /= 3;
            }
            check_col(&col);
        }
    }
    println!(
        "Exhaustive small BWT verification PASSED: {} (L, p) cases ({} short-period) x 13 arms = {} checks, 0 mismatches.",
        total_cases,
        short_period_cases,
        total_cases * 13
    );

    if let Some(wdir) = windows_dir {
        let blocks = load_wikidata_blocks(wdir);
        println!("Loaded {} real Wikidata blocks for full parity check...", blocks.len());
        let mut eager_adm = 0usize;
        let mut lazy_adm = 0usize;
        let mut shipped_cells = Cells::default();
        let mut shipped_lazy = LazyCells::default();
        let mut out_ship = Vec::new();
        let mut out_a = Vec::new();
        let mut out_b = Vec::new();
        let mut runs_tmp = Runs::default();
        let _ = &mut runs_tmp;
        let _ = &mut shipped_cells;
        let _ = &mut shipped_lazy;

        for blk in &blocks {
            let sb = k_eb.run_eager_base(&blk.recs, blk.n, blk.p, true, &mut out_ship).unwrap();
            let check_arm = |name: &str, res: Result<crate::kernels::RunStats, Refusal>, got: &[u8], same_rules: bool| {
                let st = res.unwrap_or_else(|e| panic!("blk {} {name} failed: {e:?}", blk.idx));
                assert_eq!(got, out_ship.as_slice(), "blk {} {name} byte mismatch!", blk.idx);
                assert_eq!(st.cells, sb.cells, "blk {} {name} cells mismatch!", blk.idx);
                if same_rules {
                    assert_eq!(st.rules, sb.rules, "blk {} {name} rules mismatch!", blk.idx);
                }
            };
            let r = k_ew7.run_eager_w7::<false, false>(&blk.recs, blk.n, blk.p, true, &mut out_a);
            check_arm("eager_w7", r, &out_a, true);
            let r = k_ew7p.run_eager_w7::<true, false>(&blk.recs, blk.n, blk.p, true, &mut out_a);
            check_arm("eager_w7_prev", r, &out_a, true);
            let r = k_ew7g.run_eager_w7::<false, true>(&blk.recs, blk.n, blk.p, true, &mut out_a);
            check_arm("eager_w7_guard", r, &out_a, true);
            let r = k_ew7v2.run_eager_w7_v2(&blk.recs, blk.n, blk.p, true, &mut out_a);
            check_arm("eager_w7_v2", r, &out_a, true);
            let r = k_ew7na.run_eager_w7_noarena(&blk.recs, blk.n, blk.p, true, &mut out_a);
            check_arm("eager_w7_noarena", r, &out_a, false);
            let r = k_ew7nai.run_eager_w7_noarena_inl(&blk.recs, blk.n, blk.p, true, &mut out_a);
            check_arm("eager_w7_noarena_inl", r, &out_a, false);
            let r = k_lb.run_lazy_base(&blk.recs, blk.n, blk.p, true, &mut out_a);
            check_arm("lazy_base", r, &out_a, true);
            let r = k_lw7.run_lazy_w7::<false>(&blk.recs, blk.n, blk.p, true, &mut out_a);
            check_arm("lazy_w7", r, &out_a, true);
            let r = k_lw7p.run_lazy_w7::<true>(&blk.recs, blk.n, blk.p, true, &mut out_a);
            check_arm("lazy_w7_prev", r, &out_a, true);
            let r = k_lw7v2.run_lazy_w7_v2(&blk.recs, blk.n, blk.p, true, &mut out_a);
            check_arm("lazy_w7_v2", r, &out_a, true);
            let r = k_lw7na.run_lazy_w7_noarena(&blk.recs, blk.n, blk.p, true, &mut out_a);
            check_arm("lazy_w7_noarena", r, &out_a, false);
            let r = k_lw7nai.run_lazy_w7_noarena_inl(&blk.recs, blk.n, blk.p, true, &mut out_a);
            check_arm("lazy_w7_noarena_inl", r, &out_a, false);

            let eb_unf = k_eb.run_eager_base(&blk.recs, blk.n, blk.p, false, &mut out_a);
            let ew7_unf = k_ew7nai.run_eager_w7_noarena_inl(&blk.recs, blk.n, blk.p, false, &mut out_b);
            assert_eq!(eb_unf.is_ok(), ew7_unf.is_ok(), "blk {} eager admission mismatch", blk.idx);
            if eb_unf.is_ok() {
                assert_eq!(out_a, out_b);
                assert_eq!(out_a, out_ship);
                eager_adm += 1;
            }
            let lb_unf = k_lb.run_lazy_base(&blk.recs, blk.n, blk.p, false, &mut out_a);
            let lw7_unf = k_lw7nai.run_lazy_w7_noarena_inl(&blk.recs, blk.n, blk.p, false, &mut out_b);
            assert_eq!(lb_unf.is_ok(), lw7_unf.is_ok(), "blk {} lazy admission mismatch", blk.idx);
            if lb_unf.is_ok() {
                assert_eq!(out_a, out_b);
                assert_eq!(out_a, out_ship);
                lazy_adm += 1;
            }
        }
        println!(
            "Wikidata parity PASSED: {}/{} forced exact across all 13 arms (eager admitted: {}, lazy admitted: {}).",
            blocks.len(),
            blocks.len(),
            eager_adm,
            lazy_adm
        );
    }
}

fn print_census_summary(label: &str, count: usize, s: &BlockCensus) {
    let pct = |num: u64, den: u64| -> f64 {
        if den == 0 { 0.0 } else { 100.0 * num as f64 / den as f64 }
    };
    let w7p_arena_writes = s.w7_arena_writes - s.w7_prev_8_16_hits;
    let w7p_arena_loads = s.w7_arena_loads - s.w7_prev_8_16_loads_saved;
    let w7p_arena_bytes = s.w7_arena_bytes - s.w7_prev_8_16_bytes_saved;
    let phys_prev_writes = s.base_arena_writes - s.phys_prev_short_hits;
    let phys_prev_bytes = s.base_arena_bytes - s.phys_prev_short_bytes;

    println!("\n=== CENSUS SUMMARY: {} ({} blocks, {} rows, {} letters) ===", label, count, s.n, s.letters);
    println!("  Total cuts:                {:>12} (100.00%)", s.cuts_total);
    println!("    <=7 B unmarked (W7 imm): {:>12} ({:6.2}%)", s.cuts_le7, pct(s.cuts_le7, s.cuts_total));
    println!("    8..=16 B unmarked:       {:>12} ({:6.2}%)  [both<=7: {}, one<=7: {}, both8..16: {}]",
        s.cuts_8_16, pct(s.cuts_8_16, s.cuts_total), s.c8_16_both_le7, s.c8_16_one_le7, s.c8_16_both_arena);
    println!("    >16 B unmarked (rules):  {:>12} ({:6.2}%)", s.cuts_gt16_unmarked, pct(s.cuts_gt16_unmarked, s.cuts_total));
    println!("    MARKed (rules):          {:>12} ({:6.2}%)", s.cuts_marked, pct(s.cuts_marked, s.cuts_total));

    println!("  --- Induction arena writes (copy16 pairs / arena bumps) ---");
    println!("    Shipped W16 baseline:    {:>12} (100.00%)", s.base_arena_writes);
    println!("    Shipped + phys_prev:     {:>12} ({:6.2}%, saved {:6.2}%)",
        phys_prev_writes, pct(phys_prev_writes, s.base_arena_writes), pct(s.phys_prev_short_hits, s.base_arena_writes));
    println!("    W7 immediate alone:      {:>12} ({:6.2}%, saved {:6.2}%)",
        s.w7_arena_writes, pct(s.w7_arena_writes, s.base_arena_writes), pct(s.base_arena_writes - s.w7_arena_writes, s.base_arena_writes));
    println!("    W7 + step-before 8..16:  {:>12} ({:6.2}%, saved {:6.2}%; extra {} hits = {:.2}% of 8..16)",
        w7p_arena_writes, pct(w7p_arena_writes, s.base_arena_writes), pct(s.base_arena_writes - w7p_arena_writes, s.base_arena_writes),
        s.w7_prev_8_16_hits, pct(s.w7_prev_8_16_hits, s.cuts_8_16));
    println!("    Oracle canon 8..16 only: {:>12} ({:6.2}%, saved {:6.2}%)",
        s.oracle_canon_8_16_writes, pct(s.oracle_canon_8_16_writes, s.base_arena_writes), pct(s.base_arena_writes - s.oracle_canon_8_16_writes, s.base_arena_writes));

    println!("  --- Induction arena source loads (copy16 reads from arena) ---");
    println!("    Shipped W16 baseline:    {:>12} (100.00%)", s.base_arena_loads);
    println!("    W7 immediate alone:      {:>12} ({:6.2}%, eliminated {:6.2}%)",
        s.w7_arena_loads, pct(s.w7_arena_loads, s.base_arena_loads), pct(s.base_arena_loads - s.w7_arena_loads, s.base_arena_loads));
    println!("    W7 + step-before 8..16:  {:>12} ({:6.2}%, eliminated {:6.2}%)",
        w7p_arena_loads, pct(w7p_arena_loads, s.base_arena_loads), pct(s.base_arena_loads - w7p_arena_loads, s.base_arena_loads));

    println!("  --- Induction arena bytes written (and mean KiB/block) ---");
    let kb = |b: u64| b as f64 / (count.max(1) as f64 * 1024.0);
    println!("    Shipped W16 baseline:    {:>12} B ({:6.1} KiB/blk, 100.00%)", s.base_arena_bytes, kb(s.base_arena_bytes));
    println!("    Shipped + phys_prev:     {:>12} B ({:6.1} KiB/blk, {:6.2}%)", phys_prev_bytes, kb(phys_prev_bytes), pct(phys_prev_bytes, s.base_arena_bytes));
    println!("    W7 immediate alone:      {:>12} B ({:6.1} KiB/blk, {:6.2}%, saved {:6.2}%)",
        s.w7_arena_bytes, kb(s.w7_arena_bytes), pct(s.w7_arena_bytes, s.base_arena_bytes), pct(s.base_arena_bytes - s.w7_arena_bytes, s.base_arena_bytes));
    println!("    W7 + step-before 8..16:  {:>12} B ({:6.1} KiB/blk, {:6.2}%, saved {:6.2}%)",
        w7p_arena_bytes, kb(w7p_arena_bytes), pct(w7p_arena_bytes, s.base_arena_bytes), pct(s.base_arena_bytes - w7p_arena_bytes, s.base_arena_bytes));
    println!("    Oracle canon 8..16 only: {:>12} B ({:6.1} KiB/blk, {:6.2}%)",
        s.oracle_canon_8_16_bytes, kb(s.oracle_canon_8_16_bytes), pct(s.oracle_canon_8_16_bytes, s.base_arena_bytes));

    println!("  --- Writer (`write_owned`) short-word arena reads ---");
    println!("    Total short children:    {:>12} (100.00%)", s.writer_short_children_total);
    println!("    <=7 B (0 arena loads!):  {:>12} ({:6.2}%)", s.writer_short_children_le7, pct(s.writer_short_children_le7, s.writer_short_children_total));
    println!("    8..=16 B (arena load):   {:>12} ({:6.2}%)", s.writer_short_children_8_16, pct(s.writer_short_children_8_16, s.writer_short_children_total));
    println!("    MARKed 1-byte:           {:>12} ({:6.2}%)", s.writer_short_children_marked1, pct(s.writer_short_children_marked1, s.writer_short_children_total));

    println!("  --- Long-rule (>16 B unmarked) canonical-operand duplicate recovery ---");
    println!("    Total unmarked >16 B:    {:>12}", s.long_unmarked_total);
    println!("    Oracle full canonical:   {:>12} duplicates ({:6.2}% of >16 B)", s.long_dup_oracle_full, pct(s.long_dup_oracle_full, s.long_unmarked_total));
    println!("    Keyed by phys short:     {:>12} ({:6.2}% of oracle dups)", s.long_dup_keyed_phys_short, pct(s.long_dup_keyed_phys_short, s.long_dup_oracle_full));
    println!("    Keyed by W7 short:       {:>12} ({:6.2}% of oracle dups)", s.long_dup_keyed_w7_short, pct(s.long_dup_keyed_w7_short, s.long_dup_oracle_full));
    println!("    Keyed by W7+prev short:  {:>12} ({:6.2}% of oracle dups)", s.long_dup_keyed_w7_prev_short, pct(s.long_dup_keyed_w7_prev_short, s.long_dup_oracle_full));
    println!("    Keyed by all <=16 canon: {:>12} ({:6.2}% of oracle dups)", s.long_dup_keyed_all16_short, pct(s.long_dup_keyed_all16_short, s.long_dup_oracle_full));
}

fn run_census(windows_dir: &Path, out_tsv: Option<&Path>) {
    let blocks = load_wikidata_blocks(windows_dir);
    let mut sum_all = BlockCensus::default();
    let mut sum_eager = BlockCensus::default();
    let mut sum_lazy = BlockCensus::default();
    let (mut n_eager, mut n_lazy, mut n_full) = (0usize, 0usize, 0usize);

    let mut writer = out_tsv.map(|p| {
        let mut w = BufWriter::new(File::create(p).unwrap());
        writeln!(
            w,
            "block\twindow\tn\trecs\tletters\teager_adm\tlazy_adm\tfull_period\tcuts_total\tcuts_le7\tcuts_8_16\tcuts_gt16\tcuts_marked\tbase_arena_bytes\tw7_arena_bytes\tw7p_arena_bytes\tbase_arena_loads\tw7_arena_loads\tw7p_arena_loads\twriter_short_total\twriter_short_le7\tlong_unmarked\tlong_dup_oracle\tlong_dup_phys\tlong_dup_w7\tlong_dup_w7p"
        ).unwrap();
        w
    });

    for blk in &blocks {
        let c = run_block_census(blk.idx, &blk.recs, blk.n, blk.p);
        sum_all.add_assign(&c);
        if c.full_period {
            n_full += 1;
        }
        if c.eager_admitted {
            sum_eager.add_assign(&c);
            n_eager += 1;
        }
        if c.lazy_admitted {
            sum_lazy.add_assign(&c);
            n_lazy += 1;
        }
        if let Some(w) = writer.as_mut() {
            writeln!(
                w,
                "{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}",
                c.block_idx, blk.window, c.n, c.recs, c.letters,
                c.eager_admitted as u8, c.lazy_admitted as u8, c.full_period as u8,
                c.cuts_total, c.cuts_le7, c.cuts_8_16, c.cuts_gt16_unmarked, c.cuts_marked,
                c.base_arena_bytes, c.w7_arena_bytes, c.w7_arena_bytes - c.w7_prev_8_16_bytes_saved,
                c.base_arena_loads, c.w7_arena_loads, c.w7_arena_loads - c.w7_prev_8_16_loads_saved,
                c.writer_short_children_total, c.writer_short_children_le7,
                c.long_unmarked_total, c.long_dup_oracle_full,
                c.long_dup_keyed_phys_short, c.long_dup_keyed_w7_short, c.long_dup_keyed_w7_prev_short
            ).unwrap();
        }
    }
    println!(
        "Real Wikidata census complete: {} blocks ({} full-period, {} eager-admitted, {} lazy-admitted).",
        blocks.len(), n_full, n_eager, n_lazy
    );
    print_census_summary("ALL 431 WIKIDATA WINDOW BLOCKS (forced)", blocks.len(), &sum_all);
    print_census_summary("EAGER-ADMITTED WIKIDATA BLOCKS", n_eager, &sum_eager);
    print_census_summary("LAZY-ADMITTED WIKIDATA BLOCKS", n_lazy, &sum_lazy);
}

fn fnv1a_step(mut h: u64, bytes: &[u8]) -> u64 {
    for &b in bytes {
        h ^= b as u64;
        h = h.wrapping_mul(0x100000001b3);
    }
    h
}

fn dispatch_arm(k: &mut Kernel, arm: &str, blk: &LoadedBlock, out: &mut Vec<u8>) -> Result<crate::kernels::RunStats, Refusal> {
    match arm {
        "eager_base" => k.run_eager_base(&blk.recs, blk.n, blk.p, false, out),
        "eager_w7" => k.run_eager_w7::<false, false>(&blk.recs, blk.n, blk.p, false, out),
        "eager_w7_prev" => k.run_eager_w7::<true, false>(&blk.recs, blk.n, blk.p, false, out),
        "eager_w7_guard" => k.run_eager_w7::<false, true>(&blk.recs, blk.n, blk.p, false, out),
        "eager_w7_v2" => k.run_eager_w7_v2(&blk.recs, blk.n, blk.p, false, out),
        "eager_w7_noarena" => k.run_eager_w7_noarena(&blk.recs, blk.n, blk.p, false, out),
        "eager_w7_noarena_inl" => k.run_eager_w7_noarena_inl(&blk.recs, blk.n, blk.p, false, out),
        "lazy_base" => k.run_lazy_base(&blk.recs, blk.n, blk.p, false, out),
        "lazy_w7" => k.run_lazy_w7::<false>(&blk.recs, blk.n, blk.p, false, out),
        "lazy_w7_prev" => k.run_lazy_w7::<true>(&blk.recs, blk.n, blk.p, false, out),
        "lazy_w7_v2" => k.run_lazy_w7_v2(&blk.recs, blk.n, blk.p, false, out),
        "lazy_w7_noarena" => k.run_lazy_w7_noarena(&blk.recs, blk.n, blk.p, false, out),
        "lazy_w7_noarena_inl" => k.run_lazy_w7_noarena_inl(&blk.recs, blk.n, blk.p, false, out),
        other => panic!("unknown arm: {other}"),
    }
}

fn run_single_arm(blocks: &[LoadedBlock], arm: &str, limit: Option<usize>) {
    let mut k = Kernel::default();
    let mut out = Vec::new();
    let mut hash: u64 = 0xcbf29ce484222325;
    let mut executed = 0usize;
    let mut total_cells = 0usize;
    let mut total_arena = 0usize;
    let mut total_rules = 0usize;

    for blk in blocks {
        if let Some(lim) = limit
            && executed >= lim
        {
            break;
        }
        if let Ok(st) = dispatch_arm(&mut k, arm, blk, &mut out) {
            executed += 1;
            total_cells += st.cells;
            total_arena += st.arena_bytes;
            total_rules += st.rules;
            hash = fnv1a_step(hash, &out);
        }
    }
    println!(
        "arm={} blocks={} cells={} rules={} arena_bytes={} fnv1a={:016x}",
        arm, executed, total_cells, total_rules, total_arena, hash
    );
}

fn flush_l3(buf: &mut [u8]) {
    let mut acc = 0u8;
    for chunk in buf.chunks_mut(64) {
        chunk[0] = chunk[0].wrapping_add(1);
        acc = acc.wrapping_add(chunk[0]);
    }
    std::hint::black_box(acc);
}

fn run_bench_pair(blocks: &[LoadedBlock], label: &str, arms: &[&str], rounds: usize, cold: bool) {
    let mut kernels: Vec<Kernel> = (0..arms.len()).map(|_| Kernel::default()).collect();
    let mut outs: Vec<Vec<u8>> = (0..arms.len()).map(|_| Vec::new()).collect();
    let mut flush_buf = if cold { vec![0u8; 48 * 1024 * 1024] } else { Vec::new() };

    let mut hashes = vec![0u64; arms.len()];
    for (ai, &arm) in arms.iter().enumerate() {
        let mut h = 0xcbf29ce484222325u64;
        for blk in blocks {
            if dispatch_arm(&mut kernels[ai], arm, blk, &mut outs[ai]).is_ok() {
                h = fnv1a_step(h, &outs[ai]);
            }
        }
        hashes[ai] = h;
    }
    for ai in 1..arms.len() {
        assert_eq!(hashes[0], hashes[ai], "hash mismatch between {} and {}", arms[0], arms[ai]);
    }

    let mut times_ms: Vec<Vec<f64>> = vec![Vec::with_capacity(rounds); arms.len()];
    for r in 0..rounds {
        for step in 0..arms.len() {
            let ai = (r + step) % arms.len();
            if cold {
                flush_l3(&mut flush_buf);
            }
            let t0 = Instant::now();
            let mut adm = 0usize;
            for blk in blocks {
                if dispatch_arm(&mut kernels[ai], arms[ai], blk, &mut outs[ai]).is_ok() {
                    adm += 1;
                    std::hint::black_box(&outs[ai]);
                }
            }
            let dt = t0.elapsed().as_secs_f64() * 1000.0;
            std::hint::black_box(adm);
            times_ms[ai].push(dt);
        }
    }

    println!("\n=== CONTAINER BENCH (NOT i9): {} [cold={}, rounds={}, hash={:016x}] ===", label, cold, rounds, hashes[0]);
    for (ai, &arm) in arms.iter().enumerate() {
        let mut sorted = times_ms[ai].clone();
        sorted.sort_by(|a, b| a.total_cmp(b));
        let med = sorted[sorted.len() / 2];
        let min_v = sorted[0];
        let max_v = sorted[sorted.len() - 1];
        if ai == 0 {
            println!("  {:22} median={:7.2} ms  (min={:7.2}, max={:7.2})  ratio=1.0000x", arm, med, min_v, max_v);
        } else {
            let mut ratios: Vec<f64> = (0..rounds).map(|r| times_ms[ai][r] / times_ms[0][r]).collect();
            ratios.sort_by(|a, b| a.total_cmp(b));
            let r_med = ratios[ratios.len() / 2];
            let r_lo = ratios[ratios.len() / 10];
            let r_hi = ratios[(ratios.len() * 9) / 10];
            println!(
                "  {:22} median={:7.2} ms  (min={:7.2}, max={:7.2})  paired_ratio={:.4}x [p10={:.4}, p90={:.4}]",
                arm, med, min_v, max_v, r_med, r_lo, r_hi
            );
        }
    }
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.len() < 2 {
        eprintln!("Usage: cells-w7-harness <verify|census|cachegrind|bench> [options]");
        std::process::exit(2);
    }
    let mode = args[1].as_str();
    let mut windows_dir: Option<PathBuf> = None;
    let mut out_tsv: Option<PathBuf> = None;
    let mut arm: Option<String> = None;
    let mut limit: Option<usize> = None;
    let mut rounds: usize = 11;
    let mut cold = false;

    let mut i = 2;
    while i < args.len() {
        match args[i].as_str() {
            "--windows-dir" => {
                i += 1;
                windows_dir = Some(PathBuf::from(&args[i]));
            }
            "--out-tsv" => {
                i += 1;
                out_tsv = Some(PathBuf::from(&args[i]));
            }
            "--arm" => {
                i += 1;
                arm = Some(args[i].clone());
            }
            "--limit" => {
                i += 1;
                limit = Some(args[i].parse().unwrap());
            }
            "--rounds" => {
                i += 1;
                rounds = args[i].parse().unwrap();
            }
            "--cold" => {
                cold = true;
            }
            other => panic!("unknown arg: {other}"),
        }
        i += 1;
    }

    match mode {
        "verify" => run_verify(windows_dir.as_deref()),
        "census" => run_census(
            windows_dir.as_deref().expect("--windows-dir required"),
            out_tsv.as_deref(),
        ),
        "cachegrind" => {
            let blocks = load_wikidata_blocks(windows_dir.as_deref().expect("--windows-dir required"));
            run_single_arm(&blocks, arm.as_deref().expect("--arm required"), limit);
        }
        "bench" => {
            let blocks = load_wikidata_blocks(windows_dir.as_deref().expect("--windows-dir required"));
            run_bench_pair(
                &blocks,
                "EAGER (196 admitted Wikidata blocks)",
                &["eager_base", "eager_w7_noarena", "eager_w7_noarena_inl"],
                rounds,
                cold,
            );
            run_bench_pair(
                &blocks,
                "LAZY (228 admitted Wikidata blocks)",
                &["lazy_base", "lazy_w7_noarena", "lazy_w7_noarena_inl"],
                rounds,
                cold,
            );
        }
        other => panic!("unknown mode: {other}"),
    }
}
