"""Wire the addressed spelling overlay into the pinned OSF worker."""
from pathlib import Path

HERE = Path(__file__).resolve().parent


def edit(dst, arm, audit):
    from build import replace
    if arm != "A":
        raise ValueError(arm)
    kernel = dst / "src/open.rs"
    tour = dst / "src/open/out_tail_tour.rs"
    seal = dst / "src/open/endpoint/out_scratch_flat.rs"
    # Opt in at the actual OpenCells entry, including during cargo test.
    # Other kernels (in particular the differential construction oracles)
    # expect the original inline16/lens layout.
    replace(kernel, "pub struct Kernel {", """pub struct Kernel {
    permit_addresses: bool,
    addressed: bool,""")
    replace(kernel, "            let ran = self.open.try_run_with::<true, true>(",
            """            self.open.permit_addresses = true;
            let ran = self.open.try_run_with::<true, true>(""")
    replace(kernel, """        self.spelling.clear();
        if INDUCE && n >= 65_536 {""", """        if !self.addressed || !INDUCE {
            self.spelling.clear();
        }
        self.addressed = false;
        if INDUCE && !self.permit_addresses && n >= 65_536 {""")
    replace(kernel, "let wide = self.lens.len() - 1", "let wide = !self.addressed && self.lens.len() - 1")
    replace(kernel, "let xor = !lanes::fits(", "let xor = !self.addressed && !lanes::fits(")
    walk = "    fn walk(&mut self, n: usize, m: usize, mark: u32, bits: u32, out: &mut Vec<u8>) {"
    replace(kernel, walk, walk + """
        if self.addressed {
            self.tour.walk_addresses(&mut self.edges[..m], mark, bits, &self.spelling, n, out);
            return;
        }""")
    anchor = "        let (live, tail) = arena.split_at_mut(live_nodes_words);"
    replace(seal, anchor, anchor + """
        if self.permit_addresses {
            if let Some(cursors) = seal_addresses::<L>(
                live, &tape, bands, spelling, thin, stats.retained, n,
            ) {
                self.addressed = true;
                return Some(cursors);
            }
            bands.clear();
            spelling.clear();
        }""")
    with seal.open("a") as f:
        f.write((HERE / "seal.rs").read_text())
    replace(tour, "try_walk_out_u16_v2::<false>(", "try_walk_out_u16_v2::<false, false>(")
    replace(tour, "fn try_walk_out_u16_v2<const FLAT_LONG: bool>(",
            "fn try_walk_out_u16_v2<const FLAT_LONG: bool, const ADDRESSED: bool>(")
    anchor = "        let back_top = n - tape_bytes;"
    replace(tour, anchor, anchor + """
        if ADDRESSED {
            self.spell_addresses(
                &path, &seg_head, &seg_tail, &seg_tail_len, back_top, long, n, out, links,
            );
            return true;
        }""")
    with tour.open("a") as f:
        f.write((HERE / "spell.rs").read_text())
    if audit:
        replace(seal, "    (emitted == u64::from(n)).then_some(cursors)",
                """    if emitted == u64::from(n) {
        eprintln!("address {n} {m} {end_book} {}", bands.len());
    }
    (emitted == u64::from(n)).then_some(cursors)""")
        replace(tour, "        // Off-cycle", '        eprintln!("scalar {n}");\n        // Off-cycle')
        replace(tour, "                    // Transactional", """                    eprintln!("evac {n} {d} {}", n - top);
                    // Transactional""")
