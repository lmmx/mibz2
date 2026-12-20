"""Produce a disposable, count-only instrumented worker at the pinned source."""

from pathlib import Path
import csv
import shutil
import subprocess

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[2]
PIN = "6efb039ecb2ed8d5ecc57b51a078aac3f16a36de"
FEATURES = "par-fused,worker-kernel-stack,split-flatq"


def export(work):
    """Unpack only the required source files at the experimental pin."""
    work = work.resolve()
    marker = work / ".handoff-collector"
    if (
        work == ROOT
        or ROOT in work.parents
        or (work.exists() and any(work.iterdir()) and not marker.exists())
    ):
        raise ValueError("Use an empty temporary directory outside the checkout")
    work.mkdir(exist_ok=True, parents=True)
    marker.write_text(PIN)
    archive = subprocess.check_output(
        [
            "git",
            "archive",
            PIN,
            "Cargo.toml",
            "Cargo.lock",
            "README.md",
            "rust-toolchain.toml",
            "src",
            "examples",
            "tests",
            "benches",
        ],
        cwd=ROOT,
    )
    subprocess.run(["tar", "-x", "-C", work], input=archive, check=True)
    (work / "src/bin").mkdir(exist_ok=True)
    return work / "src"


def insert(path, key, payload, after="", times=1):
    """Insert a hook only when its multiplicity matches the pinned source."""
    s = path.read_text()
    i = s.index(after)
    assert s[i:].count(key) == times, (path, key)
    path.write_text(s[:i] + s[i:].replace(key, payload + "\n" + key))


def stage(work, prepare=None):
    """Instrument a disposable copy and compile the census executable."""
    src = export(work)
    (src / "facts").mkdir(exist_ok=True)
    for name, dst in (
        ("collect.rs", "facts.rs"),
        ("count.rs", "facts/count.rs"),
        ("observe.rs", "open/observe.rs"),
    ):
        shutil.copyfile(HERE / name, src / dst)
    with (ROOT / "research/cost-map/results/block-costs.tsv").open() as f:
        evac = [r["evac_codes"] for r in csv.DictReader(f, delimiter="\t")]
    (src / "facts/evac.txt").write_text("\n".join(evac))
    with (src / "lib.rs").open("a") as f:
        f.write("\npub mod facts;\n")
    (src / "bin/facts.rs").write_text("""
fn main() {
    let mut args = std::env::args().skip(1);
    let bytes = std::fs::read(args.next().unwrap()).unwrap();
    let gold = std::fs::read(args.next().unwrap()).unwrap();
    mibz2::facts::run(&bytes,&gold,args.next());
}
""")
    insert(
        src / "block.rs",
        "            scratch.tables[g].build_into(&lens[..alpha],",
        "            crate::facts::table(g,&lens[..alpha],build_pairs,build_triples);",
    )
    insert(
        src / "block.rs",
        "    syms.clear();",
        "    crate::facts::selectors(&scratch.runs[..n_runs]);",
        after="fn read_item_compact_with_scratch",
    )
    insert(
        src / "huff.rs",
        "r.skip_short_shl_low4(e);",
        "crate::facts::entry(c as u32,(e>>SYM1) as u8,(e>>(SYM1+8)) as u8);",
        times=2,
    )
    insert(
        src / "runs/split16.rs", "        sr.mark = target_m;", "        crate::facts::inserted();"
    )
    arena = src / "open/endpoint/out_scratch_flat.rs"
    insert(
        arena,
        "        let (mut remaining, mut steps) = (n, 0);",
        """
        let mut labels = vec![0usize; e.nodes as usize];
        for side in 0..2 {
            let mut id = L::next(e.a, 0, side);
            let mut width = 0;
            while width < stats.retained as u32 {
                assert_ne!(id,0);
                labels[id as usize] |= 1 << side;
                width += e.width(id);
                id = L::next(e.a,id,side);
            }
            assert_eq!(width, stats.retained as u32);
        }
        crate::facts::flags(labels);""",
        after="let mut e = FlatSliceElim",
    )
    insert(
        arena,
        "            if x == y {",
        "            crate::facts::splice(x,y,aw,bw,wx,wy,stop);",
        after="unsafe fn eliminate_narrow(",
    )
    with (src / "open.rs").open("a") as f:
        f.write("\nmod observe;\n")
    insert(
        src / "open.rs",
        "            match self.tour.try_walk_settle(",
        "            observe::capture(self,sr,bits);",
        after="pub(crate) fn try_run_split_with_settle",
    )
    tour = src / "open/out_tail_tour.rs"
    insert(
        tour,
        "        let mut st = PageSettlement::<FUSED>::new(k, rle_runs);",
        """
        for &seg in &path {
            let mut p = seg_head[seg];
            while p != NONE_PAGE {
                let cnt = if p == seg_tail[seg] {
                    usize::from(seg_tail_len[seg])
                } else { PAGE_CODES };
                let base = page_start(n, p, U16_PAGE_BYTES);
                let mut page = vec![bits as usize, widths.len()];
                for pair in out[base..base+cnt*2].chunks_exact(2) {
                    let c = u16::from_le_bytes([pair[0],pair[1]]) as usize;
                    let len = if widths[c]==LONG { long_word(&slots[c],long).len() }
                              else { widths[c] as usize };
                    page.push((len<<16)|c);
                }
                crate::facts::page(&page);
                p = self.next_page[usize::from(p)];
            }
        }
""",
    )
    insert(
        tour,
        "        if FUSED {",
        "        crate::facts::tile(data,carry_default);",
        after="let carry_default = if last",
    )
    insert(
        tour,
        "            copy_long_avx2_bl64(dst, value.as_ptr(), value.len());",
        "            {crate::facts::copied(value.len(),limit-end);}",
        after="unsafe fn spell_inline_long_body",
    )
    if prepare:
        prepare(src)
    version = subprocess.check_output(["rustc", "-V"], cwd=work, text=True)
    assert version.strip() == "rustc 1.99.1 (58cf8f9c3 2026-10-13)", version
    subprocess.run(
        [
            "cargo",
            "build",
            "--offline",
            "--locked",
            "--release",
            "--features",
            FEATURES,
            "--bin",
            "facts",
        ],
        cwd=work,
        check=True,
    )
    return work / "target/release/facts"
