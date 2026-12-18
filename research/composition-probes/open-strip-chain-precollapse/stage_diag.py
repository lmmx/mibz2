#!/usr/bin/env python3
"""Stage instrumented 1-worker diagnostic copies for stage-level cost attribution
(discovery vs node build vs elimination vs bottom+sealing vs pass1/wire/chase/spell).
Never used for uninstrumented primary timing comparisons."""
import pathlib
import subprocess
import sys

HERE = pathlib.Path(__file__).resolve().parent

DIAG_MOD = """
pub mod oscp_diag {
    use std::sync::atomic::{AtomicU64, Ordering};
    pub static PASS1_NS: AtomicU64 = AtomicU64::new(0);
    pub static STRIP_ORD_NS: AtomicU64 = AtomicU64::new(0);
    pub static DISCOVERY_NS: AtomicU64 = AtomicU64::new(0);
    pub static NODE_BUILD_NS: AtomicU64 = AtomicU64::new(0);
    pub static ELIM_NS: AtomicU64 = AtomicU64::new(0);
    pub static SEAL_NS: AtomicU64 = AtomicU64::new(0);
    pub static WIRE_NS: AtomicU64 = AtomicU64::new(0);
    pub static EDIT_LEN_NS: AtomicU64 = AtomicU64::new(0);
    pub static CHASE_NS: AtomicU64 = AtomicU64::new(0);
    pub static SPELL_CRC_NS: AtomicU64 = AtomicU64::new(0);
    pub static BLOCKS: AtomicU64 = AtomicU64::new(0);
    pub static NODES_SUM: AtomicU64 = AtomicU64::new(0);
    pub static STEPS_SUM: AtomicU64 = AtomicU64::new(0);
    pub static RETAINED_SUM: AtomicU64 = AtomicU64::new(0);

    pub fn add(s: &AtomicU64, dt: std::time::Duration) {
        s.fetch_add(dt.as_nanos() as u64, Ordering::Relaxed);
    }
    pub fn reset() {
        for s in [
            &PASS1_NS, &STRIP_ORD_NS, &DISCOVERY_NS, &NODE_BUILD_NS,
            &ELIM_NS, &SEAL_NS, &WIRE_NS, &EDIT_LEN_NS, &CHASE_NS,
            &SPELL_CRC_NS, &BLOCKS, &NODES_SUM, &STEPS_SUM, &RETAINED_SUM,
        ] {
            s.store(0, Ordering::Relaxed);
        }
    }
    pub fn report(label: &str, out_bytes: usize) {
        let b = out_bytes as f64;
        let ns_b = |s: &AtomicU64| s.load(Ordering::Relaxed) as f64 / b;
        let ms = |s: &AtomicU64| s.load(Ordering::Relaxed) as f64 / 1e6;
        println!(
            "DIAG arm={label} blocks={} retained={} nodes={} steps={} | ms: pass1={:.2} strip_ord={:.2} disc={:.2} build={:.2} elim={:.2} seal={:.2} wire={:.2} edlen={:.2} chase={:.2} spell_crc={:.2} | ns/B: pass1={:.4} disc={:.4} build={:.4} elim={:.4} seal={:.4} wire={:.4} chase={:.4} spell_crc={:.4}",
            BLOCKS.load(Ordering::Relaxed),
            RETAINED_SUM.load(Ordering::Relaxed),
            NODES_SUM.load(Ordering::Relaxed),
            STEPS_SUM.load(Ordering::Relaxed),
            ms(&PASS1_NS), ms(&STRIP_ORD_NS), ms(&DISCOVERY_NS), ms(&NODE_BUILD_NS),
            ms(&ELIM_NS), ms(&SEAL_NS), ms(&WIRE_NS), ms(&EDIT_LEN_NS), ms(&CHASE_NS), ms(&SPELL_CRC_NS),
            ns_b(&PASS1_NS), ns_b(&DISCOVERY_NS), ns_b(&NODE_BUILD_NS), ns_b(&ELIM_NS),
            ns_b(&SEAL_NS), ns_b(&WIRE_NS), ns_b(&CHASE_NS), ns_b(&SPELL_CRC_NS),
        );
    }
}
"""

DIAG_DRIVER = """
use std::time::Instant;
fn main() {
    let args: Vec<String> = std::env::args().collect();
    let corpus = std::fs::read(&args[1]).unwrap();
    let copies: usize = args[2].parse().unwrap();
    let label = &args[3];
    let mut data = Vec::with_capacity(corpus.len() * copies);
    for _ in 0..copies { data.extend_from_slice(&corpus); }
    // Warmup
    let (w, _) = mibz2::placed::contiguous::budget::oscp_attempt(&data, 1).expect("Qbase refused");
    drop(w);
    // 3 reps
    for rep in 0..3 {
        mibz2::oscp_diag::reset();
        let t0 = Instant::now();
        let (out, used) = mibz2::placed::contiguous::budget::oscp_attempt(&data, 1).expect("Qbase refused");
        let api_ms = t0.elapsed().as_secs_f64() * 1e3;
        println!("DIAG_API arm={label} rep={rep} used={used} api_ms={api_ms:.2} out_bytes={}", out.len());
        mibz2::oscp_diag::report(label, out.len());
        drop(out);
    }
}
"""


def sub(text: str, old: str, new: str, label: str) -> str:
    n = text.count(old)
    if n != 1:
        sys.exit(f"stage_diag: expected 1 match for {label}, found {n}")
    return text.replace(old, new, 1)


def main() -> None:
    if len(sys.argv) < 4:
        sys.exit("usage: stage_diag.py <git_pin> <arm: Q|M1|P0|M1P|M1_L12> <dest_dir>")
    pin, arm, dest = sys.argv[1], sys.argv[2], pathlib.Path(sys.argv[3])
    subprocess.run(
        [sys.executable, str(HERE / "stage.py"), pin, arm, str(dest)], check=True
    )
    lib = dest / "src/lib.rs"
    lib.write_text(lib.read_text() + "\n" + DIAG_MOD)

    # Instrument open.rs around pass1, strip_ord, induced, wire
    op = dest / "src/open.rs"
    ot = op.read_text()
    ot = sub(
        ot,
        "        // the walk's buffer, `n` bytes and its copies' 16: the queues' until the walk\n        out.resize(n as usize + INLINE, 0);",
        "        let _t_p1 = std::time::Instant::now();\n        out.resize(n as usize + INLINE, 0);",
        "pass1 start",
    )
    ot = sub(
        ot,
        "        if over || f.m > cap.m || ns > cap.strips {\n            return None;\n        }",
        "        crate::oscp_diag::add(&crate::oscp_diag::PASS1_NS, _t_p1.elapsed());\n        if over || f.m > cap.m || ns > cap.strips {\n            return None;\n        }",
        "pass1 end",
    )
    ot = sub(
        ot,
        "        let all = std::array::from_fn(|a| thin[a] + thick_rows[a]);",
        "        let _t_so = std::time::Instant::now();\n        let all = std::array::from_fn(|a| thin[a] + thick_rows[a]);",
        "strip_ord start",
    )
    ot = sub(
        ot,
        "        let mut cursors = if INDUCE {",
        "        crate::oscp_diag::add(&crate::oscp_diag::STRIP_ORD_NS, _t_so.elapsed());\n        let mut cursors = if INDUCE {",
        "strip_ord end",
    )
    ot = sub(
        ot,
        "        stats.bands = self.bands.len();",
        "        stats.bands = self.bands.len();\n        let _t_wire = std::time::Instant::now();\n        crate::oscp_diag::BLOCKS.fetch_add(1, std::sync::atomic::Ordering::Relaxed);\n        crate::oscp_diag::RETAINED_SUM.fetch_add(stats.retained as u64, std::sync::atomic::Ordering::Relaxed);\n        crate::oscp_diag::NODES_SUM.fetch_add(stats.open_nodes as u64, std::sync::atomic::Ordering::Relaxed);\n        crate::oscp_diag::STEPS_SUM.fetch_add(stats.steps as u64, std::sync::atomic::Ordering::Relaxed);",
        "wire start",
    )
    ot = sub(
        ot,
        "        (stats, mark, bits)\n    }",
        "        crate::oscp_diag::add(&crate::oscp_diag::WIRE_NS, _t_wire.elapsed());\n        (stats, mark, bits)\n    }",
        "wire end",
    )
    op.write_text(ot)

    # Instrument program.rs around edited_length, record (chase), emit (spell+crc)
    pr = dest / "src/open/out_tail_tour/program.rs"
    pt = pr.read_text()
    pt = sub(
        pt,
        "        let Some(end) = interval_rle::edited_length(o, n, m, root, bits) else {",
        "        let _t_el = std::time::Instant::now();\n        let Some(end) = interval_rle::edited_length(o, n, m, root, bits) else {",
        "edlen start",
    )
    pt = sub(
        pt,
        "        if end == 0 || end > 2 * n || o.lens.len() > stop as usize {",
        "        crate::oscp_diag::add(&crate::oscp_diag::EDIT_LEN_NS, _t_el.elapsed());\n        if end == 0 || end > 2 * n || o.lens.len() > stop as usize {",
        "edlen end",
    )
    pt = sub(
        pt,
        "        self.record(&mut o.edges[..m], root, bits, stop, n, pages, scratch)?;",
        "        let _t_ch = std::time::Instant::now();\n        self.record(&mut o.edges[..m], root, bits, stop, n, pages, scratch)?;\n        crate::oscp_diag::add(&crate::oscp_diag::CHASE_NS, _t_ch.elapsed());",
        "chase",
    )
    pt = sub(
        pt,
        "        self.emit(scratch, dst, kernels)",
        "        let _t_sp = std::time::Instant::now();\n        let _res = self.emit(scratch, dst, kernels);\n        crate::oscp_diag::add(&crate::oscp_diag::SPELL_CRC_NS, _t_sp.elapsed());\n        _res",
        "spell_crc",
    )
    pr.write_text(pt)

    # Instrument out_scratch_flat.rs inside induced_out_scratch_flat_with / paired_gap
    osf = dest / "src/open/endpoint/out_scratch_flat.rs"
    xt = osf.read_text()
    if arm == "Q":
        cut = xt.index("fn induced_out_scratch_flat_with")
        head, tail = xt[:cut], xt[cut:]
        tail = sub(tail, "        e.node(0, 0);", "        let _t_nb = std::time::Instant::now();\n        e.node(0, 0);", "Q nb start")
        tail = sub(tail, "        let (mut remaining, mut steps) = (n, 0);", "        crate::oscp_diag::add(&crate::oscp_diag::NODE_BUILD_NS, _t_nb.elapsed());\n        let _t_el = std::time::Instant::now();\n        let (mut remaining, mut steps) = (n, 0);", "Q elim start")
        tail = sub(tail, "        stats.steps = steps;", "        crate::oscp_diag::add(&crate::oscp_diag::ELIM_NS, _t_el.elapsed());\n        let _t_sl = std::time::Instant::now();\n        stats.steps = steps;", "Q seal start")
        tail = sub(tail, "        Some(cursors)", "        crate::oscp_diag::add(&crate::oscp_diag::SEAL_NS, _t_sl.elapsed());\n        Some(cursors)", "Q seal end")
        osf.write_text(head + tail)
    elif arm in ("M1", "M1_L12"):
        cut = xt.index("fn induced_out_scratch_flat_with")
        head, tail = xt[:cut], xt[cut:]
        tail = sub(tail, "            // O(ns) two-pointer exact strip-to-strip match", "            let _t_disc = std::time::Instant::now();\n            // O(ns) two-pointer exact strip-to-strip match", "M1 disc start")
        tail = sub(tail, "                // Domain order with gap merging across dead strips", "                crate::oscp_diag::add(&crate::oscp_diag::DISCOVERY_NS, _t_disc.elapsed());\n                let _t_nb = std::time::Instant::now();\n                // Domain order with gap merging across dead strips", "M1 nb start")
        tail = sub(tail, "                debug_assert_eq!(rem_dom, rem_img);", "                debug_assert_eq!(rem_dom, rem_img);\n                crate::oscp_diag::add(&crate::oscp_diag::NODE_BUILD_NS, _t_nb.elapsed());", "M1 nb end")
        tail = sub(tail, "        let mut steps = 0;", "        let _t_el = std::time::Instant::now();\n        let mut steps = 0;", "M1 elim start")
        tail = sub(tail, "        stats.steps = steps;", "        crate::oscp_diag::add(&crate::oscp_diag::ELIM_NS, _t_el.elapsed());\n        let _t_sl = std::time::Instant::now();\n        stats.steps = steps;", "M1 seal start")
        tail = sub(tail, "        Some(cursors)", "        crate::oscp_diag::add(&crate::oscp_diag::SEAL_NS, _t_sl.elapsed());\n        Some(cursors)", "M1 seal end")
        osf.write_text(head + tail)
    elif arm in ("P0", "M1P"):
        cut = xt.index("fn induced_out_scratch_paired_gap")
        head, tail = xt[:cut], xt[cut:]
        tail = sub(tail, "        a[0..4].fill(0);", "        let _t_nb = std::time::Instant::now();\n        a[0..4].fill(0);", "PG nb start")
        tail = sub(tail, "        let mut steps = 0usize;", "        crate::oscp_diag::add(&crate::oscp_diag::NODE_BUILD_NS, _t_nb.elapsed());\n        let _t_el = std::time::Instant::now();\n        let mut steps = 0usize;", "PG elim start")
        tail = sub(tail, "        stats.steps = steps;", "        crate::oscp_diag::add(&crate::oscp_diag::ELIM_NS, _t_el.elapsed());\n        let _t_sl = std::time::Instant::now();\n        stats.steps = steps;", "PG seal start")
        tail = sub(tail, "        Some(cursors)", "        crate::oscp_diag::add(&crate::oscp_diag::SEAL_NS, _t_sl.elapsed());\n        Some(cursors)", "PG seal end")
        osf.write_text(head + tail)

    (dest / "examples/oscp_diag.rs").write_text(DIAG_DRIVER)
    print(f"staged instrumented {pin} arm={arm} into {dest}")


if __name__ == "__main__":
    main()
