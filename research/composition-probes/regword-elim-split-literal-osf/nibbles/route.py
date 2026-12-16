"""Diagnostic-only placement and reservation witnesses, never passed to a scored run."""
import argparse
import hashlib
import subprocess

from stage import P, replace, stage


def movements(src, stock=False):
    """A private per-block counter, only in route builds of the two safe arms."""
    path = src / "open/out_tail_tour.rs"
    t = path.read_text()
    counts = r"""
#[derive(Default)]
struct Moves {
    literals: usize,
    short: usize,
    long: usize,
    long_bytes: usize,
    copied: usize,
    reopened: usize,
}

impl Drop for Moves {
    fn drop(&mut self) {
        eprintln!("moves\t{}\t{}\t{}\t{}\t{}\t{}", self.literals,
            self.short, self.long, self.long_bytes, self.copied, self.reopened);
    }
}
"""
    t += counts
    if stock:
        # Same counter layout, with evacuated u32 codes (not 384-byte pages).
        t = replace(t, "        let mut d = 0usize;",
                    "        let mut stats = Moves::default();\n        let mut d = 0usize;")
        t = replace(t, "    evac: &[u32],", "    stats: &mut Moves,\n    evac: &[u32],")
        t = replace(t, "        let w = word as usize;",
                    "        stats.reopened += 1;\n        let w = word as usize;")
        edits = [
            ("return spell_evac_u32::<FLAT_LONG>(",
             "stats.copied += evac_len; return spell_evac_u32::<FLAT_LONG>(&mut stats,", 2),
            ("out[d..d + INLINE].copy_from_slice(&slots[w]);",
             "out[d..d + INLINE].copy_from_slice(&slots[w]); " +
             "if w < 256 {stats.literals += 1;} else {stats.short += 1;}", 2),
            ("out[d..n].copy_from_slice(&value[..n - d]);",
             "out[d..n].copy_from_slice(&value[..n - d]); stats.long += 1; stats.long_bytes += n-d;", 2),
            ("out[d..d + value.len()].copy_from_slice(value);",
             "out[d..d + value.len()].copy_from_slice(value); stats.long += 1; " +
             "stats.long_bytes += value.len();", 3),
        ]
        for old, new, count in edits:
            assert t.count(old) == count
            t = t.replace(old, new)
        path.write_text(t)
        return
    t = replace(t, "        count: usize,\n        dst: &mut [u8],",
                "        count: usize,\n        stats: &mut Moves,\n        dst: &mut [u8],")
    t = replace(t, "        let dict = Dictionary", "        let mut stats = Moves::default();\n        let dict = Dictionary")
    t = replace(t, "        first_page: u16,", "        stats: &mut Moves,\n        first_page: u16,")
    t = replace(t, "                let pos = page_start(n, p, U16_PAGE_BYTES);",
                "                stats.copied += 1;\n                let pos = page_start(n, p, U16_PAGE_BYTES);")
    t = replace(t, "                let mut page = [0u8; U16_PAGE_BYTES];",
                "                stats.reopened += 1;\n                let mut page = [0u8; U16_PAGE_BYTES];")
    t = replace(t, "self.evacuate(p,", "self.evacuate(&mut stats, p,")
    t = replace(t, "write_page::<false>(page, count, dst,", "write_page::<false>(page, count, &mut stats, dst,")
    t = replace(t, "write_page::<true>(&page, count, out,", "write_page::<true>(&page, count, &mut stats, out,")
    t = replace(t, "?.copy_from_slice(slot);", "?.copy_from_slice(slot); stats.short += 1;")
    t = replace(t, "?.copy_from_slice(&value[..len]);",
                "?.copy_from_slice(&value[..len]); stats.long += 1; stats.long_bytes += len;")
    lines = t.splitlines()
    affected = 0
    for i, line in enumerate(lines):
        if "?.copy_from_slice(&low[prev" in line or "?.copy_from_slice(&q[prev" in line:
            lines[i] += " stats.literals += 1;"
            affected += 1
    assert affected in (2, 4)
    path.write_text("\n".join(lines) + "\n")


def build(arm, mode):
    folder = stage(f"{arm}-{mode}-route", arm, mode, "route")
    src = folder / "src"
    if arm in ("nib", "pairs"):
        movements(src)
    elif arm == "stock" and mode == "direct":
        movements(src, stock=True)
    budget = src / "placed/contiguous/budget.rs"
    b = budget.read_text()
    b = replace(b, "    let mut dst = crate::demand_zero::try_zeroed(shape.capacity)?;",
                '    eprintln!("reserve\\t{}", shape.capacity);\n'
                '    let mut dst = crate::demand_zero::try_zeroed(shape.capacity)?;')
    budget.write_text(b)
    whole = src / "whole.rs"
    b = replace(whole.read_text(), "        out.reserve(want);",
                '        out.reserve(want);\n        eprintln!("epoch\\t{}", out.capacity());')
    whole.write_text(b)
    entry = (P / "decode.rs").read_text().replace("mibz2::", "crate::")
    entry = replace(entry, "fn main()", "pub(super) fn run()")
    (src / "entry.rs").write_text(entry)
    (src / "main.rs").write_text((src / "lib.rs").read_text() +
                                 "\nmod entry;\nfn main() { entry::run(); }\n")
    subprocess.run(["rustc", "--edition=2021", "-Copt-level=2", "-Ccodegen-units=1",
                    '--cfg=feature="out-scratch-flat"', "-Aunused", "src/main.rs", "-o", "run"],
                   cwd=folder, check=True)
    print(folder.name, hashlib.sha256((folder / "run").read_bytes()).hexdigest(), flush=True)


if __name__ == "__main__":
    ap = argparse.ArgumentParser()
    ap.add_argument("mode", choices=["api", "direct"])
    ap.add_argument("arms", nargs="+", choices=["stock", "nib", "pairs", "b3", "pq"])
    args = ap.parse_args()
    for name in args.arms:
        build(name, args.mode)
