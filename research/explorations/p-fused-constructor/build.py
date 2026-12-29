"""Assemble a named research arm in a fresh directory. G is unmodified V6."""
import argparse
from pathlib import Path
import sys

HERE = Path(__file__).resolve().parent
sys.dont_write_bytecode = True
sys.path.insert(0, str(HERE.parent / "compressed-front-end/guarded"))
import build as guarded

def change(path, before, after):
    text = path.read_text()
    assert text.count(before) == 1, (path, before)
    path.write_text(text.replace(before, after))

def cap(src):
    change(src / "joined/dense.rs",
           "3 * (max_len / (LIMIT as usize + 1) + 4 + BATCH / 4) + 2",
           """// At entry to the first batch at most two pieces of the initial
        // run exist. Each later batch inherits at most NARROW_STRIPS + 4
        // records (see 'many'). Each symbol can begin at most one strip.
        // A split at the primary row can add one more. Replays rewind,
        // never append twice. Allow four spare records and the final
        // wide store even for malformed data. Keep the tighter original
        // row bound where it wins.
        let by_rows = max_len / (LIMIT as usize + 1) + 4 + BATCH / 4;
        let by_batches = NARROW_STRIPS + 4 + BATCH + 4;
        3 * by_rows.min(by_batches) + 2""")

def borrow(src):
    """Pass the rank front's immutable strips through to the reader."""
    p = src / "open.rs"
    change(p, "let need = (5 * ns + 4 * Self::nodes_most(ns)).max(m as usize);",
           """// The header needs only the image. Preserve the original
        // availability of the 1,024-word LONG table even on small blocks.
        let header = (2 * ns).max((5 * ns).min(1024));
        let need = (header + 4 * Self::nodes_most(ns)).max(m as usize);""")
    change(p, "        self.edges[..3 * ns].copy_from_slice(&r.strips);\n", "")
    change(p, "let cursors = self.induced_rank_edges(\n            ns,",
           "let cursors = self.induced_rank_edges(\n            Some(&r.strips),\n            ns,")
    change(p, "            self.induced_rank_edges(\n                ns,",
           "            self.induced_rank_edges(\n                None,\n                ns,")
    p = src / "open/endpoint/out_scratch_flat.rs"
    change(p, "Direct retained-rank `Narrow` construction on `edges[0..3*ns]`",
           "Direct retained-rank `Narrow` construction on borrowed strips or `edges[0..3*ns]`")
    change(p, "Returns `None` without modifying `edges[0..3*ns]`",
           "Returns `None` without modifying the source strips")
    change(p, "fn induced_rank_edges(\n        &mut self,",
           "fn induced_rank_edges(\n        &mut self,\n        strips: Option<&[u32]>,")
    change(p, "Some((m, thick)),", "Some((m, thick, strips)),")
    change(p, "rank: Option<(u32, &[u32; 256])>", "rank: Option<(u32, &[u32; 256], Option<&[u32]>)>")
    prefix = "let nodes_words = L::STRIDE * most;\n        #[cfg(feature = \"retained-ranks\")]\n        "
    change(p, prefix + "let hdr_words = if rank.is_some() { 5 * ns } else { 4 * ns };",
           prefix + """let hdr_words = match rank {
            Some((_, _, Some(_))) => (2 * ns).max((5 * ns).min(1024)),
            Some(_) => 5 * ns,
            None => 4 * ns,
        };""")
    change(p, "let direct = rank.map(|(m, thick)| {", "let direct = rank.map(|(m, thick, strips)| {")
    change(p, "let (strips_raw, image) = hdr.split_at_mut(3 * ns);",
           """let (strips_raw, image): (&[u32], &mut [u32]) = match strips {
                Some(s) => (s, hdr),
                None => {
                    let (s, image) = hdr.split_at_mut(3 * ns);
                    (&*s, image)
                }
            };""")
    change(src / "open/endpoint/out_scratch_flat/retained.rs",
           "directly into `image` (`edges[3*ns..5*ns]`)", "directly into `image` (two words per strip)")

ARMS = {"G": [], "C": [cap], "B": [cap, borrow]}

def make(tree, arm, apart=False):
    assert not tree.exists()
    guarded.build(tree, apart)
    expected = ("4d2801a2a3475486065ef0e8c005ae7a0a5501ea0979765ec30634f02c304a5a"
                if apart else "15a4ae5d7080527c598b51f419bc3730b14c2f783d35af7c8e482e6cbbbcba98")
    assert guarded.v5.join.identity(tree) == expected
    for transform in ARMS[arm]:
        transform(tree / "src")
    return guarded.v5.join.identity(tree)

if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("arm", choices=ARMS)
    parser.add_argument("destination", type=Path)
    parser.add_argument("--apart", action="store_true")
    args = parser.parse_args()
    print(args.arm, args.apart, make(args.destination.resolve(), args.arm, args.apart))
