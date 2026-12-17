"""NX3 probe (research only): the stage_nx synthetic Huffman-shaped chain hosted in Open
construction's wiring (`wire_fwd_edges` / `wire_xor_edges`, the OutQ-to-edges scatter of the
construct finish). Arms: S (standalone, after the wiring), J (paced through the bands: a
fixed-point share of the block's 4-lookup batches per retained row, issued per band). Timer
slot 3 ("host") is thread-CPU around each wiring function.

Usage: python3 -B stage_nx3.py ORACLE_TREE DEST
"""
import importlib.util, shutil, sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
spec = importlib.util.spec_from_file_location("nx2", HERE / "stage_nx2.py")
nx2 = importlib.util.module_from_spec(spec)
spec.loader.exec_module(nx2)

PRE = """    let _sp = crate::jr::start(3);
    let nx = crate::jr::nx_mode();
    let mut syn = crate::jr::Syn::new();
    let total = if nx == 1 || nx == 3 { crate::jr::nsyms() * 100 / 208 / 4 } else { 0 };
    let ratio = if nx == 3 { ((total as u64) << 16) / (MROWS.max(1) as u64) } else { 0 };
    let (mut acc, mut left) = (0u64, total);
"""
PACE = """            if nx == 3 {
                acc += ratio * SPAN as u64;
                while acc >= 1 << 16 && left > 0 {
                    acc -= 1 << 16;
                    left -= 1;
                    syn.batch();
                }
            }
"""
POST = """    for _ in 0..left {
        syn.batch();
    }
    syn.done();
    _sp.stop();
"""

PATCHES = nx2.PATCHES[:5] + [
    # wire_xor_edges
    ("src/open.rs",
     "    edges: &mut [u32],\n) -> u32 {\n    edges[..m].fill(0);\n",
     "    edges: &mut [u32],\n) -> u32 {\n" + PRE.replace("MROWS", "m") + "    edges[..m].fill(0);\n"),
    ("src/open.rs",
     "        for &band in bslice {\n            let bend = band.end();\n",
     "        for &band in bslice {\n            let bend = band.end();\n" + PACE.replace("SPAN", "(bend - k)")),
    ("src/open.rs",
     "            k = bend;\n        }\n    }\n    predecessor\n}",
     "            k = bend;\n        }\n    }\n" + POST + "    predecessor\n}"),
    # wire_fwd_edges
    ("src/open.rs",
     "    let collect_aa = rle_meta.enabled && rle_meta.valid && !wide;\n    let mask = (1u32 << bits) - 1;\n",
     PRE.replace("MROWS", "bands.last().map_or(1, |b| b.end() as usize)") + "    let collect_aa = rle_meta.enabled && rle_meta.valid && !wide;\n    let mask = (1u32 << bits) - 1;\n"),
    ("src/open.rs",
     "            let span = (bend - k) as usize;\n            let dst = b.dst() as usize;\n",
     "            let span = (bend - k) as usize;\n" + PACE.replace("SPAN", "span") + "            let dst = b.dst() as usize;\n"),
    ("src/open.rs",
     "    if collect_aa {\n        rle_meta.aa_band_starts[256] = rle_meta.aa_bands.len() as u32;\n    }\n}",
     "    if collect_aa {\n        rle_meta.aa_band_starts[256] = rle_meta.aa_bands.len() as u32;\n    }\n" + POST + "}"),
]


def main():
    src, dest = Path(sys.argv[1]).resolve(), Path(sys.argv[2]).resolve()
    if dest.exists():
        shutil.rmtree(dest)
    shutil.copytree(src, dest)
    for rel, old, new in PATCHES:
        p = dest / rel
        t = p.read_text()
        if t.count(old) != 1:
            raise SystemExit(f"{rel}: expected 1 match, found {t.count(old)}: {old[:60]!r}")
        p.write_text(t.replace(old, new, 1))
    d = dest / "examples/jr.rs"
    t = d.read_text()
    t = t.replace("    let blocks = mibz2::jr::freeze(&arm);",
                  "    let blocks = mibz2::jr::freeze(&arm);\n    mibz2::jr::nx_set(&arm);")
    d.write_text(t)
    print(f"staged at {dest}")


if __name__ == "__main__":
    main()
