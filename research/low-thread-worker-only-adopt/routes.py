"""Check both worker kernels and the marked slot/retention law on real blocks.

Run from repo root with both bench/*.json corpora built in corpora/. The Rust
module is a trace-only extension to the cost-map scanner in an isolated build.
"""
import csv
import hashlib
import json
import os
import shutil
import subprocess
import sys
from collections import defaultdict
from pathlib import Path

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[1]
COST = ROOT / "research/cost-map"
sys.path.insert(0, str(COST))
import census_corpora as census  # noqa: E402
import lean_verify  # noqa: E402
import plan  # noqa: E402

WORK = ROOT / "target/worker-routes"
# Same scanner and concatenation handling as the cost map. Decode each selected
# block twice with the actual owned-buffer paths. No timings in this diagnostic.
SCANNER = census.CENSUS_MOD_RS.split("pub fn run_corpus(", 1)[1].split(
    "        let huff_syms =", 1
)[0].split("let k = Kernels::detect();", 1)[1]
SCANNER = SCANNER.replace(
    SCANNER[SCANNER.index("    let mut rows"):SCANNER.index("    loop {")],
    """    let mut blk_idx = 0usize;
    let mut eager = Scratch::<bwt::Cells>::default();
    let mut open = Scratch::<bwt::OpenCells>::default();
""",
)
BODY = r"""
use crate::{bits, block, bwt::{self, InverseBwt}, runs, Kernels, Scratch};
pub fn scan(corpus_name: &str, data: &[u8]) {
    let k = Kernels::detect();
""" + SCANNER + r"""
        let id = blk_idx;
        blk_idx += 1;
        if corpus_name == "distinct" && !matches!(id, 0..48 | 1742..1790 | 3484..3532) {
            continue;
        }
        let mut b = b;
        let is_runs = runs::takes_runs_compact(&b);
        let mut saved = None;
        let mut n = 0usize;
        let left = crate::decode_owned(&mut b, k, &mut eager, |len, s| {
            saved = Some(s);
            n = len;
            Vec::new()
        }).unwrap();
        b.syms = saved.unwrap();
        let right = crate::decode_owned(&mut b, k, &mut open, |len, _| {
            assert_eq!(len, n);
            Vec::new()
        }).unwrap();
        assert_eq!(left, right);
        let ea = is_runs && eager.inverse.took_cells();
        let op = is_runs && open.inverse.took_cells();
        let (mut slots, mut strips, mut retained, mut joins, mut at) = (0, 0, 0, 0, 0);
        if is_runs {
            let recs = eager.runs.records();
            let p = b.orig_ptr as usize;
            let mut i = 0;
            while i < recs.len() {
                let c = recs[i] >> 8;
                let start = at;
                while i < recs.len() && recs[i] >> 8 == c {
                    at += (recs[i] & 255) as usize;
                    i += 1;
                }
                let w = at - start;
                let marked = (start..at).contains(&p);
                let parts = if marked {
                    usize::from(start < p) + usize::from(p + 1 < at)
                } else { 0 };
                slots += 1 + parts;
                if w <= crate::open::LIMIT as usize {
                    retained += w;
                    joins += w - 1 - parts;
                } else if marked {
                    retained += 1;
                    strips += parts;
                } else {
                    strips += 1;
                }
            }
            assert_eq!(at, n);
            assert_eq!(retained + strips, slots + joins);
            if ea { assert_eq!(slots, eager.inverse.slot_pairs()); }
        }
        println!("{corpus_name},{id},{is_runs},{ea},{op},{n},{},{slots},{strips},{retained},{joins}", left.len());
    }
}
"""


def build():
    tree = WORK / "tree"
    if tree.exists():
        shutil.rmtree(tree)
    tree.mkdir(parents=True)
    for name in ("Cargo.toml", "Cargo.lock", "README.md"):
        shutil.copy(ROOT / name, tree)
    for name in ("src", "examples", "benches", "tests"):
        if (ROOT / name).exists():
            shutil.copytree(ROOT / name, tree / name)
    src = tree / "src"
    (src / "bin").mkdir(exist_ok=True)
    (src / "routes.rs").write_text(BODY)
    with (src / "lib.rs").open("a") as f:
        f.write("\n#[doc(hidden)]\npub mod routes;\n")
    with (src / "cells.rs").open("a") as f:
        f.write("\nimpl Cells { pub(crate) fn slot_pairs(&self) -> usize { self.state.kernel.letters } }\n")
    (src / "bin/routes.rs").write_text("""
fn main() {
    for arg in std::env::args().skip(1) {
        let (name,path) = arg.split_once('=').unwrap();
        mibz2::routes::scan(name, &std::fs::read(path).unwrap());
    }
}
""")
    subprocess.run(
        ["cargo", "build", "--locked", "--features", "trace", "--bin", "routes"],
        env=dict(os.environ, CARGO_TARGET_DIR=str(WORK / "target"), CARGO_PROFILE_DEV_OPT_LEVEL="1",
                 CARGO_PROFILE_DEV_DEBUG="0"),
        cwd=tree, check=True,
    )
    return WORK / "target/debug/routes"


def witness():
    # LF is addition by (37 - a) modulo 37. Invert from original row 0
    # and independently verify the column and marker via the cost-map BWT.
    for a in (2, 16):
        column = [1] * a + [0] * (37 - a)
        psi = sorted(range(37), key=column.__getitem__)
        text = bytearray()
        i = 0
        for _ in range(37):
            i = psi[i]
            text.append(column[i])
        assert lean_verify.bwt_encode(bytes(text)) == (column, 0)


def check_costs(ref, slots, strips, m, joins):
    # The existing corpus trace exercises the Lean construction ledger.
    gaps = int(ref["init_nodes"]) - strips
    strict = int(ref["bot_wins"]) + int(ref["top_wins"])
    assert (int(ref["m"]), int(ref["strips"]), int(ref["tour_len"])) == (m, strips, m)
    assert int(ref["steps"]) + m + int(ref["final_nodes"]) == slots + joins + gaps + strict


def price(groups):
    # Allocate the existing chase term only, no hypothetical time for Cells.
    keys = [k for k in groups if k[0] == "wikidata" and k[2] == "open"]
    m = sum(groups[k][5] for k in keys)
    joins = sum(groups[k][6] for k in keys)
    planner = plan.CostPlanner()
    assert m == planner.c1["m"]
    for mode in ("1t", "10t_stream"):
        stage = planner.predict(plan.IdeaSpec(), mode=mode)["stages"]["chase_or_walk"]
        share = 4 * joins * stage["base_ns"] / 1e6
        print(f"{mode} x4 chase {stage['base_ms']:.3f} ms, joins share {share:.3f} ms",
              file=sys.stderr)


def main():
    witness()
    if sys.argv[1:] == ["--replay"]:
        report((HERE / "blocks.csv").read_text())
        return
    exe = build()
    files = [
        *census.CORPORA,
        ("onebyte", ROOT / "research/composition-probes/middle-workers-open/onebyte.bz2"),
        ("distinct", ROOT / "corpora/wikidata-distinct.bz2"),
    ]
    for name, spec in (("wikidata", "wikidata"), ("distinct", "wikidata-distinct")):
        digest = json.loads((ROOT / f"bench/{spec}.json").read_text())["corpus_sha256"]
        assert hashlib.sha256(dict(files)[name].read_bytes()).hexdigest() == digest
    output = subprocess.check_output([exe, *(f"{n}={p}" for n, p in files)], text=True)
    (WORK / "blocks.csv").write_text(output)
    report(output)


def report(output):
    with (COST / "results/block-costs.tsv").open() as f:
        reference = {int(r["block"]): r for r in csv.DictReader(f, delimiter="\t")}
    groups = defaultdict(lambda: [0] * 7)
    seen = set()
    certified = defaultdict(int)
    for row in csv.reader(output.splitlines()):
        name, block, runs, ea, op = row[:5]
        assert (name, block) not in seen and {runs, ea, op} <= {"true", "false"}
        seen.add((name, block))
        n, decoded, slots, strips, retained, joins = map(int, row[5:])
        assert retained + strips == slots + joins
        i = int(block)
        if name == "wikidata":
            ref = reference[i]
            assert int(ref["is_open"]) == int(op == "true")
            if op == "true":
                check_costs(ref, slots, strips, retained, joins)
        if runs == "true" and 10 * (slots - 2) >= n:
            assert ea == "false"
            if op == "true":
                certified[name] += 1
        if name == "distinct":
            name += "-" + str(next(j for j in [0, 1742, 3484] if j <= i < j + 48))
        key = name, ("column" if runs != "true" else "cells" if ea == "true" else "segmented"), (
            "column" if runs != "true" else "open" if op == "true" else "segmented"
        )
        increments = [1, n, decoded, slots, strips, retained, joins]
        groups[key] = [x + y for x, y in zip(groups[key], increments)]
    for name, expected in [
        ("wikidata", len(reference)), ("distinct-0", 48), ("distinct-1742", 48),
        ("distinct-3484", 48), ("pattern", 6), ("runs", 1), ("text", 8),
        ("records", 3), ("random", 3), ("onebyte", 1),
    ]:
        assert sum(total[0] for key, total in groups.items() if key[0] == name) == expected
    print("Density refusal certificates among Open admissions", dict(certified), file=sys.stderr)
    price(groups)
    print("sample,base,candidate,blocks,n,decoded,slots,strips,retained,joins")
    for key, total in sorted(groups.items()):
        print(*key, *total, sep=",")


if __name__ == "__main__":
    main()
