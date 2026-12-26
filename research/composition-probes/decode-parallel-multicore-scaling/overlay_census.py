#!/usr/bin/env python3
"""Create a temporary instrumented copy of src/placed/contiguous.rs in a scratch
build dir (never modifying the repo checkout) to measure:
  1. Per-block census: idx, span_bits, level, out_len, is_prog, plan_ns, finish_ns,
     live_bytes, cap_bytes (pre + runs + program vecs).
  2. Outside-epoch phase timings on decode_parallel_direct (candidates, Decode::new,
     budget, try_zeroed, epoch, valid, drop(carry), shrink_to_fit).
"""

import shutil
import sys
from pathlib import Path

src_root = Path(sys.argv[1]).resolve()
dst_root = Path(sys.argv[2]).resolve()

if dst_root.exists():
    shutil.rmtree(dst_root)
dst_root.mkdir(parents=True)

for item in ("Cargo.toml", "Cargo.lock", "rust-toolchain.toml", ".cargo", "src"):
    p = src_root / item
    if p.is_dir():
        shutil.copytree(p, dst_root / item)
    elif p.exists():
        shutil.copy2(p, dst_root / item)

# Expose simple live/cap helper on Program
prog_rs = dst_root / "src/open/out_tail_tour/program.rs"
pt = prog_rs.read_text()
needle = "    pub(crate) fn reset(&mut self) {"
add_methods = """    pub(crate) fn live_and_cap_bytes(&self) -> (usize, usize) {
        let live = self.segments.len() * std::mem::size_of::<(u16, u16, u16)>()
            + self.slots.len() * INLINE
            + self.widths.len()
            + self.long.len()
            + self.arena.next_page.len() * 2;
        let cap = self.segments.capacity() * std::mem::size_of::<(u16, u16, u16)>()
            + self.slots.capacity() * INLINE
            + self.widths.capacity()
            + self.long.capacity()
            + self.arena.next_page.capacity() * 2;
        (live, cap)
    }

    pub(crate) fn reset(&mut self) {"""
assert needle in pt, "Program::reset not found"
prog_rs.write_text(pt.replace(needle, add_methods, 1))

# Patch contiguous.rs to expose census_blocks(data, workers) returning TSV + phase timings
cont_rs = dst_root / "src/placed/contiguous.rs"
ct = cont_rs.read_text()

census_fn = """
#[doc(hidden)]
pub fn census_blocks(data: &[u8], workers: usize) -> String {
    use std::fmt::Write as _;
    use std::time::Instant;

    let t0 = Instant::now();
    let bits = candidates(data, workers.clamp(1, MAX_WORKERS)).expect("candidates");
    let t_cand = t0.elapsed();

    let t1 = Instant::now();
    let mut decode = Decode::new(data, &bits, 1).expect("decode new");
    let t_new = t1.elapsed();

    let t2 = Instant::now();
    let mut dst = crate::demand_zero::try_zeroed(
        bits.len().saturating_mul(PER_BLOCK).min(MAX_OUTPUT),
    )
    .expect("try_zeroed");
    let t_zero = t2.elapsed();

    let mut dec = Decoder::default();
    let mut buf = Buffer::default();
    let eof = (data.len() as u64) * 8;
    let mut out = String::new();
    writeln!(
        out,
        "idx\\tspan_bits\\tlevel\\tout_len\\tis_prog\\tplan_ns\\tfinish_ns\\tlive_bytes\\tcap_bytes\\tpre_live\\tpre_cap\\tprog_live\\tprog_cap\\truns_len"
    )
    .unwrap();
    let mut at = 0usize;
    let mut t_plan_tot = 0u128;
    let mut t_fin_tot = 0u128;
    let mut plans = Vec::with_capacity(bits.len());
    for i in 0..bits.len() {
        let start = bits[i];
        let end = bits.get(i + 1).copied().unwrap_or(eof);
        let span_bits = end - start;
        let level = decode.levels[i];
        let tp = Instant::now();
        let plan = dec.plan(data, start, level, &mut buf, decode.k).expect("plan");
        let p_ns = tp.elapsed().as_nanos();
        t_plan_tot += p_ns;

        let is_prog = {
            #[cfg(feature = "out-scratch-flat")]
            { buf.program.as_ref().is_some_and(|p| p.len != 0) }
            #[cfg(not(feature = "out-scratch-flat"))]
            { false }
        };
        let (prog_live, prog_cap) = {
            #[cfg(feature = "out-scratch-flat")]
            {
                if is_prog {
                    buf.program.as_ref().unwrap().live_and_cap_bytes()
                } else {
                    (0, 0)
                }
            }
            #[cfg(not(feature = "out-scratch-flat"))]
            { (0, 0) }
        };
        let pre_live = buf.pre.len();
        let pre_cap = buf.pre.capacity();
        let runs_len = buf.runs.len();
        let runs_live = runs_len * std::mem::size_of::<Run>();
        let runs_cap = buf.runs.capacity() * std::mem::size_of::<Run>();
        let live_bytes = pre_live + runs_live + prog_live;
        let cap_bytes = pre_cap + runs_cap + prog_cap;

        let tf = Instant::now();
        let crc = buf.finish(&mut dst[at..at + plan.len], decode.k).expect("finish");
        let f_ns = tf.elapsed().as_nanos();
        t_fin_tot += f_ns;
        assert_eq!(crc, plan.crc);
        at += plan.len;
        plans.push(Some(plan));
        writeln!(
            out,
            "{i}\\t{span_bits}\\t{level}\\t{}\\t{}\\t{p_ns}\\t{f_ns}\\t{live_bytes}\\t{cap_bytes}\\t{pre_live}\\t{pre_cap}\\t{prog_live}\\t{prog_cap}\\t{runs_len}",
            plan.len,
            usize::from(is_prog),
        )
        .unwrap();
    }

    let tv = Instant::now();
    assert!(valid(data, &bits, &plans));
    let t_valid = tv.elapsed();

    let td = Instant::now();
    drop(dec);
    drop(buf);
    let t_drop = td.elapsed();

    let ts = Instant::now();
    dst.truncate(at);
    dst.shrink_to_fit();
    let t_shrink = ts.elapsed();

    eprintln!(
        "PHASE_MS candidates={:.3} decode_new={:.3} try_zeroed={:.3} sum_plan={:.3} sum_finish={:.3} valid={:.3} drop_1dec_1buf={:.3} shrink_to_fit={:.3} blocks={} out_bytes={}",
        t_cand.as_secs_f64() * 1e3,
        t_new.as_secs_f64() * 1e3,
        t_zero.as_secs_f64() * 1e3,
        t_plan_tot as f64 / 1e6,
        t_fin_tot as f64 / 1e6,
        t_valid.as_secs_f64() * 1e3,
        t_drop.as_secs_f64() * 1e3,
        t_shrink.as_secs_f64() * 1e3,
        bits.len(),
        at,
    );
    out
}
"""
cont_rs.write_text(ct + "\n" + census_fn)

# Also add tiny example driver
ex_dir = dst_root / "examples"
ex_dir.mkdir(exist_ok=True)
(ex_dir / "direct_census.rs").write_text(
"""use std::env;
use std::fs;
use std::time::Instant;

fn main() {
    let args: Vec<String> = env::args().collect();
    let path = &args[1];
    let mode = args.get(2).map(|s| s.as_str()).unwrap_or("census");
    let workers: usize = args.get(3).and_then(|s| s.parse().ok()).unwrap_or(10);
    let data = fs::read(path).expect("read");
    if mode == "census" {
        print!("{}", mibz2::placed::contiguous::census_blocks(&data, workers));
    } else if mode == "direct" {
        let reps: usize = args.get(4).and_then(|s| s.parse().ok()).unwrap_or(1);
        for r in 0..reps {
            let t = Instant::now();
            let (out, fb) = mibz2::placed::contiguous::decode_direct_within(
                &data,
                workers,
                mibz2::placed::contiguous::MAX_OUTPUT_BYTES,
                mibz2::placed::contiguous::MAX_OUTPUT_BYTES,
            )
            .expect("decode");
            let dt = t.elapsed().as_secs_f64() * 1e3;
            let td = Instant::now();
            let len = out.len();
            drop(out);
            let dd = td.elapsed().as_secs_f64() * 1e3;
            eprintln!("rep={r} workers={workers} len={len} fb={fb} call_ms={dt:.3} drop_ms={dd:.3}");
        }
    }
}
"""
)

# Make Cargo.toml drop other examples so compile is instant
cargo = dst_root / "Cargo.toml"
ctext = cargo.read_text()
# Just ensure lib + our example compile without pulling unrelated targets
print(f"Prepared census crate at {dst_root}")
