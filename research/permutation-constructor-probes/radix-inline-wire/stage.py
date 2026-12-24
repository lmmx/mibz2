"""Install an observer only in the disposable export made by run.sh."""
from pathlib import Path
import sys

stage = Path(sys.argv[1]).resolve()
assert not (stage / ".git").exists() and (stage / "probe-export").exists()
source = Path(__file__).resolve().parent
p = stage / "src/open.rs"
text = p.read_text()
cut = """                &mut self.rle_meta,
            );
        } else {
            let mut stream = starts(thin);"""
assert text.count(cut) == 1
p.write_text(text.replace(cut, """                &mut self.rle_meta,
            );
            if self.rle_meta.enabled && self.rle_meta.valid && !wide {
                radix::observe::<CHUNK, STRIDE>(out, &self.spill, heads, &self.bands, &cursors,
                    bits, mark, &self.edges[..m as usize], &self.rle_meta, self.lens.len());
            }
        } else {
            let mut stream = starts(thin);""") + '\nmod radix;\n')
(stage / "src/open/radix.rs").write_bytes((source / "radix.rs").read_bytes())
with (stage / "src/lib.rs").open("a") as f:
    f.write("""
pub fn probe(data: &[u8]) -> usize {
    placed::contiguous::budget::attempt_budget(data, 1, placed::contiguous::MAX_OUTPUT)
        .expect("all programs accepted").0.len()
}
""")
(stage / 'examples/probe.rs').write_text("""
fn main() {
    let b = std::fs::read(std::env::args().nth(1).unwrap()).unwrap();
    assert_eq!(mibz2::probe(&b), 209700196);
}
""")
with (stage / "src/open/outq.rs").open("a") as f:
    f.write('\n#[path = "fragments.rs"] mod fragments;\n')
(stage / "src/open/fragments.rs").write_bytes((source / "fragments.rs").read_bytes())
