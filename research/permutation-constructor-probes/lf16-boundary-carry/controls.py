"""Create the reserved external controls. Use SHA-256 to check an offline replay."""

import bz2
import hashlib
import io
from pathlib import Path
import subprocess as sp
import sys
import tarfile

from build import BASE, ROOT, git

DUMP = "https://dumps.wikimedia.org/enwiki/20261201/enwiki-20261201-pages-articles.xml.bz2"
out = Path(sys.argv[1]).resolve()
windows = Path(sys.argv[2]).resolve()
out.mkdir(exist_ok=True, parents=True)
raws = []
for i in range(12):
    first = 500_000_000 + 2_100_000_000 * i
    last = first + 1_999_999
    raw = out / f"u{i:02}"
    if not raw.exists():
        data = sp.check_output(
            [
                "curl",
                "-fsSL",
                "--retry",
                "3",
                "--max-filesize",
                "2000000",
                "-r",
                f"{first}-{last}",
                DUMP,
            ]
        )
        assert len(data) == 2_000_000
        raw.write_bytes(data)
    assert raw.stat().st_size == 2_000_000
    print(raw.name, first, last, hashlib.sha256(raw.read_bytes()).hexdigest(), flush=True)
    raws.append(raw)
sp.run([windows, out, *raws], check=True, cwd=ROOT)
chunks = [out / (raw.name + ".blocks.bz2") for raw in raws]
(out / "articles.bz2").write_bytes(b"".join(p.read_bytes() for p in chunks))
with tarfile.open(fileobj=io.BytesIO(git("archive", BASE, "docs"))) as tf:
    paths = sorted(
        m.name
        for m in tf
        if m.isfile() and m.name.endswith(".md") and not m.name.startswith("docs/journal/")
    )
    prose = b"".join(tf.extractfile(p).read() for p in paths)
print(len(paths), "markdown files", len(prose), "bytes", hashlib.sha256(prose).hexdigest())
copies = (48_000_000 + len(prose) - 1) // len(prose)
(out / "docs.bz2").write_bytes(bz2.compress(prose, 9) * copies)
files = [*raws, *chunks]
for name in ["docs", "articles"]:
    src = out / (name + ".bz2")
    dst = out / (name + ".out")
    with dst.open("wb") as f:
        sp.run(["lbzip2", "-dc", "-n2", src], check=True, stdout=f)
    files.extend([src, dst])
assert (out / "docs.out").read_bytes() == prose * copies
for p in files:
    print(hashlib.sha256(p.read_bytes()).hexdigest(), " ", p.name, sep="")
