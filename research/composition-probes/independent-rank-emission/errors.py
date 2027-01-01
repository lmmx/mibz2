"""Compare complete results, error details and any reader prefixes on both layouts."""
import bz2
import csv
from pathlib import Path
import os
import subprocess
import sys
import tempfile
from inputs import blocks, digest

P = Path(__file__).resolve().parent
S = Path(os.environ["S"])
JOINED = ("whole", "direct", "grow", "limit", "native")
READ = ("stream", "memory")


def flip(data, i, mask=1):
    out = bytearray(data)
    out[i] ^= mask
    return bytes(out)


def cases():
    with (S/"data"/"wiki.bz2").open("rb") as f:
        x = f.read(700000)
    w = blocks(x, 3, skip=1)
    assert len(bz2.decompress(w)) >= 2_500_000
    a = bz2.compress(b"first member\n"*351)
    b = bz2.compress(b"r"*40001 + bytes(range(256))*6 + b"second"*400)
    for name, enc in (
        ("ok", w), ("crc", flip(w, 10)), ("combined", flip(w, -3)),
        ("pointer", flip(w, 14, 0x40)), ("body", flip(w, len(w)//2, 8)),
        ("eof", w[:-5]), ("late", w + flip(a,10)),
        ("many", a + w + b), ("truncated", a+w[:len(w)//2]),
    ):
        yield name, enc, JOINED+READ
    for name, enc in (
        ("empty", b""), ("tiny", b"BZh9"), ("digit", b"BZh0"+b[4:]),
        ("randomised", flip(a, 14, 128)), ("bad-marker", flip(b, 6)),
        ("two", a+flip(b,10)), ("suffix", a+b+b"trailer"),
        ("rle", a+flip(b,len(b)//2)), ("partial-header", a+b"BZh"),
    ):
        yield name, enc, ("whole","direct","one")+READ


def call(exe, src, dst, mode):
    dst.unlink(missing_ok=True)
    result = subprocess.check_output([exe, src, "4", mode, "-", dst], text=True, timeout=60).strip()
    raw = dst.read_bytes() if dst.exists() else b""
    if not result.startswith("ERROR"):
        fields = result.split()
        assert len(fields) == 8 and int(fields[6]) == len(raw)
        result = "success fallback=" + fields[7]
    return result, raw


def check(arm):
    path = P/"evidence"/(arm+"-errors.tsv")
    with tempfile.TemporaryDirectory(dir=S) as tmp, path.open("x", buffering=1) as f:
        src, dst = Path(tmp)/"enc", Path(tmp)/"answer"
        rows = csv.writer(f, delimiter="\t", lineterminator="\n")
        rows.writerow("case sha256 mode layout arm result bytes digest".split())
        for name, enc, modes in cases():
            print(name, len(enc), flush=True)
            src.write_bytes(enc)
            try:
                expected = bz2.decompress(enc)
            except (EOFError, OSError, ValueError):
                expected = None
            for mode in modes:
                want = None
                for layout in "DJ":
                    for candidate in ("base", arm):
                        exe = S/(candidate+"-"+layout)/"clock"
                        result, raw = call(exe, src, dst, mode)
                        rows.writerow([name, digest(enc), mode, layout, candidate, result, len(raw), digest(raw)])
                        if want is None:
                            want = result, raw
                        if (result, raw) != want:
                            raise ValueError((name, mode, layout, candidate, result, len(raw), want[0], len(want[1])))
                        if expected is not None and result.startswith("success"):
                            assert raw == expected


if __name__ == "__main__":
    os.sched_setaffinity(0,{0,1,2,3})
    check(sys.argv[1])
