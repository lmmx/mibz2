"""Install a constructor and a matched comparator only in a checked archive."""

import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
dest = Path(sys.argv[1]).resolve()
assert dest.parent == HERE.parents[2] / "target" and not (dest / ".git").exists()
assert (dest / "probe-export").is_file()


def sub(s, old, new):
    assert s.count(old) == 1, old
    return s.replace(old, new)


src = dest / "src"
root = src / "open.rs"
root.write_text(
    sub(
        root.read_text(),
        "return self.induced_out_scratch_flat(ns, n, thin, stats, tail);",
        "return paired::pair(self,ns,n,thin,stats,tail);",
    )
    + "\npub(crate) mod paired;\n"
)
(src / "open/paired.rs").write_bytes((HERE / "paired.rs").read_bytes())
with (src / "lib.rs").open("a") as f:
    print("\npub use open::paired::run as cell_trial;", file=f)

osf = src / "open/endpoint/out_scratch_flat.rs"
s = osf.read_text()
begin = s.index("        begin_inline_reset(", s.index("fn induced_out_scratch_flat_with<"))
seal = s[begin : s.index("        Some(cursors)", begin)]
# Same long lookup, dictionary sequence, raw mass, split and flags.
seal = seal.replace("super::super::", "crate::open::")
seal = sub(seal, "let mut id = L::next(live, 0, 0);", "let mut id = state.first;")
seal = sub(
    seal,
    """let node_width = live[id as usize * L::STRIDE + L::STRIDE - 2];
                let node_word = live[id as usize * L::STRIDE + L::STRIDE - 1];""",
    "let (next, node_width, node_dst, node_word) = order::final_slot(live[id as usize]);",
)
seal = sub(
    seal,
    "let dst = live[id as usize * L::STRIDE + L::BOTTOM] + in_node;",
    "let dst=node_dst+in_node;",
)
seal = sub(seal, "id = L::next(live, id, 0);", "id=next;")
assert "L::" not in seal and "unsafe" not in seal
osf.write_text(s + "\nmod owner;\n")
kernel = osf.with_suffix("") / "owner.rs"
kernel.write_text(sub((HERE / "kernel.rs").read_text(), "        // SEAL", seal.rstrip()))
kernel.with_suffix("").mkdir()
(kernel.with_suffix("") / "order.rs").write_bytes((HERE / "order.rs").read_bytes())
