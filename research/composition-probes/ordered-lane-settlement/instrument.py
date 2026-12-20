"""Add a capture call and private benchmark module in the temporary source tree."""
import json
from pathlib import Path
import sys

root = Path(sys.argv[1])
path = root / "src/open.rs"
target = "            match self.tour.try_walk_settle(\n                &mut self.edges[..m as usize],"
source = path.read_text()
assert source.count(target) == 1
instrumented = source.replace(target, "            lane_probe::capture(self, m, mark, bits, n);\n" + target)
module = json.dumps(str(Path(__file__).with_name("kernel.rs").resolve()))
path.write_text(instrumented + f"\n#[path={module}]\npub(crate) mod lane_probe;\n")
with (root / "src/lib.rs").open("a") as lib:
    lib.write("\npub use open::lane_probe::driver;\n")
bin_path = root / "src/bin/price.rs"
bin_path.parent.mkdir(exist_ok=True)
bin_path.write_text("fn main() { mibz2::driver(); }\n")
