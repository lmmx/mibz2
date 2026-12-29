"""Pass a copy of the unedited arrows to the local Program instrument."""

import sys
from pathlib import Path

here = Path(__file__).resolve().parent
tree = Path(sys.argv[1]).resolve()
assert tree.parent == here.parents[2] / "target"
assert (tree / "probe-export").is_file() and not (tree / ".git").exists()
p = tree / "src/open/out_tail_tour/program.rs"
s = p.read_text()
a = "        let (codes, spelled) = (o.lens.len(), o.spelling.len());"
b = "        self.len = end;"
assert s.count(a) == s.count(b) == 1
s = s.replace(a, a + "\n        let unedited = o.edges[..m].to_vec();")
s = s.replace(b, b + "\n        solve::measure(self,scratch,&unedited,bits,root,codes);")
p.write_text(s + '\n#[path="solve.rs"] mod solve;\n')
for f in ["solve.rs", "book.rs", "grammar.rs", "tables.txt"]:
    p.with_name(f).write_bytes((here / f).read_bytes())
lib = tree / "src/lib.rs"
with lib.open("a") as f:
    f.write("""
pub fn replay(data: &[u8]) {
    let (bytes, _)=placed::contiguous::budget::attempt_budget(data,1,placed::contiguous::MAX_OUTPUT)
        .expect("original direct attempt");
    let n=std::env::var("QUOTA_BYTES").ok().map(|s|s.parse::<usize>().unwrap()).unwrap_or(209700196);
    assert_eq!(bytes.len(),n);
    assert!(bytes==decode_parallel(data,1).expect("stock public"));
}
""")
(tree / "examples/probe.rs").write_text("""
fn main() {
    let b=std::fs::read(std::env::args().nth(1).unwrap()).unwrap();
    mibz2::replay(&b)
}
""")
