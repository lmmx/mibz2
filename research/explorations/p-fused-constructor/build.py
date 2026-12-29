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

def skip(src):
    """Skip speculative writes for empty second-level groups."""
    p = src / "joined/fast.rs"
    change(p, "            // SAFETY of the pointers: `w`", """            // This length has not closed a root, or the cell budget
            // truncated it to zero roots. Carry the canonical boundary
            // forward. Leave i at the first outstanding shorter code.
            if r == w {
                from = to;
                continue;
            }
            // SAFETY of the pointers: `w`""")
    change(p, """            // shorter codes under the first of these entries: mostly none to two
            let stop = if r == w { i } else { at[l] as usize };
            for _ in 0..2 {
                let k = *keys.add(i);
                let go = usize::from(i < stop);
                let n = go << ((l as u32).wrapping_sub(u32::from(k)) & 31);
                fill(sub.add(o), k, n);
                (i, o) = (i + go, o + n);
            }""", """            // Only shorter codes still awaiting a completed root.
            let stop = at[l] as usize;""")
    change(p, """            let n = if r == w {
                0
            } else {
                ((r as u32) << 10).min(to) - from >> (20 - l)
            } as usize;""", """            let n = ((((r as u32) << 10).min(to) - from) >> (20 - l)) as usize;""")

def position(src):
    import hashlib
    patch = HERE.parent / "compressed-front-end/join/patches/other-branch/b2v9.patch"
    assert hashlib.sha256(patch.read_bytes()).hexdigest() == "95076854acc4473b16db6cc428d4aa20772b71e1a86833bba5dff0549063f83b"
    guarded.v5.join.apply(patch, src.parent)

def tails(src):
    """Drain eight identical trailing lengths at once, retaining >=3 scalar symbols."""
    p = src / "joined/fast.rs"
    change(p, "    let keys = z.keys.as_mut_ptr();", """    // Bzip2 tables often end in a long run of equally rare symbols.
    // They occupy the end of their length's bucket in symbol order.
    // Leave its lower part and all other buckets to the two-ended loop.
    let mut remaining = alpha;
    let mut upper = [0u32; 24];
    upper.copy_from_slice(&at[1..25]);
    while remaining >= 11 {
        let f = remaining - 8;
        let l = z.lens[f];
        if z.lens[f..remaining] != [l; 8] {
            break;
        }
        let end = upper[l as usize] as usize;
        let start = end - 8;
        let initial = L::cell(0, 0) as u32 + f as u32 * L::STEP + l as u32;
        for (j, slot) in z.keys[start..end].iter_mut().enumerate() {
            *slot = (initial + j as u32 * L::STEP) as u16;
        }
        upper[l as usize] = start as u32;
        remaining = f;
    }
    let keys = z.keys.as_mut_ptr();""")
    change(p, "let (mut lo, mut hi) = ([0u32; 24], [0u32; 24]);", "let (mut lo, mut hi) = ([0u32; 24], upper);")
    change(p, "        std::ptr::copy_nonoverlapping(at.as_ptr().add(1), hi.as_mut_ptr(), 24);\n", "")
    change(p, "let (mut f, mut g) = (len, len.add(alpha - 1));", "let (mut f, mut g) = (len, len.add(remaining - 1));")
    change(p, "first + (alpha as u32 - 1) * L::STEP", "first + (remaining as u32 - 1) * L::STEP")

ARMS = {"G": [], "C": [cap], "B": [cap, borrow],
        "H": [cap, skip], "P": [cap, position], "T": [cap, skip, tails]}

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
