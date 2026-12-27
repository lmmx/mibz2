"""Error policy at every byte prefix of short streams, in compact ranges."""

from itertools import groupby
import subprocess
import sys
from cases import fixtures, first_stream, label, lib, rust


def observation(exe, data):
    """Observe complete Rust error metadata and compare a clean retry."""
    out = rust(exe, "serial", data)
    code, index, bit = label(out), "-", "-"
    if isinstance(out, str):
        msg = subprocess.check_output([exe, "recover"], input=data, timeout=20)
        index, bit, kind = msg.decode().strip().split(" ", 2)
        assert kind == out
    else:
        assert rust(exe, "parallel", data) == out
    return code, index, bit, label(first_stream(data)), label(lib(data))


def main(exe):
    """Print inclusive byte ranges with identical observations."""
    rows = dict(fixtures())
    rows["bad-marker"] = b"BZh1" + b"x" * 6
    print("fixture\tfirst-length\tlast-length\tRust\tblock\tbit\tlib-first\tpython-bz2")
    for name in ("empty", "single", "bad-marker", "bad-block", "random-flag", "two", "concat"):
        data = rows[name]
        lengths = range(len(data) + 1)
        for obs, ns in groupby(lengths, lambda n: observation(exe, data[:n])):
            span = list(ns)
            print(name, span[0], span[-1], *obs, sep="\t")


if __name__ == "__main__":
    main(sys.argv[1])
