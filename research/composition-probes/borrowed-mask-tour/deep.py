"""Repeat only the actual prefix and replay late, admitted error cases."""

import bz2
import random
import subprocess
from pathlib import Path

here = Path(__file__).resolve().parent
target = here.parents[2] / "target/borrowed-mask-tour"
folder = target / "dispatch"
pool = (folder / "src/pooled.rs").read_text()
finder = pool[
    pool.index("#[derive(Clone, Copy)]\nstruct Pattern") : pool.index(
        "/// Every block magic in `data`, ascending"
    )
]
policy = (here / "prefix.rs").read_text()
gate = policy[policy.index("fn dispatch_list") : policy.index("    if reuse {")]
gate = (
    gate.replace(
        "fn dispatch_list(data: &[u8], workers: usize, reuse: bool)",
        "fn probe(data: &[u8], workers: usize)",
    )
    + "    Some(jobs)\n}\n"
)
code = (
    (here / "deep.rs")
    .read_text()
    .replace("// INSERT FINDER", finder)
    .replace("// INSERT PREFIX", gate)
)
path = folder / "deep.rs"
path.write_text(code)
exe = folder / "deep"
subprocess.run(
    [
        "rustc",
        "--edition=2021",
        "-Copt-level=3",
        "-Ccodegen-units=1",
        "-Clto=fat",
        "--extern",
        f"mibz2={folder}/libmibz2_dispatch.rlib",
        path,
        "-o",
        exe,
    ],
    check=True,
)
# Move a real block magic's 4-byte probe to either side of the sample
# boundary, using full bzip2 streams. The payload is unchanged.
gaps = (here / "data/gaps.tsv").read_text().splitlines()
bit = int(gaps[20].split()[1])
q = 4 * (bit // 32 + 1)
r = random.Random(12970)
empty = bz2.compress(b"")
offsets = {}
for k in range(1, 1000):
    candidate = bz2.compress(r.randbytes(k))
    offsets[len(candidate) % len(empty)] = candidate
    if len(offsets) == len(empty):
        break
for delta in [-4, 0, 4]:
    need = (512 << 10) + delta - q
    head = offsets[need % len(empty)]
    pad = head + empty * ((need - len(head)) // len(empty))
    assert len(pad) == need
    (target / f"pad{delta}.bz2").write_bytes(pad)
subprocess.run(["taskset", "-c", "0,2,4", exe, target], check=True)
