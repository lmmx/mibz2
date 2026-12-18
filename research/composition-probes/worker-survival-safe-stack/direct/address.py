"""Wire the addressed spelling overlay into the pinned OSF worker."""
from pathlib import Path

HERE = Path(__file__).resolve().parent


def edit(dst, arm, audit):
    from build import replace
    if arm not in ("A", "B", "C"):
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
    if arm in ("B", "C"):
        ordinal(replace, seal, tour)
    if arm == "C":
        project(replace, seal, tour, audit)
    if audit:
        replace(seal, "    (emitted == u64::from(n)).then_some(cursors)",
                """    if emitted == u64::from(n) {
        eprintln!("address {n} {m} {end_book} {}", bands.len());
    }
    (emitted == u64::from(n)).then_some(cursors)""")
        replace(tour, "        // Off-cycle", '        eprintln!("scalar {n}");\n        // Off-cycle')
        replace(tour, "                    // Transactional", """                    eprintln!("evac {n} {d} {}", n - top);
                    // Transactional""")


def ordinal(replace, seal, tour):
    # Each descriptor fits in one u32 since an even offset in 128 KiB
    # needs 16 bits. The upper 16 bits are length minus one. These are
    # ordinal references with no short/long split and no hash.
    replace(seal, """/// Consume only the final, live first-return strings. In the nonliteral
/// alphabet, the code minus 256 *is* the record offset in octets of eight
/// bytes. Two little-endian bytes give the extra spelling beyond a singleton.""",
            "/// Pack a word's even address and its length minus one into one u32.")
    replace(seal, "    let mut end_book = 0usize;", """    let mut end_book = 4096 * 4usize;
    let mut refs = 0usize;""")
    replace(seal, """                let code = 256 + (at / 8) as u32;
                if code >= stop || wlen > usize::from(u16::MAX) || at + wlen + 3 + 64 > BOOK {
                    return None;
                }
                let record = &mut book[at..at + wlen + 3];
                record[..2].copy_from_slice(&(wlen as u16).to_le_bytes());
                record[2..wlen + 2].copy_from_slice(tape.bytes(p, wlen));
                record[wlen + 2] = a as u8;
                end_book = (at + wlen + 3 + 7) & !7;""",
            """                let code = 256 + refs as u32;
                if refs >= 4096 || code >= stop || wlen > 65535 || at + wlen + 1 + 64 > BOOK {
                    return None;
                }
                let meta = ((wlen as u32) << 16) | (at / 2) as u32;
                book[refs * 4..refs * 4 + 4].copy_from_slice(&meta.to_le_bytes());
                refs += 1;
                let record = &mut book[at..at + wlen + 1];
                record[..wlen].copy_from_slice(tape.bytes(p, wlen));
                record[wlen] = a as u8;
                end_book = (at + wlen + 2) & !1;""")
    replace(tour, """    let at = usize::from(code - 256) * 8;
    let len = u16::from_le_bytes(book[at..at + 2].try_into().unwrap());
    (at + 2, 1 + usize::from(len))""",
            """    let at = usize::from(code - 256) * 4;
    let meta = u32::from_le_bytes(book[at..at + 4].try_into().unwrap());
    (((meta as usize) & 0xffff) * 2, 1 + (meta >> 16) as usize)""")
    replace(tour, """            if len <= INLINE {
                dst[at..at + INLINE].copy_from_slice(&book[p..p + INLINE]);""",
            """            if len <= 64 && at + 64 <= dst.len() {
                dst[at..at + 64].copy_from_slice(&book[p..p + 64]);""")


def project(replace, seal, tour, audit):
    replace(seal, "if refs >= 4096", "if refs >= 3840")
    replace(tour, "        if max_pages >= usize::from(NONE_PAGE) || max_pages * U16_PAGE_BYTES > n {",
            """        let stride = if ADDRESSED { PROJECTED_PAGE } else { U16_PAGE_BYTES };
        if max_pages >= usize::from(NONE_PAGE) || max_pages * stride > n {""")
    replace(tour, "let tape_bytes = num_pages * U16_PAGE_BYTES;", "let tape_bytes = num_pages * stride;")
    replace(tour, "let phase1 = self.run_out_u16_v2(", "let phase1 = self.run_out_u16_v2::<ADDRESSED>(")
    replace(tour, "fn run_out_u16_v2(", "fn run_out_u16_v2<const PROJECT: bool>(")
    replace(tour, """                let base = page_start(n, tpage, U16_PAGE_BYTES) + tlen * 2;
                if len == QUANTUM {
                    write_u16_quantum32(&mut out[base..base + 64], &batch[lane]);
                } else {
                    write_u16_slice_le(&mut out[base..base + len * 2], &batch[lane][..len]);
                }""",
            """                if PROJECT {
                    let base = page_start(n, tpage, PROJECTED_PAGE) + tlen * 3 / 2;
                    project_quantum(&mut out[base..base + 48], &batch[lane]);
                } else {
                    let base = page_start(n, tpage, U16_PAGE_BYTES) + tlen * 2;
                    if len == QUANTUM {
                        write_u16_quantum32(&mut out[base..base + 64], &batch[lane]);
                    } else {
                        write_u16_slice_le(&mut out[base..base + len * 2], &batch[lane][..len]);
                    }
                }""")
    prefix, tail = tour.read_text().split("/// Input pages are independent")
    assert tail.count("#[inline(always)]\nfn read_code") == 1
    tail = tail.split("#[inline(always)]\nfn read_code")[0]
    tail = tail.replace("U16_PAGE_BYTES", "PROJECTED_PAGE")
    tour.write_text(prefix + "/// Input pages are independent" + tail + (HERE / "project.rs").read_text())
    replace(tour, "        for &seg in path {", "        for (idx, &seg) in path.iter().enumerate() {")
    replace(tour, "                let base = page_start(n, p, PROJECTED_PAGE);",
            """                let first_unread = p;
                let base = page_start(n, p, PROJECTED_PAGE);""")
    replace(tour, """                    for (w, b) in links.iter_mut().zip(out[top..n].chunks_exact(4)) {
                        *w = u32::from_le_bytes(b.try_into().unwrap());
                    }""",
            """                    // Keep each page's physical index. Only the unread
                    // suffix of the logical path will ever be referenced.
                    for &s in &path[idx..] {
                        let mut q = if s == seg { first_unread } else { head[s] };
                        while q != NONE_PAGE {
                            let from = page_start(n, q, PROJECTED_PAGE);
                            let to = (from - top) / 4;
                            for (w, b) in links[to..].iter_mut().zip(
                                out[from..from + PROJECTED_PAGE].chunks_exact(4)
                            ) {
                                *w = u32::from_le_bytes(b.try_into().unwrap());
                            }
                            q = self.next_page[usize::from(q)];
                        }
                    }""")
    if audit:
        replace(tour, "                            let to = (from - top) / 4;",
                """                            eprintln!("move {}", PROJECTED_PAGE);
                            let to = (from - top) / 4;""")
