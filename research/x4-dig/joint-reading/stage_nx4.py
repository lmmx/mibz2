"""NX4 probe (research only): the stage_nx synthetic Huffman-shaped chain hosted in Open
endpoint elimination (`FlatSliceElim::eliminate`, src/open/endpoint/out_scratch_flat.rs: one
dependent linked-list chain, the induction's main loop). Arms: S (standalone, after the
elimination), J (paced by rows eliminated: before each step, the batches due for the rows
consumed so far). Timer slot 3 ("host") is thread-CPU around `eliminate`.

Usage: python3 -B stage_nx4.py ORACLE_TREE DEST
"""
import importlib.util, shutil, sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
spec = importlib.util.spec_from_file_location("nx2", HERE / "stage_nx2.py")
nx2 = importlib.util.module_from_spec(spec)
spec.loader.exec_module(nx2)

PATCHES = nx2.PATCHES[:5] + [
    ("src/open/endpoint/out_scratch_flat.rs",
     "        let (mut left, mut taken) = (*remaining, *steps);\n        while left != 0 && !self.tape.failed {\n",
     """        let (mut left, mut taken) = (*remaining, *steps);
        let _sp = crate::jr::start(3);
        let nx = crate::jr::nx_mode();
        let mut syn = crate::jr::Syn::new();
        let total = if nx == 1 || nx == 3 { (crate::jr::nsyms() * 100 / 208 / 4) as u64 } else { 0 };
        let n0 = left;
        let ratio = if nx == 3 { (total << 16) / (n0.max(1) as u64) } else { 0 };
        let mut done = 0u64;
        while left != 0 && !self.tape.failed {
            if nx == 3 {
                let want = (((n0 - left) as u64 * ratio) >> 16).min(total);
                while done < want {
                    done += 1;
                    syn.batch();
                }
            }
"""),
    ("src/open/endpoint/out_scratch_flat.rs",
     "        (*remaining, *steps) = (left, taken);\n    }\n}",
     """        while done < total {
            done += 1;
            syn.batch();
        }
        syn.done();
        _sp.stop();
        (*remaining, *steps) = (left, taken);
    }
}"""),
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
