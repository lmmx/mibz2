"""Join contiguous dump pieces first. Expose two counters only in a pinned export."""

from pathlib import Path
import sys
import hashlib
import json

here = Path(__file__).resolve().parent
root = here.parents[2]
stage = Path(sys.argv[1]).resolve()
assert stage.parent == root / "target" and (stage / "probe-export").is_file()
assert not (stage / ".git").exists()
manifest = json.loads((root / "bench/wikidata-distinct.json").read_text())
with (stage / "prefix").open("wb") as f:
    for i, chunk in enumerate(manifest["chunks"][:4]):
        assert chunk["name"] == f"c{i:02d}"
        data = (Path(sys.argv[2]) / (chunk["name"] + ".bin")).read_bytes()
        assert hashlib.sha256(data).hexdigest() == chunk["sha256"]
        assert chunk["offset"] == f.tell()
        f.write(data)
        print(chunk["name"], len(data), data[:4].hex(), chunk["sha256"])

p = stage / "src/open.rs"
s = p.read_text()
anchor = "        if captured.is_some() {\n            kernel_hit!(ProgramCaptured);"
assert s.count(anchor) == 1
p.write_text(
    s.replace(
        anchor,
        anchor + "\n            STRAND_COUNT.set(Some((stats.retained, stats.bands, root)));",
    )
    + """
std::thread_local! {
    pub(crate) static STRAND_COUNT: std::cell::Cell<Option<(usize,usize,u32)>> =
        const { std::cell::Cell::new(None) };
}
"""
)
p = stage / "src/placed/contiguous.rs"
p.write_text(p.read_text() + "\n" + (here / "route.rs").read_text().split("\n", 1)[1])
with (stage / "src/lib.rs").open("a") as f:
    f.write("\npub use placed::contiguous::strand_route;\n")
(stage / "examples/strand_route.rs").write_text(
    """
fn main() {
    let data = std::fs::read(std::env::args().nth(1).unwrap()).unwrap();
    mibz2::strand_route(&data);
}
"""
)
