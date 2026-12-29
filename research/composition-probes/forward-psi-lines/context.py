"""Verify the later scheduled comparison and report only two descriptive input cells."""

import hashlib
import json
from pathlib import Path
import statistics as stats
import sys
import tarfile

pin = "51ec555ab35d71d2bc43a6a87ed1ec205a912a2b"
archive = Path(sys.argv[1])
assert (
    hashlib.sha256(archive.read_bytes()).hexdigest()
    == "b266f25ca6c7d8b2b1f6cef9895fb9181f043f226f76f476854a25de32bcccef"
)
with tarfile.open(archive) as tf:

    def read(name):
        """Read a fixed member without extracting the archive."""
        return tf.extractfile("run-20261224T143615Z/" + name).read().decode()

    assert read("commit.txt").strip() == pin
    hashes = {name: h for h, name in (line.split() for line in read("inputs.sha256").splitlines())}
    rows = [json.loads(line) for line in read("rows.jsonl").splitlines()]

for source, n, sha in [
    ("text-x8", 49619800, "31b3149e653eefc5bd33c04482c0d3c41bf2ab115b772fff306e61e5bbc3a355"),
    ("pattern", 100400000, "c0d7a6d4cccdb34571d9bcd4bfd47527708d278aaaa0f2f3ce778a2292e29691"),
]:
    assert hashes[source] == sha
    print(source, n, sha)
    for arm in ("pool", "pool-c6"):
        group = [
            r
            for r in rows
            if r["input"] == source
            and r["build"] == "default"
            and r["place"] == "all"
            and r["threads"] == 10
            and r["arm"] == arm
        ]
        assert sorted(r["round"] for r in group) == list(range(12))
        assert all(r["bytes"] == n and r["crc"] == "00000000" for r in group)
        print(
            arm,
            "median ms wall CPU",
            *(f"{1000 * stats.median(r[k] for r in group):.3f}" for k in ("wall", "cpu")),
        )
