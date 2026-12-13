#![forbid(unsafe_code)]

mod cells_model;
mod witnesses;

use std::hint::black_box;
use std::path::Path;
use std::time::Instant;

use mibz2::bits::Bits;
use mibz2::block::{read_item, Item, BLOCK_MAGIC, END_MAGIC};
use mibz2::mtf;
use mibz2::stream::{Event, Scanner, SliceSource};
use mibz2::{decode_block, Kernels, Scratch};

use crate::cells_model::{
    census_block, direct_lf_invert, records_from_column, BlockInput, CellsWorkspace, CensusStats,
};

const EXPECTED_WIKIDATA_SHA256: &str =
    "82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915";

/// Minimal pure-Rust SHA-256 (FIPS 180-4) so the harness has zero external crates.
fn sha256_hex(data: &[u8]) -> String {
    const K: [u32; 64] = [
        0x428a2f98, 0x71374491, 0xb5c0fbcf, 0xe9b5dba5, 0x3956c25b, 0x59f111f1, 0x923f82a4,
        0xab1c5ed5, 0xd807aa98, 0x12835b01, 0x243185be, 0x550c7dc3, 0x72be5d74, 0x80deb1fe,
        0x9bdc06a7, 0xc19bf174, 0xe49b69c1, 0xefbe4786, 0x0fc19dc6, 0x240ca1cc, 0x2de92c6f,
        0x4a7484aa, 0x5cb0a9dc, 0x76f988da, 0x983e5152, 0xa831c66d, 0xb00327c8, 0xbf597fc7,
        0xc6e00bf3, 0xd5a79147, 0x06ca6351, 0x14292967, 0x27b70a85, 0x2e1b2138, 0x4d2c6dfc,
        0x53380d13, 0x650a7354, 0x766a0abb, 0x81c2c92e, 0x92722c85, 0xa2bfe8a1, 0xa81a664b,
        0xc24b8b70, 0xc76c51a3, 0xd192e819, 0xd6990624, 0xf40e3585, 0x106aa070, 0x19a4c116,
        0x1e376c08, 0x2748774c, 0x34b0bcb5, 0x391c0cb3, 0x4ed8aa4a, 0x5b9cca4f, 0x682e6ff3,
        0x748f82ee, 0x78a5636f, 0x84c87814, 0x8cc70208, 0x90befffa, 0xa4506ceb, 0xbef9a3f7,
        0xc67178f2,
    ];
    let mut h: [u32; 8] = [
        0x6a09e667, 0xbb67ae85, 0x3c6ef372, 0xa54ff53a, 0x510e527f, 0x9b05688c, 0x1f83d9ab,
        0x5be0cd19,
    ];
    let bit_len = (data.len() as u64) * 8;
    let mut msg = data.to_vec();
    msg.push(0x80);
    while (msg.len() % 64) != 56 {
        msg.push(0);
    }
    msg.extend_from_slice(&bit_len.to_be_bytes());
    for chunk in msg.as_chunks::<64>().0 {
        let mut w = [0u32; 64];
        for i in 0..16 {
            w[i] = u32::from_be_bytes([
                chunk[4 * i],
                chunk[4 * i + 1],
                chunk[4 * i + 2],
                chunk[4 * i + 3],
            ]);
        }
        for i in 16..64 {
            let s0 = w[i - 15].rotate_right(7) ^ w[i - 15].rotate_right(18) ^ (w[i - 15] >> 3);
            let s1 = w[i - 2].rotate_right(17) ^ w[i - 2].rotate_right(19) ^ (w[i - 2] >> 10);
            w[i] = w[i - 16]
                .wrapping_add(s0)
                .wrapping_add(w[i - 7])
                .wrapping_add(s1);
        }
        let [mut a, mut b, mut c, mut d, mut e, mut f, mut g, mut hh] = h;
        for i in 0..64 {
            let s1 = e.rotate_right(6) ^ e.rotate_right(11) ^ e.rotate_right(25);
            let ch = (e & f) ^ ((!e) & g);
            let t1 = hh
                .wrapping_add(s1)
                .wrapping_add(ch)
                .wrapping_add(K[i])
                .wrapping_add(w[i]);
            let s0 = a.rotate_right(2) ^ a.rotate_right(13) ^ a.rotate_right(22);
            let maj = (a & b) ^ (a & c) ^ (b & c);
            let t2 = s0.wrapping_add(maj);
            hh = g;
            g = f;
            f = e;
            e = d.wrapping_add(t1);
            d = c;
            c = b;
            b = a;
            a = t1.wrapping_add(t2);
        }
        let delta = [a, b, c, d, e, f, g, hh];
        for i in 0..8 {
            h[i] = h[i].wrapping_add(delta[i]);
        }
    }
    let mut out = String::with_capacity(64);
    for word in h {
        out.push_str(&format!("{word:08x}"));
    }
    out
}

#[derive(Default)]
struct BitWriter {
    bytes: Vec<u8>,
    buf: u64,
    bits: u32,
}

impl BitWriter {
    fn put(&mut self, v: u64, n: u32) {
        self.buf = (self.buf << n) | (v & ((1u64 << n) - 1));
        self.bits += n;
        while self.bits >= 8 {
            self.bits -= 8;
            self.bytes.push((self.buf >> self.bits) as u8);
        }
    }

    fn finish(mut self) -> Vec<u8> {
        if self.bits > 0 {
            self.bytes.push((self.buf << (8 - self.bits)) as u8);
        }
        self.bytes
    }
}

/// Assemble `wikidata.bz2` from `w00.bin..w11.bin` identically to `examples/windows.rs`
/// and assert exact SHA-256 `82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915`.
fn build_wikidata(windows_dir: &Path, out_path: &Path) {
    let mut combined = Vec::new();
    let mut total_blocks = 0usize;
    for wi in 0..12 {
        let path = windows_dir.join(format!("w{wi:02}.bin"));
        let data = std::fs::read(&path).unwrap_or_else(|e| panic!("read {}: {e}", path.display()));
        let first = (0..data.len() as u64 * 8 - 48)
            .find(|&b| {
                let mut br = Bits::at(&data, b);
                ((br.bits(24) as u64) << 24 | br.bits(24) as u64) == BLOCK_MAGIC
            })
            .expect("no block magic in window");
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
                        .unwrap_or_else(|k| panic!("w{wi:02}: block at bit {bit}: {k}"));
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
                Err((k, _)) => panic!("w{wi:02}: bit {bit}: {k}"),
            }
        }
        total_blocks += blocks.len();
        let mut w = BitWriter::default();
        for &c in b"BZh9" {
            w.put(c as u64, 8);
        }
        let mut combined_crc = 0u32;
        for &(s, e, crc) in &blocks {
            combined_crc = combined_crc.rotate_left(1) ^ crc;
            let mut br = Bits::at(&data, s);
            let mut left = e - s;
            while left > 0 {
                let n = left.min(32) as u32;
                w.put(br.bits(n) as u64, n);
                left -= n as u64;
            }
        }
        w.put(END_MAGIC >> 24, 24);
        w.put(END_MAGIC & 0xFF_FFFF, 24);
        w.put(combined_crc as u64, 32);
        combined.extend_from_slice(&w.finish());
    }
    let digest = sha256_hex(&combined);
    assert_eq!(
        digest, EXPECTED_WIKIDATA_SHA256,
        "assembled wikidata.bz2 SHA-256 mismatch"
    );
    std::fs::write(out_path, &combined).expect("write wikidata.bz2");
    println!(
        "Built {} ({} bytes, {} blocks, SHA-256 {} VERIFIED)",
        out_path.display(),
        combined.len(),
        total_blocks,
        digest
    );
}

fn load_wikidata(path: &Path) -> Vec<BlockInput> {
    let data = std::fs::read(path).unwrap_or_else(|e| panic!("read {}: {e}", path.display()));
    let digest = sha256_hex(&data);
    assert_eq!(
        digest, EXPECTED_WIKIDATA_SHA256,
        "input wikidata.bz2 SHA-256 mismatch (got {digest})"
    );
    let k = Kernels::detect();
    let mut sc = Scanner::new(SliceSource(&data));
    let (mut ll, mut counts, mut syms) = (Vec::new(), [0u32; 256], Vec::new());
    let mut blocks = Vec::new();
    let mut total_stream_blocks = 0usize;
    let mut id = 0usize;
    while let Event::Block { symbols: b, .. } = sc.next(std::mem::take(&mut syms)).unwrap() {
        total_stream_blocks += 1;
        mtf::mtf(&b, &mut ll, &mut counts, k).unwrap();
        let n = ll.len();
        if n >= 65_536 {
            let recs = records_from_column(&ll);
            let admitted = recs.len() * 10 < n && recs.len() * 64 >= n;
            blocks.push(BlockInput {
                id,
                n,
                p: b.orig_ptr,
                recs,
                admitted,
            });
            id += 1;
        }
        syms = b.syms;
    }
    assert_eq!(total_stream_blocks, 431, "expected 431 total stream blocks");
    assert_eq!(blocks.len(), 233, "expected 233 Wikidata blocks (n >= 65536)");
    blocks
}

fn pct(num: u64, den: u64) -> f64 {
    if den == 0 {
        0.0
    } else {
        100.0 * (num as f64) / (den as f64)
    }
}

fn print_summary(label: &str, s: &CensusStats) {
    let total_oracle_dups = s.oracle_dup_small + s.oracle_dup_long;
    let live_twins_small =
        s.dup_step_before_small + s.dup_nonconsec_succ_small + s.dup_marked_barrier_small;
    let live_twins_long =
        s.dup_step_before_long + s.dup_nonconsec_succ_long + s.dup_marked_barrier_long;
    let total_live_twins = live_twins_small + live_twins_long;

    let arm_c_total = s.arm_c_hits_small + s.arm_c_hits_long;
    let arm_cp_total = s.arm_cplus_hits_small + s.arm_cplus_hits_long;
    let arm_b_total = s.arm_b_hits_small;

    // Operation-count ledger:
    // Arm B (inline-only <=16B successor reuse):
    // - Maintenance: `bnext_writes_total` stores (3 on ra>rb, 1 on ra==rb, 1 on close)
    // - Recognition: on every `cells_small` unmarked cut, 1 load `b_next[bs]`, plus on valid
    //   unmarked S (approx `succ_unmarked_checked_small`) 2 dependent loads (`bots[S].top`,
    //   `tops[s_ts].word`), plus on `len_filter_pass_small` 1 load of `arena[so..]` (while A
    //   and B loads are already paid by baseline copy16!).
    // - Avoided: `arm_b_hits_small` pairs of `copy16` stores (2*hits 16B stores + top bump)
    //   and `arm_b_arena_bytes_saved` arena bytes.
    let arm_b_added_loads =
        s.cells_small + 2 * s.succ_unmarked_checked_small + s.len_filter_pass_small;
    let arm_b_added_stores = s.bnext_writes_total;
    let arm_b_saved_stores = 2 * s.arm_b_hits_small;

    // Arm C (inductive inline+long successor reuse):
    // - Maintenance: `bnext_writes_total` stores
    // - Recognition: on every unmarked cut (`cells_small + cells_long_unmarked`), 1 load
    //   `b_next[bs]`, 2 dependent loads (`bots[S].top`, `tops[s_ts].word`), plus payload load
    //   on `len_filter_pass_small + len_filter_pass_long` (1 arena load for small, 1 16B rule
    //   load for long).
    // - Avoided: `2 * arm_c_hits_small` arena copy16 stores + `2 * arm_c_hits_long` rule wr64
    //   stores, and `arm_c_arena_bytes_saved + 16 * arm_c_hits_long` bytes written.
    let unmarked = s.cells_small + s.cells_long_unmarked;
    let arm_c_added_loads = unmarked
        + 2 * (s.succ_unmarked_checked_small + s.succ_unmarked_checked_long)
        + s.len_filter_pass_small
        + s.len_filter_pass_long;
    let arm_c_added_stores = s.bnext_writes_total;
    let arm_c_saved_stores = 2 * (s.arm_c_hits_small + s.arm_c_hits_long);

    println!("=== {label} ===");
    println!(
        "blocks={} rows={} letters={} cells={} (small={} [{:.2}%], long_unmarked={} [{:.2}%], marked={} [{:.2}%])",
        s.blocks,
        s.rows,
        s.letters,
        s.cells_total,
        s.cells_small,
        pct(s.cells_small, s.cells_total),
        s.cells_long_unmarked,
        pct(s.cells_long_unmarked, s.cells_total),
        s.cells_marked,
        pct(s.cells_marked, s.cells_total),
    );
    println!(
        "step_kinds: ra>rb={} ({:.2}%)  ra==rb={} ({:.2}%)  ra<rb={} ({:.2}%)  closes={}",
        s.steps_top_wins,
        pct(s.steps_top_wins, s.cells_total),
        s.steps_equal,
        pct(s.steps_equal, s.cells_total),
        s.steps_bot_wins,
        pct(s.steps_bot_wins, s.cells_total),
        s.cycle_closes,
    );
    println!(
        "oracle_dups: total={} ({:.2}% of cells) | small={} ({:.2}% of small, {} B) | long={} ({:.2}% of long_unmarked)",
        total_oracle_dups,
        pct(total_oracle_dups, s.cells_total),
        s.oracle_dup_small,
        pct(s.oracle_dup_small, s.cells_small),
        s.oracle_dup_small_bytes,
        s.oracle_dup_long,
        pct(s.oracle_dup_long, s.cells_long_unmarked),
    );
    println!(
        "twin_location (small): step_before={} ({:.2}%)  nonconsec_succ={} ({:.2}%)  marked_barrier={} ({:.4}%)  dead={} ({:.2}%)  other_live={}",
        s.dup_step_before_small,
        pct(s.dup_step_before_small, s.oracle_dup_small),
        s.dup_nonconsec_succ_small,
        pct(s.dup_nonconsec_succ_small, s.oracle_dup_small),
        s.dup_marked_barrier_small,
        pct(s.dup_marked_barrier_small, s.oracle_dup_small),
        s.dup_dead_twin_small,
        pct(s.dup_dead_twin_small, s.oracle_dup_small),
        s.dup_other_live_small,
    );
    println!(
        "twin_location (long):  step_before={} ({:.2}%)  nonconsec_succ={} ({:.2}%)  marked_barrier={} ({:.4}%)  dead={} ({:.2}%)  other_live={}",
        s.dup_step_before_long,
        pct(s.dup_step_before_long, s.oracle_dup_long),
        s.dup_nonconsec_succ_long,
        pct(s.dup_nonconsec_succ_long, s.oracle_dup_long),
        s.dup_marked_barrier_long,
        pct(s.dup_marked_barrier_long, s.oracle_dup_long),
        s.dup_dead_twin_long,
        pct(s.dup_dead_twin_long, s.oracle_dup_long),
        s.dup_other_live_long,
    );
    println!(
        "len_filter at S=b_next[bs] (small): checked={} pass={} ({:.2}%) -> TP={} FP={} (FP rate {:.2}% of passes; ends_FP={})",
        s.succ_unmarked_checked_small,
        s.len_filter_pass_small,
        pct(s.len_filter_pass_small, s.succ_unmarked_checked_small),
        s.len_filter_tp_small,
        s.len_filter_fp_small,
        pct(s.len_filter_fp_small, s.len_filter_pass_small),
        s.len_ends_fp_small,
    );
    println!(
        "len_filter at S=b_next[bs] (long):  checked={} pass={} ({:.2}%) -> TP={} FP={} (FP rate {:.2}% of passes; split_FP={} ends_FP={})",
        s.succ_unmarked_checked_long,
        s.len_filter_pass_long,
        pct(s.len_filter_pass_long, s.succ_unmarked_checked_long),
        s.len_filter_tp_long,
        s.len_filter_fp_long,
        pct(s.len_filter_fp_long, s.len_filter_pass_long),
        s.len_split_fp_long,
        s.len_ends_fp_long,
    );
    println!(
        "capture_rates (zero hash table):"
    );
    println!(
        "  Arm B  (inline-only <=16B):   small={} ({:.2}% of oracle_small, {:.2}% of live_small), arena_saved={} B",
        arm_b_total,
        pct(arm_b_total, s.oracle_dup_small),
        pct(arm_b_total, live_twins_small),
        s.arm_b_arena_bytes_saved,
    );
    println!(
        "  Arm D  (long-only raw):       long={} ({:.2}% of oracle_long)  [W16 physical-handle visibility gap]",
        s.arm_d_hits_long,
        pct(s.arm_d_hits_long, s.oracle_dup_long),
    );
    println!(
        "  Arm C  (inductive <=16B+>16B): small={} ({:.2}% of oracle) long={} ({:.2}% of oracle, {:.2}% of live_long; cascade_miss={}) | total={} ({:.2}% of all oracle, {:.2}% of all live_twins)",
        s.arm_c_hits_small,
        pct(s.arm_c_hits_small, s.oracle_dup_small),
        s.arm_c_hits_long,
        pct(s.arm_c_hits_long, s.oracle_dup_long),
        pct(s.arm_c_hits_long, live_twins_long),
        s.arm_c_cascade_miss_long,
        arm_c_total,
        pct(arm_c_total, total_oracle_dups),
        pct(arm_c_total, total_live_twins),
    );
    println!(
        "  Arm C+ (+1-step mark skip):   small={} long={} total={} (+{} over Arm C)",
        s.arm_cplus_hits_small,
        s.arm_cplus_hits_long,
        arm_cp_total,
        arm_cp_total - arm_c_total,
    );
    println!(
        "op_ledger:"
    );
    println!(
        "  b_next maintenance stores: total={} ({:.3}/cut: ra>rb={}, ra==rb={}, close={})",
        s.bnext_writes_total,
        (s.bnext_writes_total as f64) / (s.cells_total as f64),
        s.bnext_writes_ra_gt_rb,
        s.bnext_writes_ra_eq_rb,
        s.bnext_writes_close,
    );
    println!(
        "  Arm B: saved_stores={} ({:.3}/cut, arena {} B) vs added_stores={} ({:.3}/cut) + added_loads={} ({:.3}/cut) -> net_mem_ops={:+} ({:+.3}/cut)",
        arm_b_saved_stores,
        (arm_b_saved_stores as f64) / (s.cells_total as f64),
        s.arm_b_arena_bytes_saved,
        arm_b_added_stores,
        (arm_b_added_stores as f64) / (s.cells_total as f64),
        arm_b_added_loads,
        (arm_b_added_loads as f64) / (s.cells_total as f64),
        (arm_b_added_stores as i64 + arm_b_added_loads as i64) - arm_b_saved_stores as i64,
        ((arm_b_added_stores as i64 + arm_b_added_loads as i64) - arm_b_saved_stores as i64) as f64
            / (s.cells_total as f64),
    );
    println!(
        "  Arm C: saved_stores={} ({:.3}/cut, {} B) vs added_stores={} ({:.3}/cut) + added_loads={} ({:.3}/cut) -> net_mem_ops={:+} ({:+.3}/cut)",
        arm_c_saved_stores,
        (arm_c_saved_stores as f64) / (s.cells_total as f64),
        s.arm_c_arena_bytes_saved + 16 * s.arm_c_hits_long,
        arm_c_added_stores,
        (arm_c_added_stores as f64) / (s.cells_total as f64),
        arm_c_added_loads,
        (arm_c_added_loads as f64) / (s.cells_total as f64),
        (arm_c_added_stores as i64 + arm_c_added_loads as i64) - arm_c_saved_stores as i64,
        ((arm_c_added_stores as i64 + arm_c_added_loads as i64) - arm_c_saved_stores as i64) as f64
            / (s.cells_total as f64),
    );
    println!(
        "  writer (Base -> Arm C): rules {} -> {} ({:+.2}%), arena_dispatches {} -> {} ({:+.2}%), deferred_copies {} -> {} ({:+.2}%), sourced_bytes {} -> {} ({:+.2}%), double_cmd_parents={}",
        s.writer_base_rules,
        s.writer_arm_c_rules,
        pct(s.writer_arm_c_rules, s.writer_base_rules) - 100.0,
        s.writer_base_arena_disp,
        s.writer_arm_c_arena_disp,
        pct(s.writer_arm_c_arena_disp, s.writer_base_arena_disp) - 100.0,
        s.writer_base_copies,
        s.writer_arm_c_copies,
        pct(s.writer_arm_c_copies, s.writer_base_copies) - 100.0,
        s.writer_base_sourced_bytes,
        s.writer_arm_c_sourced_bytes,
        pct(s.writer_arm_c_sourced_bytes, s.writer_base_sourced_bytes) - 100.0,
        s.writer_arm_c_double_cmd,
    );
}

fn run_e1(wikidata_path: &Path, tsv_out: Option<&Path>) {
    let blocks = load_wikidata(wikidata_path);
    let mut ws = CellsWorkspace::new();
    let mut out = Vec::new();

    let mut all = CensusStats::default();
    let mut train = CensusStats::default();
    let mut held = CensusStats::default();
    let mut adm_all = CensusStats::default();
    let mut adm_held = CensusStats::default();

    let mut tsv = String::from(
        "block\tsplit\tadmitted\tn\tletters\tcells\tsmall\tlong_unmarked\tmarked\toracle_dup_small\toracle_dup_long\tstep_before_small\tnonconsec_small\tstep_before_long\tnonconsec_long\tmarked_barrier\tdead_twin\tlen_fp_small\tlen_fp_long\tarm_b_small\tarm_c_small\tarm_c_long\tarm_d_long\tbnext_writes\twriter_base_copies\twriter_arm_c_copies\n",
    );

    for blk in &blocks {
        // Verify byte-exact parity against direct LF walk on Arms A, B, C, C+, D!
        let ll = crate::cells_model::column_from_records(&blk.recs, blk.n);
        let expected = direct_lf_invert(&ll, blk.p);

        ws.slots(blk.n, &blk.recs, blk.p, false);
        let ra = ws.induce_baseline();
        out.clear();
        ws.write_owned(ra.word, blk.n, &mut out);
        assert_eq!(out, expected, "E1 Arm A parity mismatch on block {}", blk.id);

        ws.slots(blk.n, &blk.recs, blk.p, true);
        let rb = ws.induce_inline_succ();
        assert_eq!(rb.cells, ra.cells);
        out.clear();
        ws.write_owned(rb.word, blk.n, &mut out);
        assert_eq!(out, expected, "E1 Arm B parity mismatch on block {}", blk.id);

        ws.slots(blk.n, &blk.recs, blk.p, true);
        let rc = ws.induce_succ_generic::<true, false>(false);
        assert_eq!(rc.cells, ra.cells);
        out.clear();
        ws.write_owned_shared(rc.word, blk.n, &mut out);
        assert_eq!(out, expected, "E1 Arm C parity mismatch on block {}", blk.id);

        ws.slots(blk.n, &blk.recs, blk.p, true);
        let rcp = ws.induce_succ_generic::<true, true>(false);
        assert_eq!(rcp.cells, ra.cells);
        out.clear();
        ws.write_owned_shared(rcp.word, blk.n, &mut out);
        assert_eq!(
            out, expected,
            "E1 Arm C+ parity mismatch on block {}",
            blk.id
        );

        ws.slots(blk.n, &blk.recs, blk.p, true);
        let rd = ws.induce_succ_generic::<false, false>(false);
        assert_eq!(rd.cells, ra.cells);
        out.clear();
        ws.write_owned_shared(rd.word, blk.n, &mut out);
        assert_eq!(out, expected, "E1 Arm D parity mismatch on block {}", blk.id);

        let st = census_block(blk);
        assert_eq!(
            st.dup_other_live_small, 0,
            "Wikidata block {} violated successor contiguity (small)",
            blk.id
        );
        assert_eq!(
            st.dup_other_live_long, 0,
            "Wikidata block {} violated successor contiguity (long)",
            blk.id
        );

        let split = if blk.id < 117 { "train" } else { "heldout" };
        tsv.push_str(&format!(
            "{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\n",
            blk.id,
            split,
            u8::from(blk.admitted),
            blk.n,
            st.letters,
            st.cells_total,
            st.cells_small,
            st.cells_long_unmarked,
            st.cells_marked,
            st.oracle_dup_small,
            st.oracle_dup_long,
            st.dup_step_before_small,
            st.dup_nonconsec_succ_small,
            st.dup_step_before_long,
            st.dup_nonconsec_succ_long,
            st.dup_marked_barrier_small + st.dup_marked_barrier_long,
            st.dup_dead_twin_small + st.dup_dead_twin_long,
            st.len_filter_fp_small,
            st.len_filter_fp_long,
            st.arm_b_hits_small,
            st.arm_c_hits_small,
            st.arm_c_hits_long,
            st.arm_d_hits_long,
            st.bnext_writes_total,
            st.writer_base_copies,
            st.writer_arm_c_copies,
        ));

        all.add_assign(&st);
        if blk.id < 117 {
            train.add_assign(&st);
        } else {
            held.add_assign(&st);
        }
        if blk.admitted {
            adm_all.add_assign(&st);
            if blk.id >= 117 {
                adm_held.add_assign(&st);
            }
        }
    }

    println!("E1 PARITY: 233/233 Wikidata blocks BYTE-EXACT across Arms A, B, C, C+, D (0 mismatches); dup_other_live == 0 on 233/233 blocks.");
    print_summary("ALL 233 WIKIDATA BLOCKS", &all);
    print_summary("TRAIN 117 BLOCKS [0..117)", &train);
    print_summary("HELD-OUT 116 BLOCKS [117..233)", &held);
    print_summary("CELLS-ADMITTED ALL", &adm_all);
    print_summary("CELLS-ADMITTED HELD-OUT", &adm_held);

    if let Some(p) = tsv_out {
        std::fs::write(p, tsv).expect("write TSV");
        println!("Wrote per-block census TSV to {}", p.display());
    }
}

#[derive(Default, Clone, Copy)]
struct TimingAcc {
    slots_ns: u128,
    induce_ns: u128,
    write_ns: u128,
    cells: u64,
    fold: u64,
}

fn time_slice(blocks: &[BlockInput], reps: usize, label: &str) {
    let mut ws = CellsWorkspace::new();
    let mut out = Vec::with_capacity(1 << 20);
    // Warm up allocations once.
    for b in blocks {
        ws.slots(b.n, &b.recs, b.p, true);
        let r = ws.induce_baseline();
        ws.write_owned(r.word, b.n, &mut out);
    }

    let mut acc_a = TimingAcc::default();
    let mut acc_b = TimingAcc::default();
    let mut acc_c = TimingAcc::default();

    // Interleaved order across reps (ABC, BCA, CAB) to cancel drift.
    for rep in 0..reps {
        let order = match rep % 3 {
            0 => [0, 1, 2],
            1 => [1, 2, 0],
            _ => [2, 0, 1],
        };
        for arm in order {
            for b in blocks {
                let t0 = Instant::now();
                ws.slots(b.n, &b.recs, b.p, arm != 0);
                let t1 = Instant::now();
                let res = match arm {
                    0 => black_box(ws.induce_baseline()),
                    1 => black_box(ws.induce_inline_succ()),
                    _ => black_box(ws.induce_succ_generic::<true, false>(false)),
                };
                let t2 = Instant::now();
                if arm == 2 {
                    ws.write_owned_shared(res.word, b.n, &mut out);
                } else {
                    ws.write_owned(res.word, b.n, &mut out);
                }
                let t3 = Instant::now();
                let chk = black_box(out[0] as u64 ^ out[b.n - 1] as u64 ^ (res.cells as u64));

                let acc = match arm {
                    0 => &mut acc_a,
                    1 => &mut acc_b,
                    _ => &mut acc_c,
                };
                acc.slots_ns += (t1 - t0).as_nanos();
                acc.induce_ns += (t2 - t1).as_nanos();
                acc.write_ns += (t3 - t2).as_nanos();
                acc.cells += res.cells as u64;
                acc.fold = acc.fold.wrapping_mul(31).wrapping_add(chk);
            }
        }
    }
    assert_eq!(acc_a.fold, acc_b.fold);
    assert_eq!(acc_a.fold, acc_c.fold);

    let show = |name: &str, a: TimingAcc, base: TimingAcc| {
        let ind_ms = (a.induce_ns as f64) / (reps as f64) / 1e6;
        let sl_ms = (a.slots_ns as f64) / (reps as f64) / 1e6;
        let wr_ms = (a.write_ns as f64) / (reps as f64) / 1e6;
        let tot_ms = sl_ms + ind_ms + wr_ms;
        let ind_wr_ms = ind_ms + wr_ms;
        let ns_per_cut = (a.induce_ns as f64) / (a.cells as f64);
        let base_ind_ms = (base.induce_ns as f64) / (reps as f64) / 1e6;
        let base_tot_ms =
            ((base.slots_ns + base.induce_ns + base.write_ns) as f64) / (reps as f64) / 1e6;
        let base_ind_wr = ((base.induce_ns + base.write_ns) as f64) / (reps as f64) / 1e6;
        println!(
            "  {name:<28} slots={sl_ms:6.2}ms  induce={ind_ms:6.2}ms ({ns_per_cut:5.2} ns/cut, {:+6.2}%)  write={wr_ms:6.2}ms  ind+wr={ind_wr_ms:6.2}ms ({:+6.2}%)  total={tot_ms:6.2}ms ({:+6.2}%)",
            100.0 * (ind_ms / base_ind_ms - 1.0),
            100.0 * (ind_wr_ms / base_ind_wr - 1.0),
            100.0 * (tot_ms / base_tot_ms - 1.0),
        );
    };

    println!(
        "=== E2 CONTAINER-ONLY INDICATIVE TIMING: {label} ({} blocks, {} interleaved reps) ===",
        blocks.len(),
        reps
    );
    show("Arm A (Baseline)", acc_a, acc_a);
    show("Arm B (Inline <=16B succ)", acc_b, acc_a);
    show("Arm C (Inductive <=16B+>16B)", acc_c, acc_a);
}

fn run_e2(wikidata_path: &Path, reps: usize) {
    let blocks = load_wikidata(wikidata_path);
    let held: Vec<BlockInput> = blocks[117..].to_vec();
    let adm_held: Vec<BlockInput> = blocks[117..]
        .iter()
        .filter(|b| b.admitted)
        .cloned()
        .collect();
    time_slice(&blocks, reps, "ALL 233 BLOCKS");
    time_slice(&held, reps, "HELD-OUT 116 BLOCKS");
    time_slice(&adm_held, reps, "HELD-OUT ADMITTED BLOCKS");
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.len() < 2 {
        eprintln!(
            "usage:\n  build-wikidata WINDOWS_DIR OUT_BZ2\n  e0\n  e1 WIKIDATA_BZ2 [TSV_OUT]\n  e2 WIKIDATA_BZ2 REPS"
        );
        std::process::exit(2);
    }
    match args[1].as_str() {
        "build-wikidata" => {
            build_wikidata(Path::new(&args[2]), Path::new(&args[3]));
        }
        "e0" => {
            let s = witnesses::run_e0();
            println!(
                "E0 PASS: {} total cases (binary={}, ternary={}, random={}), {} cells, 0 byte mismatches across Arms A/B/C/C+/D, dup_other_live=({},{})",
                s.total_cases,
                s.binary_cases,
                s.ternary_cases,
                s.random_cases,
                s.total_cells,
                s.other_live_small,
                s.other_live_long,
            );
            println!(
                "E0 stats: marked_barrier=(small={}, long={}), len_fp=(small={}, long={}), len_ends_fp=(small={}, long={}), len_split_fp_long={}",
                s.marked_barrier_small,
                s.marked_barrier_long,
                s.len_fp_small,
                s.len_fp_long,
                s.len_ends_fp_small,
                s.len_ends_fp_long,
                s.len_split_fp_long,
            );
            if let Some((ll, p)) = s.marked_barrier_witness {
                println!(
                    "E0 marked-barrier witness found: L={:?} p={p}",
                    String::from_utf8_lossy(&ll)
                );
            } else {
                println!("E0 marked-barrier witness: NONE found across all {} cases", s.total_cases);
            }
        }
        "e1" => {
            let tsv = args.get(3).map(|s| Path::new(s.as_str()));
            run_e1(Path::new(&args[2]), tsv);
        }
        "e2" => {
            let reps: usize = args[3].parse().expect("REPS");
            run_e2(Path::new(&args[2]), reps);
        }
        other => {
            eprintln!("unknown subcommand {other}");
            std::process::exit(2);
        }
    }
}
