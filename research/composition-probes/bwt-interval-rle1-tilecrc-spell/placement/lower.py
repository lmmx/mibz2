"""Turn the original interval calculation into an owned result with no decoder TLS."""
from pathlib import Path
import shutil

HERE = Path(__file__).resolve().parent


def replace_range(text, start, stop, replacement):
    a = text.index(start)
    b = text.index(stop, a)
    return text[:a] + replacement + text[b:]


def edited_length(src):
    # Retain the actual #3481 tests and edits, remove both supplied-data
    # branches and the irreversible spelling step. On any refusal the pool
    # reconstructs from the unchanged run records. No partially edited
    # dictionary is used as a fallback.
    f = src / "open/interval_rle.rs"
    t = f.read_text()
    t = replace_range(t, "pub(super) fn try_pre_tour_rle1(",
                      "    if !o.rle_meta.valid", """pub(super) fn edited_length(
    o: &mut Kernel, n: usize, m: usize, mark: u32, bits: u32,
) -> Option<usize> {
""")
    t = replace_range(t, "    let use_oracle = ", "        // 1. Mass check", "    {\n")
    t = replace_range(t, "            if decline_reason == 0\n                && ORACLE_TRAINING",
                      "    if let Some(t) = t0", "        }\n    }\n\n")
    t = t[:t.index("    // 7. Run OSF tour")] + "    Some(final_n)\n}\n"
    a = t.index("pub(super) fn edited_length(")
    t = t[:a] + t[a:].replace("return false;", "return None;")
    # The new pending-job path is deliberately narrow. Decline very
    # high edit densities and large expansions before growing a word.
    t = t.replace("    while i < slice.len() {",
                  "    while i < slice.len() && hits.len() < 4096 {")
    for name in ["sb", "ib"]:
        before = f"for row in {name}.dst..{name}.dst + {name}.span {{"
        assert t.count(before) == 1
        t = t.replace(before, before + "\n                            if hits.len() >= 4096 { return None; }")
    t = t.replace("            hits.sort_unstable();",
                  "            if hits.len() >= 4096 { return None; }\n            hits.sort_unstable();")
    t = t.replace("            o.rle_meta.edit_buf.resize(new_len, h.letter);",
                  "            if new_len > 2 * n { return None; }\n            o.rle_meta.edit_buf.resize(new_len, h.letter);")
    # No training, block-key lookup, or TLS entry point for this receiver.
    t = replace_range(t, "// Thread-local block handoff", "pub struct CensusStats {",
                      "// Metadata flags are always earned on these builds.\npub(crate) fn is_training() -> bool { false }\n#[derive(Default)]\n")
    f.write_text(t)


def apply(src, arm, change, suffix):
    assert arm in ("E", "Q", "T")
    edited_length(src)
    o = src / "open.rs"
    t = o.read_text()
    t = replace_range(t, "        #[cfg(all(feature = \"out-scratch-flat\", any(arm_g_crc",
                      "        #[cfg(feature = \"out-scratch-flat\")]\n        if self.tour.try_walk(", "")
    o.write_text(t)
    sub = src / "open/out_tail_tour"
    sub.mkdir()
    shutil.copy2(HERE / "program.rs", sub / "program.rs")
    (sub / "program").mkdir()
    shutil.copy2(HERE / "checks.rs", sub / "program/checks.rs")
    suffix(sub / "program.rs", "#[cfg(test)] mod checks;")
    suffix(src / "open/out_tail_tour.rs", "pub(crate) mod program;")
    suffix(o, """
pub(crate) use out_tail_tour::program::Program;

impl OpenCellsOf<false> {
    pub(crate) fn try_program(
        &mut self, runs: &Runs, n: usize, p: u32, work: &mut Vec<u8>, scratch: &mut Vec<u8>,
        plan: &mut Program, k: Kernels,
    ) -> Option<usize> {
        let recs = runs.records();
        let cap = Self::cap(recs.len(), n, p)?;
        if cap.m != u32::MAX && !crate::cells::lazy_counts_admit(recs.len(), n)
            && !within_cap(recs, p, LIMIT, cap) {
            return None;
        }
        let build = if cfg!(materialize) { &mut *scratch } else { work };
        let (stats, root, bits) = self.open.construct_capped::<true,true>(
            recs, records_injective(recs), n as u32, p, LIMIT, cap, build)?;
        plan.capture(&mut self.open, n, stats.retained, root, bits, scratch, k)
    }
}
""")
    c = src / "placed/contiguous.rs"
    change(c, "struct Buffer {", "struct Buffer {\n    program: Option<Box<crate::open::Program>>,")
    change(c, "        let ptr = b.orig_ptr;", """        if let Some(prog) = buf.program.as_mut() {
            prog.reset();
        }
        let ptr = b.orig_ptr;""")
    change(c, "            buf.pre.reserve(n.saturating_sub(buf.pre.len()));",
           """            if cfg!(materialize) {
                buf.pre.reserve(n.saturating_sub(buf.pre.len()));
            }
            if n >= 65_536 {
                let program = buf.program.get_or_insert_with(Box::default);
                if let Some(len) = s.inverse.try_program(&s.runs, n, ptr, &mut s.rle, &mut buf.pre, program, k) {
                    self.syms = b.syms;
                    return Some(Plan { end: br.bit_pos(), level, len, crc: b.crc });
                }
                #[cfg(placement_audit)]
                crate::placement_probe::DECLINES.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
            }
            if !cfg!(materialize) {
                buf.pre.reserve(n.saturating_sub(buf.pre.len()));
            }""")
    change(c, "        // A literal block is already contiguous.",
           """        if let Some(prog) = &self.program {
            if prog.len != 0 {
                return prog.finish(&self.pre, dst, k);
            }
        }
        // A literal block is already contiguous.""")
    change(c, "                    st.plans[i] = Some(plan);",
           """                    #[cfg(placement_audit)]
                    {
                        use std::sync::atomic::Ordering::Relaxed;
                        use crate::placement_probe::{PEAK_JOB, PEAK_BUFFERS};
                        let spare = |b: &Buffer| b.program.as_ref().map_or(0, |p| {
                            std::mem::size_of::<crate::open::Program>() + p.spare()
                        });
                        let pending = st.pending.iter().flatten().chain(st.free.iter());
                        let extra = spare(&buf);
                        PEAK_JOB.fetch_max(extra, Relaxed);
                        PEAK_BUFFERS.fetch_max(extra + pending.map(spare).sum::<usize>(), Relaxed);
                    }
                    st.plans[i] = Some(plan);""")
