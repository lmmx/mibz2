"""Compose existing compact fold with sequential routing, using stock sinks first."""

from pathlib import Path


def patch(op: Path, driver, arm, swap):
    lib = op.parent / "lib.rs"
    fold = op.parent / "runs/fold.rs"
    code = op.read_text()
    start = code.index("    pub(crate) fn fold(")
    end = code.index("\n}", start)
    borrowed = (
        code[start:end]
        .replace("fn fold(", "fn borrowed(")
        .replace(
            "b: &mut crate::block::CompactSymbols,", "b: &crate::block::CompactSymbols,"
        )
        .replace("        admitted: &mut dyn FnMut(usize, crate::block::SymBuf),", "")
        .replace("        admitted(n, std::mem::take(&mut b.syms));", "")
    )
    op.write_text(code[:end] + "\n" + borrowed + code[end:])
    swap(op, "    open: OpenCells,", "    pub(crate) open: OpenCells,")
    swap(
        lib,
        "    s.inverse.route_block_compact(b);",
        """    s.inverse.route_block_compact(b);
    if open::sym_open_compact(b) && runs::fold::wants_compact(b) && runs::takes_runs_compact(b) {
        let done = s.inverse.open.borrowed(b, &mut s.runs, &mut s.ll, k);
        runs::fold::count(done);
        if let runs::fold::Outcome::Done(_) = done {
            return finish(&s.ll,b.crc,k,out);
        }
    }""",
    )
    swap(
        driver,
        'assert_eq!(mode, "U", "stock binary only accepts mode U");',
        'mibz2::runs::fold::set_enabled(mode == "U");',
    )
    swap(
        driver,
        "    if let Some(w) = prior {",
        """    eprintln!("{:?}",mibz2::runs::fold::take_counts());
    if let Some(w) = prior {""",
    )
    if arm != "fold":
        s = fold.read_text()
        i = s.index("    enabled() &&", s.index("pub(crate) fn wants_compact"))
        fold.write_text(
            s[:i]
            + """    b.syms.pos256.is_empty() && syms_len * 24 >= b.max_len && syms_len * 4 <= b.max_len &&
"""
            + s[i:]
        )
        swap(
            fold,
            "    b.syms.pos256.is_empty() && syms_len * 24 >= b.max_len && syms_len * 4 <= b.max_len &&",
            """    b.syms.pos256.is_empty() && syms_len * 24 >= b.max_len && syms_len * 4 <= b.max_len &&
    syms_len >= MIN_SYMS && (0..16).map(|i| b.syms.bytes[i*(syms_len/16)..][..128].iter().map(|&v| usize::from(v>1)).sum::<usize>()).sum::<usize>() * 10 <= 7*16*128 &&""",
        )
    if arm.startswith("foldslot"):
        setup = """        let mut sink = Complete {
            meta: outq::OutQMeta::new(buf.len(), &mut self.open.spill, bound as u32),
            out: buf,
            st: StripState {edges: &mut self.open.edges, ns:0,cap_strips:strips,thick:[0;256],
                thick_rows:[0;256],mark:0,mark_byte:0,merged:0},
            slots:[outq::Slot8::default();256],
            p,m:0,pos:0,runs:0,rejected:false,previous:None,
        };
"""
        source = op.read_text()
        a = source.index("        let mut sink = FoldSink")
        b = source.index("        let refused", a)
        swap(op, source[a:b], setup, 2)
        swap(
            op,
            """        sink.flush();
        let pass = sink.pass;
        let ns = pass.ns;
        let (f, heads, over) = (pass.f, pass.queues.heads(), pass.queues.over());""",
            """        if sink.rejected || sink.pos as usize != n {return Outcome::Bailed;}
        let ns = sink.st.ns;
        let heads = sink.meta.heads();
        let over = sink.meta.over();
        let f = First {thick_rows:sink.st.thick_rows,thin:sink.meta.all_thin(&sink.slots),
            thick:sink.st.thick,m:sink.m,mark:sink.st.mark,mark_byte:sink.st.mark_byte,
            runs:sink.runs};""",
            2,
        )
        op.write_text(op.read_text() + (Path(__file__).parent / "slot.rs").read_text())
        if "once" in arm:
            swap(
                op,
                """                if !SIMPLE && p.wrapping_sub(pos) < w {
                    st.mark = m + (p - pos);
                    st.mark_byte = a as u8;
                }
""",
                "",
            )
            swap(
                op,
                "        self.m = m;\n        self.runs += batch.len();",
                """        if p.wrapping_sub(self.pos) < pos - self.pos {
            self.recover(batch);
        }
        self.m = m;
        self.runs += batch.len();""",
            )
            swap(
                op,
                "impl Complete<'_> {",
                """impl Complete<'_> {
    #[inline(never)]
    fn recover(&mut self, batch: &[u32]) {
        let mut left = self.p - self.pos;
        let mut rank = self.m;
        for &word in batch {
            let w = word & 0xffffff;
            if left < w {
                if w <= LIMIT {
                    self.st.mark = rank + left;
                    self.st.mark_byte = (word >> 24) as u8;
                }
                return;
            }
            rank += if w <= LIMIT {w} else {0};
            left -= w;
        }
        unreachable!()
    }
""",
            )
            swap(op, "if self.pos > self.p && (self.m", "if (self.m")
