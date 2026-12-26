"""Run cost-map's census scaffold in a disposable build directory."""

import csv
import hashlib
import json
import os
import shutil
import subprocess
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[2]
sys.path.insert(0, str(ROOT / "research/cost-map"))
import census_corpora as cc
import sweep_params as sweep

TMP = ROOT / "target/probe"
WT = TMP / "tail"
WT.mkdir(exist_ok=True)
for path in ("Cargo.toml", "Cargo.lock", "README.md"):
    shutil.copy(ROOT / path, WT)
for folder in ("src", "examples", "tests", "benches"):
    shutil.copytree(ROOT / folder, WT / folder, dirs_exist_ok=True)


def section(a, b):
    s = cc.CENSUS_MOD_RS
    return s[s.index(a) : s.index(b, s.index(a))]


# Use exactly the existing compact scanner, RLE1 oracle and 10T eligibility test.
with (ROOT / "research/cost-map/results/block-costs.tsv").open() as table:
    evac = [int(row["evac_codes"]) for row in csv.DictReader(table, delimiter="\t")]
body = f"const EVAC: &[usize] = &{evac};\n"
body += section("fn within_cap_counted", "pub struct SavedBlocks")
body += "pub fn scan(corpus_name: &str, data: &[u8]) {\n"
body += section("    let k = Kernels::detect();\n    assert!(data.len()", "    let mut rows =")
body += "    let mut blk_idx = 0usize; let mut r_scratch = runs::Runs::default(); let mut out = Vec::new();\n"
body += section("    loop {\n        let syms = block::SymBuf", "        let huff_syms")
body += """
        let idx = blk_idx;
        blk_idx += 1;
        if corpus_name == "distinct" && ![0,1100,2200,3400].iter().any(|&i| (i..i+32).contains(&idx)) {continue}
        let takes_runs = runs::takes_runs_compact(&b);
"""
body += section("        // Run MTF front", "        let is_open_1t")
body += """
        print!("{corpus_name}\\t{idx}\\t{n}\\t{out_bytes}\\t{mtf_runs}\\t{is_open_10t}");
        if is_open_10t {open::tails(r_scratch.records(), n as u32, b.orig_ptr, (corpus_name=="wikidata").then(||EVAC[idx]))}
        else {println!("\\t-")}
    }
}
"""
with (WT / "src/lib.rs").open("a") as f:
    f.write(
        "\npub mod tail_census { #![allow(unused)] use crate::{bits,block,bwt,open,runs,Kernels};\n"
        + body
        + "\n}\n"
    )
# Reuse the all-edge reference and dictionary length extraction; independently
# accumulate width-weighted band counts and the edited Program dictionary.
helper = sweep.OPEN_HELPER_RS
with (WT / "src/open.rs").open("a") as f:
    reference = helper[
        helper.index("    let mut k = Kernel::default();") : helper.index("    // Count bands")
    ].replace(
        "let (stats, _mark, bits)",
        "k.rle_meta.enabled=true; let limit=LIMIT; let (stats, mark, bits)",
    )
    f.write("\n" + (HERE / "tails.rs").read_text().replace("// SWEEP_REFERENCE", reference))
(WT / "examples/tails.rs").write_text("""
fn main() {
    for arg in std::env::args().skip(1) {
        let (name,path) = arg.split_once('=').unwrap();
        mibz2::tail_census::scan(name,&std::fs::read(path).unwrap());
    }
}
""")
files = [("wikidata", TMP / "x1.bz2"), ("distinct", TMP / "distinct.bz2")] + cc.CORPORA[1:]
for name, spec in [("x1", "wikidata"), ("distinct", "wikidata-distinct")]:
    digest = json.loads((ROOT / f"bench/{spec}.json").read_text())["corpus_sha256"]
    with (TMP / f"{name}.bz2").open("rb") as data:
        assert hashlib.file_digest(data, "sha256").hexdigest() == digest

subprocess.run(
    ["cargo", "build", "--locked", "--profile", "dev", "--example", "tails"],
    cwd=WT,
    check=True,
    env={**os.environ, "CARGO_PROFILE_DEV_OPT_LEVEL": "1", "CARGO_PROFILE_DEV_DEBUG": "0"},
)
with (TMP / "raw.tsv").open("w") as f:
    print(
        "corpus block n decoded runs open m strips bands E H16 L16 L32 L64 L128 L256 trips64 searches fragments missed edits edited P16 P32 P64 P128 P256".replace(
            " ", "\t"
        ),
        file=f,
        flush=True,
    )
    subprocess.run(
        [WT / "target/debug/examples/tails", *(f"{k}={v}" for k, v in files)], stdout=f, check=True
    )

# Unreached paths have no chargeable observables, represented by a dash.
with (TMP / "raw.tsv").open() as source, (HERE / "tails.tsv").open("w") as dest:
    width = len(source.readline().split())
    source.seek(0)
    for line in source:
        cells = line.split()
        assert len(cells) <= width
        print(*(cells + ["-"] * (width - len(cells))), sep="\t", file=dest)
