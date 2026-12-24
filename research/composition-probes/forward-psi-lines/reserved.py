"""Build the reserved and supplemental panels. Do not substitute the original v04."""

import bz2
import csv
import hashlib
import io
from pathlib import Path
import subprocess as sp
import sys
import tarfile

from oracle import BASE, ROOT, driver

URL = "https://dumps.wikimedia.org/enwiki/20261201/enwiki-20261201-pages-articles.xml.bz2"
out = Path(sys.argv[1]).resolve()
windows = Path(sys.argv[2]).resolve()
out.mkdir(exist_ok=True, parents=True)


def span(first):
    """Inclusive compressed offsets of one candidate window."""
    return first, first + 1_999_999


def digest(p):
    """Stream the digests of the exact inputs and references."""
    with p.open("rb") as f:
        return hashlib.file_digest(f, "sha256").hexdigest()


def download(path, first, last):
    """Use the offline range if present. Check resulting files against the archive."""
    if not path.exists():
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
                URL,
            ]
        )
        assert len(data) == 2_000_000
        path.write_bytes(data)
    assert path.stat().st_size == 2_000_000
    print(path.name, first, last, digest(path), flush=True)


known = {f"u{i:02}": span(500_000_000 + 2_100_000_000 * i) for i in range(12)}
for suffix in [
    "enwiki-fallback-route/results/windows.tsv",
    "front-written-rank-table/results/heldout-windows.tsv",
]:
    with (ROOT / "research/composition-probes" / suffix).open() as f:
        for row in csv.DictReader(f, delimiter="\t"):
            known[row["window"]] = int(row["first_byte"]), int(row["last_byte"])
assert len(known) == 36
fresh = [span(1_734_000_000 + 2_005_000_000 * i) for i in range(12)]
fresh.append(span(250_000_000))
overlap = {}
for i, (lo, hi) in enumerate(fresh):
    for label, (a, b) in known.items():
        shared = min(b, hi) - max(a, lo) + 1
        if shared > 0:
            overlap[i, label] = shared
    assert all(end < lo or begin > hi for begin, end in fresh[:i])
assert overlap == {(4, "e04"): 1_332_073}
print("registered compressed overlaps", overlap)
raws = [out / f"v{i:02}" for i in range(len(fresh))]
for p, (first, last) in zip(raws, fresh, strict=True):
    download(p, first, last)
sp.run([windows, out, *raws], check=True, cwd=ROOT)
chunks = [out / (raw.name + ".blocks.bz2") for raw in raws]
original = chunks[:12]
clean = original.copy()
clean[4] = chunks[12]
assert len(set(clean)) == 12 and chunks[4] not in clean
for name, parts in [("vwiki", original), ("vclean", clean)]:
    (out / (name + ".bz2")).write_bytes(b"".join(p.read_bytes() for p in parts))

with tarfile.open(fileobj=io.BytesIO(driver.git("archive", BASE, "docs/journal"))) as tf:
    paths = sorted(
        m.name for m in tf if m.isfile() and m.name.endswith(".md") and m.name.count("/") > 2
    )
    prose = b"".join(tf.extractfile(p).read() for p in paths)
print(len(paths), "nested Markdown files", len(prose), "bytes", hashlib.sha256(prose).hexdigest())
copies = (48_000_000 + len(prose) - 1) // len(prose)
(out / "journal-subdirs.bz2").write_bytes(bz2.compress(prose, 9) * copies)
files = [*raws, *chunks]
for name in ["journal-subdirs", "vwiki", "vclean"]:
    src = out / (name + ".bz2")
    dst = out / (name + ".out")
    with dst.open("wb") as f:
        sp.run(["lbzip2", "-dc", "-n2", src], check=True, stdout=f)
    files.extend([src, dst])
assert (out / "journal-subdirs.out").read_bytes() == prose * copies
for p in files:
    print(digest(p), " ", p.name, sep="")
