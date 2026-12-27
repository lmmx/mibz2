# The changes themselves, made to `changed` by make.py. Cargo features choose them:
#   once   Decoder::plan asks once whether Open takes the block and hands the answer on
#   count  that answer from the vector count (the shipped scan at the edge)
#   bound  that answer from the one-sided vector bound, then the shipped scan
#   band   with `count`: the count also for the blocks that Open's first pass holds to the cap today (0.10 to 0.15 records a row)
#   stop   a refusal inside that first pass handed on too, and the records' neighbours not looked at again where the front vouches for them
#   rows   the ordinary table filled by rows
#   fours  RLE1's runs found by a list
#   checked  `rows` with its bounds asserted
# (`fours` changes a function that the other routes use as well.)
for name in ("rows", "admit", "fours"):
    shutil.copy(here / f"../src/{name}.rs", changed / f"src/ordinary_{name}.rs")
edit(changed, "lib.rs", [
    ("mod huff;\n", 'mod huff;\n#[cfg(target_arch = "x86_64")]\n#[path = "ordinary_admit.rs"]\n#[allow(dead_code)]\nmod admit;\n'
     '#[cfg(target_arch = "x86_64")]\n#[path = "ordinary_rows.rs"]\n#[allow(dead_code)]\nmod rows;\n'
     '#[cfg(target_arch = "x86_64")]\n#[path = "ordinary_fours.rs"]\n#[allow(dead_code)]\nmod fours;\n', 1),
])
p = changed / "Cargo.toml"
t = p.read_text()
assert t.count("\n[features]\n") == 1
p.write_text(t.replace("\n[features]\n", '\n[features]\nonce = []\ncount = ["once"]\nbound = ["once"]\nband = ["count"]\nstop = ["once"]\nrows = []\nfours = []\nchecked = []\n'))

edit(changed, "open.rs", [
    # the answer
    ("/// The workers' default inverse-BWT kernel: the open kernel outright on run-route blocks in\n",
     '''/// Whether Open may take a block, with the block that was asked about.
///
/// The records are borrowed, so they cannot change while an answer lives, and the calls that act on it take the records, the rows and
/// the primary row from here and from nowhere else. So an answer cannot meet other records, another row or another
/// cap. (`FORCED`, because the two kernels' caps differ.)
pub(crate) struct Asked<'r, const FORCED: bool> {
    runs: &'r Runs,
    n: usize,
    p: u32,
    /// the cap of a block that Open may take
    cap: Option<Cap>,
    /// refused by its rows or strips (or in Open's first pass), not by its number of records
    #[cfg_attr(not(test), allow(dead_code))]
    over: bool,
}

impl<const FORCED: bool> Asked<'_, FORCED> {
    /// Open's first pass has stopped: at the cap, or because the queues found no room, which `n` and the records decide. The same pass over
    /// the same records would stop there again, so the later calls need not make it.
    #[cfg(feature = "stop")]
    fn stopped(&mut self) {
        (self.cap, self.over) = (None, true);
    }
}

/// Whether a count refuses the block. Where it does not, or cannot tell, Open's first pass finds out.
#[cfg(all(target_arch = "x86_64", feature = "band"))]
fn refused(r: &Runs, cap: Cap, k: Kernels) -> bool {
    crate::cfe::mark(8);
    // SAFETY: `k.avx2` is set only when AVX2 was detected
    let x = k.avx2 && r.is_injective() && unsafe { crate::admit::count(r.records(), cap.m, cap.strips) } == Some(false);
    crate::cfe::mark(3);
    x
}
#[cfg(not(all(target_arch = "x86_64", feature = "band")))]
fn refused(_: &Runs, _: Cap, _: Kernels) -> bool {
    false
}

/// `within_cap` for a front's records
fn within(r: &Runs, p: u32, cap: Cap, k: Kernels) -> bool {
    crate::cfe::mark(8);
    let x = 'x: {
        #[cfg(all(target_arch = "x86_64", any(feature = "count", feature = "bound")))]
        if k.avx2 && r.is_injective() {
            #[cfg(feature = "count")]
            // SAFETY: `k.avx2` is set only when AVX2 was detected
            if let Some(x) = unsafe { crate::admit::count(r.records(), cap.m, cap.strips) } {
                break 'x x;
            }
            #[cfg(feature = "bound")]
            // SAFETY: as above
            if unsafe { crate::admit::surely_over(r.records(), cap.m) } {
                break 'x false;
            }
        }
        let _ = k;
        within_cap(r.records(), p, LIMIT, cap)
    };
    crate::cfe::mark(3);
    x
}

/// The workers' default inverse-BWT kernel: the open kernel outright on run-route blocks in
''', 1),
    ("    /// (test only) whether the open kernel takes the block outright, by its record count\n",
     '''    /// Whether Open may take the block of `n` rows in `runs` with the primary row `p`: `cap`, and for the blocks it holds
    /// to one, the scan of their records
    pub(crate) fn ask(runs: &Runs, n: usize, p: u32, k: Kernels) -> Asked<'_, FORCED> {
        let records = runs.records().len();
        let cap = Self::cap(records, n, p);
        let over = match cap {
            None => false,
            Some(c) if c.m == u32::MAX => false,
            // (a block of Open's own density is held to the cap by the first pass)
            Some(c) if crate::cells::lazy_counts_admit(records, n) => refused(runs, c, k),
            Some(c) => !within(runs, p, c, k),
        };
        Asked {
            runs,
            n,
            p,
            cap: cap.filter(|_| !over),
            over,
        }
    }

    /// (test only) whether the open kernel takes the block outright, by its record count
''', 1),
    # invert_runs
    ('''        #[cfg(any(test, feature = "trace"))]
        {
            self.took = false;
        }
        let recs = r.records();
        if let Some(cap) = Self::cap(recs.len(), n, p) {
            if cap.m != u32::MAX
                && !crate::cells::lazy_counts_admit(recs.len(), n)
                && !marked_scan(recs, p, LIMIT, cap)
            {
                #[cfg(test)]
                {
                    self.capped += 1;
                }
                return self.fallback.invert_runs(r, n, p, out, k);
            }
            let inj''', '''        self.invert_asked(&Self::ask(r, n, p, k), out, k)
    }
@@SPLIT1@@
        #[cfg(any(test, feature = "trace"))]
        {
            self.took = false;
        }
        let (r, n, p, recs) = (a.runs, a.n, a.p, a.runs.records());
        #[cfg(test)]
        {
            self.capped += usize::from(a.over);
        }
        if let Some(cap) = a.cap {
            let inj''', 1),
    # invert_and_unrle_runs
    ('''        #[cfg(not(feature = "out-scratch-flat"))]
        #[allow(clippy::needless_return)]
        {
            let _ = (r, n, p, out, rle_runs, k);
            return crate::bwt::RunsInvertResult::NotHandled;
        }
        #[cfg(feature = "out-scratch-flat")]
        {
            #[cfg(any(test, feature = "trace"))]
            {
                self.took = false;
            }
            let recs = r.records();
            if let Some(cap) = Self::cap(recs.len(), n, p) {
                if cap.m != u32::MAX
                    && !crate::cells::lazy_counts_admit(recs.len(), n)
                    && !marked_scan(recs, p, LIMIT, cap)
                {
                    #[cfg(test)]
                    {
                        self.capped += 1;
                    }
                    return if self.fallback.invert_runs(r, n, p, out, k) {
                        crate::bwt::RunsInvertResult::Inverted
                    } else {
                        crate::bwt::RunsInvertResult::NotHandled
                    };
                }
''', '''        if cfg!(not(feature = "out-scratch-flat")) {
            return crate::bwt::RunsInvertResult::NotHandled;
        }
        self.invert_and_unrle_asked(&Self::ask(r, n, p, k), out, rle_runs, k)
    }
@@SPLIT2@@
        #[cfg(not(feature = "out-scratch-flat"))]
        #[allow(clippy::needless_return)]
        {
            let _ = (a, out, rle_runs, k);
            return crate::bwt::RunsInvertResult::NotHandled;
        }
        #[cfg(feature = "out-scratch-flat")]
        {
            #[cfg(any(test, feature = "trace"))]
            {
                self.took = false;
            }
            let (r, n, p, recs) = (a.runs, a.n, a.p, a.runs.records());
            #[cfg(test)]
            {
                self.capped += usize::from(a.over);
            }
            if let Some(cap) = a.cap {
''', 1),
    # try_program
    ('''        k: Kernels,
    ) -> Option<usize> {
        let recs = runs.records();
        let cap = Self::cap(recs.len(), n, p)?;
        if cap.m != u32::MAX
            && !crate::cells::lazy_counts_admit(recs.len(), n)
            && !marked_scan(recs, p, LIMIT, cap)
        {
            return None;
        }
''', '''        k: Kernels,
    ) -> Option<usize> {
        self.try_program_asked(&mut Self::ask(runs, n, p, k), work, scratch, plan, k)
    }

    /// `try_program` once the answer is known
    pub(crate) fn try_program_asked(
        &mut self,
        a: &mut Asked<'_, false>,
        work: &mut Vec<u8>,
        scratch: &mut Vec<u8>,
        plan: &mut Program,
        k: Kernels,
    ) -> Option<usize> {
        let (n, p, recs) = (a.n, a.p, a.runs.records());
        let cap = a.cap?;
''', 1),
    ("            records_injective(recs),\n            n as u32,\n            p,\n            LIMIT,\n            cap,\n            work,\n            k.avx2,\n        );\n",
     '''            (cfg!(feature = "stop") && a.runs.is_injective()) || records_injective(recs),
            n as u32,
            p,
            LIMIT,
            cap,
            work,
            k.avx2,
        );
''', 1),
    ("fn marked_scan(records: &[u16], p: u32, limit: u32, cap: Cap) -> bool {\n", "#[allow(dead_code)]\nfn marked_scan(records: &[u16], p: u32, limit: u32, cap: Cap) -> bool {\n", 1),
])
p = changed / "src/open.rs"
t = p.read_text()
# the first `built?` after `try_program_asked` is its own
i = t.index("    pub(crate) fn try_program_asked(")
a = "        let (stats, root, bits) = built?;\n"
j = t.index(a, i)
assert j < t.index("fn try_program_ranks(")
t = t[:j] + '''        #[cfg(feature = "stop")]
        if built.is_none() {
            a.stopped();
        }
''' + t[j:]
# asked anew only where nobody hands an answer on
a = "    #[allow(clippy::too_many_arguments)]\n    pub(crate) fn try_program(\n"
assert t.count(a) == 1
t = t.replace(a, '    #[cfg(not(feature = "once"))]\n' + a)
p.write_text(t)
# the two bodies move out of the trait's impl
p = changed / "src/open.rs"
t = p.read_text()
moved = []
for tag, head in (("@@SPLIT1@@\n", '''    /// `invert_runs` once the answer is known
    pub(crate) fn invert_asked(&mut self, a: &Asked<'_, FORCED>, out: &mut Vec<u8>, k: Kernels) -> bool {
'''), ("@@SPLIT2@@\n", '''    /// `invert_and_unrle_runs` once the answer is known
    pub(crate) fn invert_and_unrle_asked(
        &mut self,
        a: &Asked<'_, FORCED>,
        out: &mut Vec<u8>,
        rle_runs: &mut Vec<crate::rle::Run>,
        k: Kernels,
    ) -> crate::bwt::RunsInvertResult {
''')):
    i = t.index(tag)
    j = t.index("\n    }\n", i) + len("\n    }\n")
    moved.append(head + t[i + len(tag):j])
    t = t[:i] + t[j:]
t += "\nimpl<const FORCED: bool> OpenCellsOf<FORCED> {\n" + "\n".join(moved) + "}\n"
p.write_text(t)

edit(changed, "placed/contiguous.rs", [
    ('''            #[cfg(feature = "out-scratch-flat")]
            if n >= 65_536 {
                let program = buf.program.get_or_insert_with(Box::default);
                if let Some(len) =
                    s.inverse
                        .try_program(&s.runs, n, ptr, &mut s.rle, &mut buf.pre, program, k)
                {
''', '''            #[cfg(feature = "once")]
            #[cfg_attr(not(feature = "out-scratch-flat"), allow(unused_mut))]
            let mut asked = OpenCells::ask(&s.runs, n, ptr, k);
            #[cfg(feature = "out-scratch-flat")]
            if n >= 65_536 {
                let program = buf.program.get_or_insert_with(Box::default);
                #[cfg(feature = "once")]
                let done = s.inverse.try_program_asked(&mut asked, &mut s.rle, &mut buf.pre, program, k);
                #[cfg(not(feature = "once"))]
                let done = s.inverse.try_program(&s.runs, n, ptr, &mut s.rle, &mut buf.pre, program, k);
                if let Some(len) = done {
''', 1),
    ('''            match s
                .inverse
                .invert_and_unrle_runs(&s.runs, n, ptr, &mut buf.pre, &mut buf.runs, k)
            {
''', '''            #[cfg(feature = "once")]
            let done = s.inverse.invert_and_unrle_asked(&asked, &mut buf.pre, &mut buf.runs, k);
            #[cfg(not(feature = "once"))]
            let done = s.inverse.invert_and_unrle_runs(&s.runs, n, ptr, &mut buf.pre, &mut buf.runs, k);
            match done {
''', 1),
    ('''                    if !s.inverse.invert_runs(&s.runs, n, ptr, &mut buf.pre, k)
                        || buf.pre.len() != n
''', '''                    #[cfg(feature = "once")]
                    let done = s.inverse.invert_asked(&asked, &mut buf.pre, k);
                    #[cfg(not(feature = "once"))]
                    let done = s.inverse.invert_runs(&s.runs, n, ptr, &mut buf.pre, k);
                    if !done || buf.pre.len() != n
''', 1),
])
edit(changed, "runs.rs", [
    ('''            if r.trusted && n == r.len {
''', '''            #[cfg(feature = "rows")]
            if r.trusted && n == r.len && crate::rows::takes(runs.len(), n) {
                // SAFETY: as below, and `takes` holds only below `MOST` rows
                unsafe { crate::rows::fill(runs, n as u32, next, &mut tt.0) };
                return true;
            }
            if r.trusted && n == r.len {
''', 1),
])
edit(changed, "rle.rs", [
    ('''        if k.avx2 {
            // SAFETY: `k.avx2` is set only when AVX2 was detected (a `Kernels` invariant)
            return unsafe { find_runs_avx2(rle, runs) };
''', '''        #[cfg(feature = "fours")]
        if k.avx2 && std::is_x86_feature_detected!("popcnt") && rle.len() < u32::MAX as usize {
            // SAFETY: `k.avx2` is set only when AVX2 and BMI1 were detected (a `Kernels` invariant), and POPCNT was here
            let from = unsafe { crate::fours::find(rle, runs) };
            return find_runs_scalar(rle, runs, from);
        }
        if k.avx2 {
            // SAFETY: `k.avx2` is set only when AVX2 was detected (a `Kernels` invariant)
            return unsafe { find_runs_avx2(rle, runs) };
''', 1),
])
