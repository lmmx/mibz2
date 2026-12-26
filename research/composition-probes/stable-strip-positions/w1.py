"""W1. In a pinned export, change only the direct route to order-based RLE1 search."""
from pathlib import Path

HERE = Path(__file__).resolve().parent


def apply(src, change):
    open_rs = "src/open.rs"
    tour = "src/open/out_tail_tour/program.rs"
    edit = "src/open/interval_rle.rs"
    # Reuse the existing 257 entries to address all *original* bands by byte.
    old = """        stats.table_bytes = 4 * m as usize;
        wire_fwd_edges::<CHUNK, STRIDE>(
            out,
            &r.queues.spill,"""
    change(src, open_rs, old, """        stats.table_bytes = 4 * m as usize;
        // One cursor per byte. Every band consumes at least one rank, so
        // these indices fit u32. No AA summary is needed while wiring.
        for (slot, &start) in self.rle_meta.aa_band_starts.iter_mut().zip(&cursors) {
            *slot = start as u32;
        }
        self.rle_meta.aa_band_starts[256] = self.bands.len() as u32;
        self.rle_meta.enabled = false;
        wire_fwd_edges::<CHUNK, STRIDE>(
            out,
            &r.queues.spill,""")
    # The direct call site and older call site choose separate monomorphisations.
    old = "let captured = plan.capture(&mut self.open, n, stats.retained, root, bits, scratch);"
    path = src / open_rs
    text = path.read_text()
    assert text.count(old) == 2
    before, after = text.split("    pub(crate) fn try_program_ranks(")
    assert before.count(old) == after.count(old) == 1
    path.write_text(before.replace("plan.capture(", "plan.capture::<false>(") +
                    "    pub(crate) fn try_program_ranks(" +
                    after.replace("plan.capture(", "plan.capture::<true>("))
    change(src, tour, "pub(in crate::open) fn capture(",
           "pub(in crate::open) fn capture<const ORDERED: bool>(")
    change(src, tour, "interval_rle::edited_length(o, n, m, root, bits)",
           "interval_rle::edited_length::<ORDERED>(o, n, m, root, bits)")
    change(src, edit, "pub(super) fn edited_length(",
           "pub(super) fn edited_length<const ORDERED: bool>(")
    change(src, edit, """                let hi1 = ret_start[a + 1];
                // Find J(a, 2)""", """                let hi1 = ret_start[a + 1];
                if ORDERED && lo1 == hi1 {
                    continue;
                }
                // Find J(a, 2)""")
    change(src, edit, """                if aa_bands[s1 - 1].y_last < lo2 || aa_bands[s0].y_first >= hi2 {""",
           """                if !ORDERED
                    && (aa_bands[s1 - 1].y_last < lo2 || aa_bands[s0].y_first >= hi2)
                {""")
    marker = "                // Intersect aa_bands[s0..s1]"
    change(src, edit, marker, (HERE / "w1.rs").read_text() + marker)
