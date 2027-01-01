"""Lossless compression of the clock streams. Checksums are of original stderr."""

import array
import gzip
import hashlib
import lzma
import sys

from evidence import D, read, tsv


# All events of a thread were written consecutively. Encode monotone counters
# as deltas within each thread, then transpose so repeated values compress.
def encode(data):
    kinds = {}
    cols = [array.array("Q") for _ in range(8)]
    old = None
    for line in data.splitlines():
        tid, t, cpu, k, a, r, v, n = line.split()
        if old != tid:
            old = tid
            ot = oc = orr = ov = on = 0
        t, cpu, r, v, n = map(int, (t, cpu, r, v, n))
        cols[0].append(int(tid[9:-1]))
        cols[1].append(t - ot)
        cols[2].append(cpu - oc)
        cols[3].append(kinds.setdefault(k, len(kinds)))
        cols[4].append(int(a))
        cols[5].append(r - orr)
        cols[6].append(v - ov)
        cols[7].append(n - on)
        ot, oc, orr, ov, on = t, cpu, r, v, n
    # Byte planes, little endian, least significant first.
    out = [b" ".join(kinds) + b"\n"]
    for c in cols:
        assert c.itemsize == 8
        if sys.byteorder == "big":
            c.byteswap()
        raw = c.tobytes()
        out.extend(raw[j::8] for j in range(8))
    return b"".join(out)


def decode(data):
    names, arr = data.split(b"\n", 1)
    kinds = names.split()
    length = len(arr) // 64
    assert length * 64 == len(arr)
    cols = []
    for i in range(8):
        raw = bytearray(8 * length)
        for j in range(8):
            p = (8 * i + j) * length
            raw[j::8] = arr[p : p + length]
        col = array.array("Q", raw)
        if sys.byteorder == "big":
            col.byteswap()
        cols.append(col)
    lines = []
    old = None
    for tid, t, cpu, k, a, r, v, n in zip(*cols):
        if old != tid:
            old = tid
            ot = oc = orr = ov = on = 0
        ot += t
        oc += cpu
        orr += r
        ov += v
        on += n
        lines.append(
            b"ThreadId(%d) %d %d %s %d %d %d %d\n" % (tid, ot, oc, kinds[k], a, orr, ov, on)
        )
    return b"".join(lines)


def digest(data):
    return hashlib.sha256(data).hexdigest()


def pack(name):
    data = []
    with lzma.open(D / "events" / (name + ".xz"), "xb", preset=3) as f:
        for row in read(D / (name + ".tsv")):
            ref = row["trace"]
            if ref == "-":
                continue
            raw = gzip.decompress((D / ref).read_bytes())
            wire = encode(raw)
            assert decode(wire) == raw
            f.write(wire)
            data.append(dict(trace=ref, encoded=len(wire), bytes=len(raw), sha256=digest(raw)))
    tsv(D / "events" / (name + ".tsv"), data)


def unpack(name, write):
    paths = [r["trace"] for r in read(D / (name + ".tsv")) if r["trace"] != "-"]
    index = read(D / "events" / (name + ".tsv"))
    assert paths == [i["trace"] for i in index]
    with lzma.open(D / "events" / (name + ".xz"), "rb") as f:
        for r in index:
            data = decode(f.read(int(r["encoded"])))
            assert digest(data) == r["sha256"] and len(data) == int(r["bytes"])
            dst = D / r["trace"]
            assert dst.parent == D / "traces"
            if dst.exists():
                assert gzip.decompress(dst.read_bytes()) == data
            elif write:
                dst.write_bytes(gzip.compress(data, compresslevel=4, mtime=0))
        assert not f.read(1)
    print(
        name,
        len(index),
        "traces intact",
        sum(int(r["bytes"]) for r in index),
        "raw bytes",
        flush=True,
    )


if __name__ == "__main__":
    mode = sys.argv[1]
    assert mode in ("pack", "unpack", "check")
    if mode == "pack":
        (D / "events").mkdir(exist_ok=True)
    if mode == "unpack":
        (D / "traces").mkdir(exist_ok=True)
    for phase in sys.argv[2:] or ("main", "over", "checks", "verify", "dose"):
        if mode == "pack":
            pack(phase)
        unpack(phase, mode == "unpack")
