#!/usr/bin/env python3
"""Put the body beside the shipped constructor in a copy of the decoder: stage.py COPY v1|v2.
Edits only COPY. Then, in COPY: cargo build --release --example nested_pair, and run it on a .bz2 with a round count."""
import pathlib, shutil, sys

here, root = pathlib.Path(__file__).resolve().parent, pathlib.Path(sys.argv[1]).resolve()
assert root != here.parents[3], "a copy, not the repository"
d = root / "src/open/endpoint/out_scratch_flat"
shutil.copy(here / f"nested_{sys.argv[2]}.rs", d / "nested.rs")
shutil.copy(here / "pair.rs", d / "pair.rs")
def once(p, old, new):
    s = p.read_text()
    if new in s: return
    assert s.count(old) == 1, (p, old, s.count(old))
    p.write_text(s.replace(old, new))
f = root / "src/open/endpoint/out_scratch_flat.rs"
once(f, "mod retained;\n", "mod retained;\nmod nested;\npub mod pair;\n")
old = """        self.rle_meta.reset();
        let most = Self::nodes_most(ns);
        let res = self.induced_out_scratch_flat_with::<Narrow>(
            ns,
            n,
            thin,
            stats,
            most,
            scratch_out,
            Some((m, thick)),
        );
"""
new = """        self.rle_meta.reset();
        let most = Self::nodes_most(ns);
        let t = pair::before(n, m, thin, thick, &self.edges[..3 * ns]);
        let res = self.induced_out_scratch_flat_with::<Narrow>(
            ns,
            n,
            thin,
            stats,
            most,
            scratch_out,
            Some((m, thick)),
        );
        let raw: &[Band] = &self.bands;
        pair::after(t, n, m, thin, thick, raw.iter().map(|b| b.0), &self.inline16, &self.lens, &self.spelling, self.rle_meta.enabled);
"""
once(f, old, new)
for f, m in (("src/open/endpoint.rs", "out_scratch_flat"), ("src/open.rs", "endpoint"), ("src/lib.rs", "open")):
    once(root / f, f"\nmod {m};", f"\npub mod {m};")
(root / "examples/nested_pair.rs").write_text("""fn main() {
    let a: Vec<String> = std::env::args().collect();
    let data = std::fs::read(&a[1]).unwrap();
    mibz2::open::endpoint::out_scratch_flat::pair::drive(&data, a[2].parse().unwrap());
}
""")
print("staged", root)
