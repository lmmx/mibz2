"""Compare byte equality and acceptance, keeping three libbzip2 policies distinct."""

import bz2
from collections import Counter
import sys

from cases import first_stream, fixtures, lib, rust
from compare import suite


def strict(data):
    """Require at least one complete stream and reject every broken suffix."""
    out = bytearray()
    if not data:
        return None
    while data:
        reader = bz2.BZ2Decompressor()
        try:
            out += reader.decompress(data)
        except OSError:
            return None
        if not reader.eof:
            return None
        assert len(reader.unused_data) < len(data)
        data = reader.unused_data
    return bytes(out)


def compare(exe):
    """Report observation counts and unique byte strings for each outcome."""
    golden = dict(fixtures())
    counts = Counter()
    unique = set()
    for name, data in suite():
        mib = rust(exe, "serial", data)
        first, py, complete = first_stream(data), lib(data), strict(data)
        if isinstance(mib, bytes):
            assert complete == py == mib
            if first == mib:
                group = "identical bytes"
            else:
                assert data == golden["concat"] and first == b"A" and mib == b"AB"
                group = "complete concatenation"
        elif complete is not None:
            assert mib == "Randomised" and first == py == complete
            group = "randomised flag"
        elif isinstance(py, bytes):
            if not data:
                assert py == b"" and mib == "Empty" and first == "BZ(-7)"
                group = "zero input bytes"
            elif data == golden["concat-bad"]:
                assert first == py == b"A" and mib.startswith("BlockCrc")
                group = "bad block CRC in second stream"
            else:
                assert data == golden["junk"] and first == py == b"A" and mib == "TrailingData"
                group = "trailing junk"
        elif isinstance(first, bytes):
            assert first == b"A" and name.startswith("concat.") and 36 < len(data) < 72
            group = "incomplete second stream"
        else:
            group = "all reject"
        c = "first ok" if isinstance(first, bytes) else first
        key = (
            group,
            c,
            "ok" if isinstance(py, bytes) else "reject",
            "ok" if complete is not None else "reject",
            "ok" if isinstance(mib, bytes) else "reject",
        )
        counts[key] += 1
        unique.add((key, data))
    assert counts.total() == 1577 and len(unique) == len({data for _, data in unique}) == 1446
    distinct = Counter(k for k, _ in unique)
    print(
        "category",
        "lib-first",
        "Python-bz2",
        "strict-chain",
        "Rust-serial",
        "observations",
        "distinct",
        sep="\t",
    )
    for k, n in sorted(counts.items()):
        print(*k, n, distinct[k], sep="\t")


if __name__ == "__main__":
    compare(sys.argv[1])
