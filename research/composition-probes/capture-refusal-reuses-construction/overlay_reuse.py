#!/usr/bin/env python3
"""overlay_reuse.py TREE: after ../open-admission-recrossover/overlay.py, add the switchable reuse arm,
a count of constructions and the reason of every refusal. Throwaway v0.5.35 trees only."""
import pathlib
import sys

tree = pathlib.Path(sys.argv[1])


def sub(rel, pairs):
    p = tree / rel
    t = p.read_text()
    for old, new, n in pairs:
        assert t.count(old) == n, (rel, t.count(old), old[:70])
        t = t.replace(old, new)
    p.write_text(t)


sub("src/open/interval_rle.rs", [
    ("    if !o.rle_meta.valid || o.predecessor.is_some() || !o.extra.is_empty() || n < 5 || m < 96 {\n        return None;",
     "    if !o.rle_meta.valid || o.predecessor.is_some() || !o.extra.is_empty() || n < 5 || m < 96 {\n        crate::adm::why(if !o.rle_meta.valid { 7 } else { 8 });\n        return None;", 1),
    ("                            if hits.len() >= 4096 {\n                                return None;",
     "                            if hits.len() >= 4096 {\n                                crate::adm::why(5);\n                                return None;", 2),
    ("            if hits.len() >= 4096 {\n                return None;",
     "            if hits.len() >= 4096 {\n                crate::adm::why(5);\n                return None;", 1),
    ("    if decline_reason != 0 {\n        return None;",
     "    if decline_reason != 0 {\n        crate::adm::why(decline_reason);\n        return None;", 1),
    ("    if decline_reason != 0 {\n        for", "    if decline_reason != 0 {\n        crate::adm::why(decline_reason);\n        for", 1),
])
sub("src/open/out_tail_tour/program.rs", [
    ("            debug_assert_eq!((o.lens.len(), o.spelling.len()), (codes, spelled));\n            return None;",
     "            debug_assert_eq!((o.lens.len(), o.spelling.len()), (codes, spelled));\n            self.pristine = true;\n            return None;", 1),
    ("    pub(crate) len: usize,\n", "    pub(crate) len: usize,\n    /// the last refusal left the construction whole\n    pub(crate) pristine: bool,\n", 1),
    ("        self.len = 0;\n", "        self.len = 0;\n        self.pristine = false;\n", 1),
])
sub("src/open.rs", [
    ("        let captured = plan.capture(&mut self.open, n, stats.retained, root, bits, scratch);\n        if captured.is_some() {",
     """        crate::adm::BUILT.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        plan.pristine = false;
        let captured = plan.capture(&mut self.open, n, stats.retained, root, bits, scratch);
        if captured.is_none() && plan.pristine && crate::adm::reuse() {
            let o = &mut self.open;
            *reused = match o.tour.try_walk_settle(
                &mut o.edges[..stats.retained],
                o.predecessor.is_none() && o.extra.is_empty(),
                root, bits, &o.inline16, &o.lens, &o.spelling, n, work, rle_runs, k,
            ) {
                out_tail_tour::SettleOutcome::Finished(crc) => Some(crate::bwt::RunsInvertResult::FinishedCrc(crc)),
                out_tail_tour::SettleOutcome::RetryFromRuns => None,
                out_tail_tour::SettleOutcome::NotApplied => {
                    o.walk(n, stats.retained, root, bits, work);
                    Some(crate::bwt::RunsInvertResult::Inverted)
                }
            };
            // the block is in the construction's own buffer: hand it over
            std::mem::swap(work, scratch);
        }
        if captured.is_some() {""", 1),
    ("        plan: &mut Program,\n        k: Kernels,\n    ) -> Option<usize> {",
     "        plan: &mut Program,\n        k: Kernels,\n        rle_runs: &mut Vec<crate::rle::Run>,\n        reused: &mut Option<crate::bwt::RunsInvertResult>,\n    ) -> Option<usize> {", 1),
    ("                if let Some((_stats, settled)) = self.open.try_run_with_settle::<true, true>(",
     "                crate::adm::BUILT.fetch_add(1, std::sync::atomic::Ordering::Relaxed);\n                if let Some((_stats, settled)) = self.open.try_run_with_settle::<true, true>(", 1),
])
sub("src/placed/contiguous.rs", [
    ("            if n >= 65_536 {\n", "            let mut reused = None;\n            if n >= 65_536 {\n", 1),
    (".try_program(&s.runs, n, ptr, &mut s.rle, &mut buf.pre, program, k)",
     ".try_program(&s.runs, n, ptr, &mut s.rle, &mut buf.pre, program, k, &mut buf.runs, &mut reused)", 1),
    ("            match s\n                .inverse\n                .invert_and_unrle_runs(&s.runs, n, ptr, &mut buf.pre, &mut buf.runs, k)\n            {",
     "            let done = match reused {\n                Some(r) => r,\n                None => s\n                    .inverse\n                    .invert_and_unrle_runs(&s.runs, n, ptr, &mut buf.pre, &mut buf.runs, k),\n            };\n            match done {", 1),
])
print("reuse arm added", tree)
p = tree / "src/open/interval_rle.rs"
s = p.read_text()
assert s.count("hits.len() < 4096") == 1 and s.count("hits.len() >= 4096") == 3
p.write_text(s.replace("hits.len() < 4096", "hits.len() < crate::adm::hits()")
             .replace("hits.len() >= 4096", "hits.len() >= crate::adm::hits()"))
