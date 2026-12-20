"""Combine pinned worker and k_b4_hybrid code in an isolated, safe probe."""
from pathlib import Path
import shutil
import sys

here = Path(__file__).resolve().parent
root = Path(sys.argv[1]) / "src"
directory = root / "open/endpoint/out_scratch_flat"
hill = Path(sys.argv[2]).read_text()
worker = directory.with_suffix(".rs").read_text()


def extract(source, begin, end):
    start = source.index(begin)
    return source[start:source.index(end, start)]


def append(path, text):
    with (root / path).open("a") as stream:
        stream.write("\n" + text + "\n")


def write(name, source):
    # All fragments are inside a forbid(unsafe_code) module.
    assert "unsafe" not in source
    (directory / name).write_text(source)


# Retain the hill harness's exact safe hash, descriptor creation and
# direct tape-side long-word seal. Keep its DAG flattener's semantics
# using initialized slices (hill.rs in the probe).
helpers = (
    extract(hill, "#[inline(always)]\nfn long_hash", "#[target_feature")
    + extract(hill, "#[inline(never)]\nfn push_dag", "struct Work")
    + extract(hill, "#[inline(never)]\nfn seal_long_flat", "#[target_feature")
)
write("hill.in", helpers)

# Keep k_b4_hybrid's register schedule and all splices, using the
# worker's bounds-checked Narrow links. The put operation is the variable.
loop = extract(hill, "    let mut left = b.n;", "    if let Some(st) = stats.as_deref_mut()")
loop = loop.replace("left -= step_w;", "assert!(step_w.wrapping_sub(1) < left); left -= step_w; steps += 1;")
put = extract(loop, "        let word = if wx", "        if aw < bw")
loop = loop.replace(put, "        let word = join::<CUT, COPY, DAG>(&mut a.tape, meta, wx, wy);\n")
write("eliminate.in", "{\n" + loop + "}\n")

# Keep the full worker seal including the directory, cursors, destinations
# and dictionary reset. No interval metadata is enabled on the rank path.
seal = extract(worker, "        let live_nodes_words = L::STRIDE", "        Some(cursors)")
seal = seal.replace("super::super::", "crate::open::")
get = "let (p, wlen) = tape.get(node_word);"
assert seal.count(get) == 1
seal = seal.replace(get, """let tagged = DAG && node_word & hill::DAG_BIT != 0;
                let (p, wlen) = if tagged {
                    (0, meta.dag[(node_word & hill::DAG_MASK) as usize].2 as usize)
                } else {
                    tape.get(node_word)
                };""")
long = "                    let start = spelling.len();"
assert seal.count(long) == 1
seal = seal.replace(long, """                    if tagged {
                        hill::seal_dag(node_word, a as u8, tape.v, meta, long_table, inline16, lens, spelling)
                    } else {
                        hill::seal_flat(tape.bytes(p, wlen), a as u8, long_table, inline16, lens, spelling)
                    }
                } else {
""" + long)
seal = seal.replace("                    code\n                } else {\n                    if tagged",
                    "                    code\n                } else if HILL {\n                    if tagged")
assert seal.count("else if HILL") == 1
write("seal.in", "{\n" + seal + "        cursors\n}\n")

# Only this hook is needed in the shipping pass. Observe what it hands to
# induction. The rank constructor and its entire implementation are intact.
path = root / "open.rs"
site = "            self.induced_rank_edges(\n"
source = path.read_text()
assert source.count(site) == 1
path.write_text(source.replace(site, """            pair_price::capture(self, ns, n, m, thin, thick, out.len() - heads.free_offset(STRIDE));
""" + site))
append("open/endpoint/out_scratch_flat.rs", "pub(crate) mod pair_price;")
append("open/endpoint.rs", "pub(crate) use out_scratch_flat::pair_price;")
append("open.rs", "pub(crate) use endpoint::pair_price;")
append("lib.rs", "extern crate self as mibz2;\npub use open::pair_price::driver;")
(root / "bin").mkdir(exist_ok=True)
(root / "bin/pair_price.rs").write_text("fn main() { mibz2::driver(); }\n")
probe = directory / "pair_price"
probe.mkdir(exist_ok=True)
for file in ("hill.rs", "tape.rs", "verify.rs"):
    shutil.copyfile(here / file, probe / file)
shutil.copyfile(here / "pair_price.rs", directory / "pair_price.rs")
# Existing independent stable LF and Psi oracle, including the true primary
# split. Keep its relative include path under the scratch archive.
common = here.parent / "ordered-lane-settlement/common.rs"
shutil.copyfile(common, probe / "common.rs")
table = "cost-map/results/block-costs.tsv"
(directory.parent / table).parent.mkdir(parents=True, exist_ok=True)
shutil.copyfile(here.parents[1] / table, directory.parent / table)
