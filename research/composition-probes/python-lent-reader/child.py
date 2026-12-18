"""One isolated Python consumer for examples/ab.rs. No shell work in the timed region."""

import hashlib
import io
import json
import resource
import sys
import time
from pathlib import Path

SIZES = {"wikidata": 209_700_196, "text": 7_937_675}


def load(work):
    """Load both abi3 builds from the pinned directory and verify their digests."""
    if sys.version_info < (3, 10):
        raise RuntimeError("CPython >= 3.10 required")
    sys.path.insert(0, str(work))
    import _lent
    import mibz2

    modules = {}
    for line in (work / "modules.sha256").read_text().splitlines():
        digest, file = line.split()
        if hashlib.sha256((work / file).read_bytes()).hexdigest() != digest:
            raise ValueError(f"changed module {file}")
        modules[file] = digest
    for mod in (_lent, mibz2, mibz2._mibz2):
        if str(Path(mod.__file__).relative_to(work)) not in modules:
            raise ValueError(f"unexpected module {mod.__file__}")
    return _lent, mibz2, modules


def sample(work, arm, threads, path):
    """Report ab-compatible timing spans, output length and streaming hash."""
    lent, mibz2, modules = load(work)
    size = SIZES[path.stem]
    h = lent.Digest()
    n = 0
    marks = {}
    clock = time.perf_counter_ns
    cpu0 = time.process_time_ns()
    start = clock()
    data = path.read_bytes()
    read = clock()
    if arm == "py-blocks":
        with lent.Blocks(data, threads) as it:
            for block in it:
                h.update(block)
                n += len(block)
            if not it.verified:
                raise ValueError("unverified in-memory reader")
            last = clock()
        marks["last_byte_s"] = (last - start) / 1e9
    elif arm == "py-file":
        with mibz2.BZ2Reader(io.BytesIO(data), threads) as it:
            while block := it.read(sys.maxsize):
                h.update(block)
                n += len(block)
            if not it.verified:
                raise ValueError("unverified file reader")
            last = clock()
        marks["last_byte_s"] = (last - start) / 1e9
    elif arm in ("py-exact", "py-decompress"):
        if arm == "py-exact":
            out = lent.decompress_exact(data, size, threads)
        else:
            out = mibz2.decompress(data, threads)
        api = clock()
        h.update(out)
        n = len(out)
        verified = clock()
        marks["api_s"] = (api - read) / 1e9
        marks["verify_s"] = (verified - api) / 1e9
    else:
        raise ValueError(arm)
    end = clock()
    cpu = time.process_time_ns() - cpu0
    if n != size:
        raise ValueError(f"decoded {n} bytes, expected {size}")
    return dict(
        wall=(end - start) / 1e9,
        cpu=cpu / 1e9,
        rss_kb=resource.getrusage(resource.RUSAGE_SELF).ru_maxrss,
        out=n,
        hash=h.finish(),
        err="",
        read_s=(read - start) / 1e9,
        python=sys.version.split()[0],
        modules=modules,
        **marks,
    )


if __name__ == "__main__":
    _, work, arm, threads, path = sys.argv
    print(json.dumps(sample(Path(work), arm, int(threads), Path(path)), separators=(",", ":")))
