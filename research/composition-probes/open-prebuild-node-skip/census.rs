//! Stage 0 exact structural census for open-prebuild-node-skip.
//! Runs on real Wikidata blocks through the exact Qbase direct contiguous route,
//! verifies 100% exactness of R1 (E0 excision) and R2 (pre-build strip contraction)
//! against stock out_scratch_flat on every single Open block, and prints per-block
//! and aggregate node/step/mass/link statistics.

use mibz2::open::prebuild_census::{self, BlockCensus};
use mibz2::placed::contiguous::budget::qwb_attempt;
use std::env;

fn main() {
    let args: Vec<String> = env::args().collect();
    let corpus_path = &args[1];
    let data = std::fs::read(corpus_path).expect("read corpus");

    // Verify exactness against mibz2::decode
    let expected = mibz2::decode(&data).expect("serial decode");
    prebuild_census::reset();
    let (got, workers) = qwb_attempt(&data, 1).expect("direct contiguous attempt");
    assert_eq!(got.len(), expected.len(), "output length mismatch");
    assert!(got == expected, "output byte mismatch");

    let rows: Vec<BlockCensus> = prebuild_census::take();
    eprintln!(
        "Verified {} bytes exact (workers={}), {} Open blocks censused.",
        got.len(),
        workers,
        rows.len()
    );

    let mut tot_n = 0u64;
    let mut tot_m = 0u64;
    let mut tot_ns = 0u64;
    let mut tot_stock_agaps = 0u64;
    let mut tot_stock_bgaps = 0u64;
    let mut tot_stock_nodes = 0u64;
    let mut tot_stock_steps = 0u64;
    let mut tot_stock_bands = 0u64;
    let mut tot_stock_lit_bands = 0u64;
    let mut tot_stock_lit_rows = 0u64;

    let mut tot_mass_e0 = 0u64;
    let mut tot_mass_dmi = 0u64;
    let mut tot_mass_imd = 0u64;
    let mut tot_mass_dci = 0u64;
    let mut tot_cnt_e0 = 0u64;
    let mut tot_cnt_dmi = 0u64;
    let mut tot_cnt_imd = 0u64;
    let mut tot_cnt_dmi_merged = 0u64;
    let mut tot_cnt_imd_merged = 0u64;

    let mut tot_r1_nodes = 0u64;
    let mut tot_r1_steps = 0u64;
    let mut tot_r1_exact_ok = 0u64;

    let mut tot_dom_pure = 0u64;
    let mut tot_img_pure = 0u64;
    let mut tot_iso_1step = 0u64;
    let mut tot_iso_mass = 0u64;
    let mut tot_img_pure_mass = 0u64;
    let mut tot_dom_pure_mass = 0u64;

    let mut tot_r2b_nodes = 0u64;
    let mut tot_r2b_steps = 0u64;
    let mut tot_r2b_exact_ok = 0u64;

    let mut tot_r2c_nodes = 0u64;
    let mut tot_r2c_steps = 0u64;
    let mut tot_r2c_exact_ok = 0u64;

    let mut tot_e0_to_e0_links = 0u64;
    let mut tot_e0_to_non_e0_links = 0u64;
    let mut tot_non_e0_to_e0_links = 0u64;
    let mut tot_non_e0_to_non_e0_links = 0u64;

    for r in &rows {
        tot_n += r.n as u64;
        tot_m += r.m as u64;
        tot_ns += r.ns as u64;
        tot_stock_agaps += r.stock_agaps as u64;
        tot_stock_bgaps += r.stock_bgaps as u64;
        tot_stock_nodes += r.stock_nodes as u64;
        tot_stock_steps += r.stock_steps as u64;
        tot_stock_bands += r.stock_bands as u64;
        tot_stock_lit_bands += r.stock_lit_bands as u64;
        tot_stock_lit_rows += r.stock_lit_rows as u64;

        tot_mass_e0 += r.mass_e0 as u64;
        tot_mass_dmi += r.mass_dmi as u64;
        tot_mass_imd += r.mass_imd as u64;
        tot_mass_dci += r.mass_dci as u64;
        tot_cnt_e0 += r.cnt_e0 as u64;
        tot_cnt_dmi += r.cnt_dmi as u64;
        tot_cnt_imd += r.cnt_imd as u64;
        tot_cnt_dmi_merged += r.cnt_dmi_merged as u64;
        tot_cnt_imd_merged += r.cnt_imd_merged as u64;

        tot_r1_nodes += r.r1_nodes as u64;
        tot_r1_steps += r.r1_steps as u64;
        tot_r1_exact_ok += u64::from(r.r1_exact_ok);

        tot_dom_pure += r.dom_pure as u64;
        tot_img_pure += r.img_pure as u64;
        tot_iso_1step += r.iso_1step as u64;
        tot_iso_mass += r.iso_mass as u64;
        tot_img_pure_mass += r.img_pure_mass as u64;
        tot_dom_pure_mass += r.dom_pure_mass as u64;

        tot_r2b_nodes += r.r2b_nodes as u64;
        tot_r2b_steps += r.r2b_steps as u64;
        tot_r2b_exact_ok += u64::from(r.r2b_exact_ok);

        tot_r2c_nodes += r.r2c_nodes as u64;
        tot_r2c_steps += r.r2c_steps as u64;
        tot_r2c_exact_ok += u64::from(r.r2c_exact_ok);

        tot_e0_to_e0_links += r.e0_to_e0_links as u64;
        tot_e0_to_non_e0_links += r.e0_to_non_e0_links as u64;
        tot_non_e0_to_e0_links += r.non_e0_to_e0_links as u64;
        tot_non_e0_to_non_e0_links += r.non_e0_to_non_e0_links as u64;
    }

    let nb = rows.len() as u64;
    let pct = |a: u64, b: u64| 100.0 * (a as f64) / (b.max(1) as f64);

    println!("=== STAGE 0 STRUCTURAL CENSUS ({nb} Wikidata Open blocks) ===");
    println!("n (total rows)      = {tot_n}");
    println!("m (retained rows)   = {tot_m} ({:.2}% of n)", pct(tot_m, tot_n));
    println!("ns (thick strips)   = {tot_ns}");
    println!("stock A-gaps        = {tot_stock_agaps}");
    println!("stock B-gaps        = {tot_stock_bgaps}");
    println!("stock open_nodes    = {tot_stock_nodes}");
    println!("stock elim steps    = {tot_stock_steps}");
    println!("stock bands         = {tot_stock_bands} (lit bands={tot_stock_lit_bands} [{:.2}%], lit rows={tot_stock_lit_rows} [{:.2}% of m])",
        pct(tot_stock_lit_bands, tot_stock_bands), pct(tot_stock_lit_rows, tot_m));
    println!();
    println!("--- Two-pointer partition of [0, n) ---");
    println!("E0 (A-gap cap B-gap)= {tot_mass_e0} ({:.2}% of n, {:.2}% of m), pieces={tot_cnt_e0}",
        pct(tot_mass_e0, tot_n), pct(tot_mass_e0, tot_m));
    println!("D \\ I (entries)     = {tot_mass_dmi} ({:.2}% of n, {:.2}% of m), pieces={tot_cnt_dmi}, merged={tot_cnt_dmi_merged}",
        pct(tot_mass_dmi, tot_n), pct(tot_mass_dmi, tot_m));
    println!("I \\ D (exits)       = {tot_mass_imd} ({:.2}% of n, {:.2}% of m), pieces={tot_cnt_imd}, merged={tot_cnt_imd_merged}",
        pct(tot_mass_imd, tot_n), pct(tot_mass_imd, tot_m));
    println!("D cap I (thick core)= {tot_mass_dci} ({:.2}% of n)", pct(tot_mass_dci, tot_n));
    assert_eq!(tot_mass_dmi, tot_mass_imd);
    assert_eq!(tot_mass_e0 + tot_mass_dmi + tot_mass_imd + tot_mass_dci, tot_n);
    println!();
    println!("--- Rule R1: Excise E0 = A-gap cap B-gap before node creation ---");
    println!("R1 exact parity     = {tot_r1_exact_ok}/{nb}");
    println!("R1 nodes            = {tot_r1_nodes} vs stock {tot_stock_nodes} ({:+.2}%)",
        pct(tot_r1_nodes, tot_stock_nodes) - 100.0);
    println!("R1 steps            = {tot_r1_steps} vs stock {tot_stock_steps} ({:+.2}%)",
        pct(tot_r1_steps, tot_stock_steps) - 100.0);
    println!();
    println!("--- Strip purity in single two-pointer sweep ---");
    println!("dom_pure (D_i <= D\\I)= {tot_dom_pure}/{tot_ns} ({:.2}%), mass={tot_dom_pure_mass} ({:.2}% of D)",
        pct(tot_dom_pure, tot_ns), pct(tot_dom_pure_mass, tot_n - tot_m));
    println!("img_pure (I_i <= I\\D)= {tot_img_pure}/{tot_ns} ({:.2}%), mass={tot_img_pure_mass} ({:.2}% of D)",
        pct(tot_img_pure, tot_ns), pct(tot_img_pure_mass, tot_n - tot_m));
    println!("iso_1step (both)     = {tot_iso_1step}/{tot_ns} ({:.2}%), mass={tot_iso_mass} ({:.2}% of D)",
        pct(tot_iso_1step, tot_ns), pct(tot_iso_mass, tot_n - tot_m));
    println!();
    println!("--- Rule R2b: Excise E0 + pre-contract whole img_pure & dom_pure strips ---");
    println!("R2b exact parity    = {tot_r2b_exact_ok}/{nb}");
    println!("R2b nodes           = {tot_r2b_nodes} vs stock {tot_stock_nodes} ({:+.2}%)",
        pct(tot_r2b_nodes, tot_stock_nodes) - 100.0);
    println!("R2b steps           = {tot_r2b_steps} vs stock {tot_stock_steps} ({:+.2}%)",
        pct(tot_r2b_steps, tot_stock_steps) - 100.0);
    println!();
    println!("--- Rule R2c: Excise E0 + split/pre-contract ALL I\\D exits & D\\I entries (core D cap I only) ---");
    println!("R2c exact parity    = {tot_r2c_exact_ok}/{nb}");
    println!("R2c nodes           = {tot_r2c_nodes} vs stock {tot_stock_nodes} ({:+.2}%)",
        pct(tot_r2c_nodes, tot_stock_nodes) - 100.0);
    println!("R2c steps           = {tot_r2c_steps} vs stock {tot_stock_steps} ({:+.2}%)",
        pct(tot_r2c_steps, tot_stock_steps) - 100.0);
    println!();
    println!("--- Rule R3: Link graph anatomy on edges[0..m] ---");
    let tot_links = tot_e0_to_e0_links + tot_e0_to_non_e0_links + tot_non_e0_to_e0_links + tot_non_e0_to_non_e0_links;
    println!("total wired links   = {tot_links} (m={tot_m})");
    println!("  E0 -> E0          = {tot_e0_to_e0_links} ({:.2}%)", pct(tot_e0_to_e0_links, tot_links));
    println!("  E0 -> non-E0      = {tot_e0_to_non_e0_links} ({:.2}%)", pct(tot_e0_to_non_e0_links, tot_links));
    println!("  non-E0 -> E0      = {tot_non_e0_to_e0_links} ({:.2}%)", pct(tot_non_e0_to_e0_links, tot_links));
    println!("  non-E0 -> non-E0  = {tot_non_e0_to_non_e0_links} ({:.2}%)", pct(tot_non_e0_to_non_e0_links, tot_links));
}
