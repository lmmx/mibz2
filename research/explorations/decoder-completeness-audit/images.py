"""Separate common LF periods and byte counts from a cyclic BWT preimage."""

from itertools import product
import sys

from cases import psi, walk, lib, first_stream, rust
from model import bwt
from routes import trace


def periods(L):
    """The forward and inverse permutations have the same orbit lengths."""
    p = psi(L)
    out = []
    for i, j in enumerate(p):
        seen = 1
        while i != j:
            j = p[j]
            seen += 1
        out.append(seen)
    return out


def enumerate_columns(alphabet, n):
    """Use the image of explicit rotations as an independent membership test."""
    cols = [bytes(t) for t in product(alphabet, repeat=n)]
    image = set(map(bwt, cols))
    bad = []
    for L in cols:
        raw = [walk(L, i) for i in range(n)]
        valid = L in image
        assert raw == sorted(raw)
        common = all(s in raw[0] + raw[0] for s in raw)
        assert valid == common
        same_counts = all(sorted(s) == sorted(L) for s in raw)
        d = periods(L)
        assert all((bwt(s) == L) == valid for s in raw)
        if valid:
            assert len(set(d)) == 1 and n % d[0] == 0 and same_counts
        elif same_counts and len(set(d)) == 1:
            bad.append(L)
    return bad


def witnesses():
    """Return shortest columns passing both insufficient tests."""
    # At n<=5 the first n ordered letters cover all cases up to increasing
    # relabelling. Then search for the shortest ternary and binary examples.
    for n in range(1, 6):
        assert not enumerate_columns(b"ABCDE"[:n], n)
    ternary = enumerate_columns(b"ABC", 6)
    assert ternary == [b"CBCABA"]
    for n in range(6, 10):
        assert not enumerate_columns(b"AB", n)
    binary = enumerate_columns(b"AB", 10)
    assert binary[0] == b"BBABAABAAA" and len(binary) == 2
    return ternary + binary


if __name__ == "__main__":
    probe, api = sys.argv[1:]
    print("column\torigin\tperiod\twalk\tre-encode\tbytes\tend-bit\tnormal-open\tforced-open")
    for L in witnesses():
        for i, d in enumerate(periods(L)):
            data, out, row = trace(probe, L, i)
            assert out == walk(L, i) == lib(data) == first_stream(data)
            assert out == rust(api, "serial", data) == rust(api, "parallel", data)
            print(
                L.decode(),
                i,
                d,
                out.decode(),
                bwt(out).decode(),
                len(data),
                row[2],
                row[5],
                row[6],
                sep="\t",
            )
