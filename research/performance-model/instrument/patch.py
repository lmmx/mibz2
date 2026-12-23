"""Patch one release worktree with the `pm` counting hooks (research/performance-model).
Usage: python3 -I patch.py WORKTREE
Every hook is #[cfg(feature = "pm")] and only records; without the feature the build is the release."""

import re, shutil, sys
from pathlib import Path

wt = Path(sys.argv[1])
here = Path(__file__).resolve().parent
done = []


def edit(path, fn):
    p = wt / path
    s = p.read_text()
    t = fn(s)
    assert t != s, f"no change in {path}"
    p.write_text(t)


# 1. feature and module
def cargo(s):
    return s.replace("[features]\n", "[features]\npm = []\n", 1)


edit("Cargo.toml", cargo)
shutil.copy(here / "pm_sink.rs", wt / "src/pm_sink.rs")
edit(
    "src/lib.rs",
    lambda s: s.replace(
        "pub mod bwt;\n",
        'pub mod bwt;\n#[cfg(feature = "pm")]\n#[doc(hidden)]\npub mod pm_sink;\n',
        1,
    ),
)


def hook_fn(s, impl_re, fname, code):
    """Insert `code` as the first statement of `fname` inside the impl matching impl_re."""
    m = re.search(impl_re, s)
    assert m, impl_re
    nxt = re.search(r"\n(impl|pub struct|struct|fn |pub fn )", s[m.end() :])
    end = m.end() + (nxt.start() if nxt and not nxt.group(1).strip().endswith("fn") else len(s))
    # bound the impl at the next top-level `impl` line
    nxt_impl = re.search(r"\nimpl", s[m.end() :])
    end = m.end() + nxt_impl.start() if nxt_impl else len(s)
    f = re.search(r"\n    fn " + fname + r"\(", s[m.end() : end])
    if not f:
        return s, False
    start = m.end() + f.end()
    brace = s.index("{\n", start)
    ins = brace + 2
    return s[:ins] + '        #[cfg(feature = "pm")]\n        ' + code + "\n" + s[ins:], True


LEAVES = [
    ("src/cells.rs", r"impl<const F: bool> InverseBwt for CellsKernel<F> \{", "cells"),
    (
        "src/cells_lazy.rs",
        r"impl<const V: u8, const F: bool> InverseBwt for CellsVariant<V, F> \{",
        "lazy",
    ),
    ("src/bwt.rs", r"impl InverseBwt for Segmented \{", "segmented"),
]
for path, impl_re, name in LEAVES:

    def f(s, impl_re=impl_re, name=name):
        for fname, code in [
            ("invert", f'crate::pm_sink::begin("{name}", "column", ll.len(), 0);'),
            (
                "invert_in_place",
                f'crate::pm_sink::begin("{name}", "column-in-place", ll.len(), 0);',
            ),
            ("invert_runs", f'crate::pm_sink::begin("{name}", "runs", n, r.records().len());'),
        ]:
            s, ok = hook_fn(s, impl_re, fname, code)
            done.append((path, name, fname, ok))
        return s

    edit(path, f)

# 2. the open kernel's counts and its walk's chains
openrs = wt / "src/open.rs"
if openrs.exists():
    s = openrs.read_text()
    args = "c.retained, c.thick, c.bands, c.words, c.table_bytes, c.steps, c.open_nodes, c.runs"
    old = "self.open.run::<true, true>(r.records(), n, p, LIMIT, out);"
    if old in s:
        s = s.replace(
            old,
            "let _pm_c = "
            + old
            + '\n            #[cfg(feature = "pm")]\n            { let c = &_pm_c; crate::pm_sink::open(n, r.records().len(), '
            + args
            + "); }",
            1,
        )
        done.append(("open.rs", "open", "run", True))
    else:
        i = s.index("impl<const FORCED: bool> InverseBwt for OpenCellsOf<FORCED>")
        j = s.index('#[cfg(feature = "census")]', i)
        s = (
            s[:j]
            + '#[cfg(feature = "pm")]\n            if let Some(c) = &ran { crate::pm_sink::open(n, r.records().len(), '
            + args
            + "); }\n            "
            + s[j:]
        )
        done.append(("open.rs", "open", "try_run", True))
    w = re.search(
        r"\n    fn walk\(&mut self, n: usize, (m: usize, )?mark: u32, bits: u32, out: &mut Vec<u8>\) \{\n",
        s,
    )
    assert w
    if "mod lanes;\n" in s and '#[cfg(feature = "forward-anchor-lanes")]\nmod lanes;' not in s:
        lanes = "if self.predecessor.is_none() && lanes::fits(!self.extra.is_empty(), self.lens.len(), m as u32, bits) { 4 } else if self.predecessor.is_some() { 2 } else { 1 }"
    elif "predecessor" in s:
        lanes = "if self.predecessor.is_some() { 2 } else { 1 }"
    else:
        lanes = "1"
    s = (
        s[: w.end()]
        + '        #[cfg(feature = "pm")]\n        crate::pm_sink::lanes('
        + lanes
        + ");\n"
        + s[w.end() :]
    )
    done.append(("open.rs", "walk", lanes, True))
    if "impl InverseBwt for SeqRouted" in s:
        i = s.index("impl InverseBwt for SeqRouted")
        k = s.index("let sym = std::mem::take(&mut self.sym_open);\n", i) + len(
            "let sym = std::mem::take(&mut self.sym_open);\n"
        )
        s = (
            s[:k]
            + '        #[cfg(feature = "pm")]\n        crate::pm_sink::decision(if Self::takes_open(sym, r.records().len(), n, p) { "open" } else { "cells" }, n, r.records().len());\n'
            + s[k:]
        )
        done.append(("open.rs", "seqrouted", "decision", True))
    openrs.write_text(s)
for d in done:
    print(*d, sep="\t")
