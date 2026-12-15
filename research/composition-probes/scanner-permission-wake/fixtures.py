"""Exercise the reader that actually calls Shared.full(). Correctness only."""

import bz2
import hashlib
import io
import struct
import sys
from pathlib import Path

# Reuse the common seed and mutations without running the old one-thread guard.
old = Path("research/composition-probes/sentinel-tour-paid/guards.py")
assert hashlib.sha256(old.read_bytes()).hexdigest() == "ae3157592b5181f54498667b34250a3d8910d89be7f6e22cae35e25868287f39"
src = old.read_text().split("fixtures = base /")[0]
ns = {"__file__": str(old)}
assert sys.argv[1] == "corpora/wikidata.bz2"
exec(compile(src, str(old), "exec"), ns)
valid = ns["valid"]
broken = ns["broken"]
assert len(valid) == 12 and len(broken) == 146
assert hashlib.sha256(valid[-1]).hexdigest() == "82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915"
part = bz2.compress(b"x" * (14 << 20))
small = bz2.compress(b"hello")
extra = [small * 33, small * 7 + part + small * 17, (small + valid[5]) * 19]
all_inputs = valid + broken + extra
root = Path(sys.argv[2])
if len(sys.argv) == 3:
    with (root / "cases").open("wb") as target:
        for chunk in all_inputs:
            target.write(struct.pack("<I", len(chunk)))
            target.write(chunk)
    (root / "wiki").write_bytes(struct.pack("<I", len(valid[-1])) + valid[-1])
    print(len(valid), "valid", len(broken), "mutations", len(extra), "extra")
else:
    def field(stream):
        n, = struct.unpack("<Q", stream.read(8))
        data = stream.read(n)
        assert len(data) == n
        return data

    expected = (root / "stock.out").read_bytes()
    assert expected == (root / (sys.argv[3] + ".out")).read_bytes()
    stream = io.BytesIO(expected)
    err = total = 0
    for i, compressed in enumerate(all_inputs):
        status, raw = field(stream), field(stream)
        if len(valid) <= i < len(valid) + len(broken):
            assert status.startswith(b"Err("), (i, status)
            err += 1
        else:
            assert status == f"Ok({len(raw)})".encode()
            assert raw == bz2.decompress(compressed)
            total += len(raw)
    assert not stream.read(1)
    print(sys.argv[3], total, "valid bytes", err, "errors including prefixes", hashlib.sha256(expected).hexdigest())
