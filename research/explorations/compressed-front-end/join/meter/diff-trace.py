"""Do two trace files hold the same steps? Addresses of the stack may differ by a constant.
usage: diff-trace.py A B"""
import struct
import sys
from collections import Counter

import array


def load(p):
    b = open(p, "rb").read()
    n, k, a = struct.unpack("<3Q", b[:24])
    at = 24 + 24 * n
    ids = array.array("I", b[at:at + 4 * k])
    return b[24:at], ids, array.array("Q", b[at + 4 * k:at + 4 * k + 8 * a])


(i, x, p), (j, y, q) = load(sys.argv[1]), load(sys.argv[2])
print("instructions the same:", i == j, "; steps the same:", x == y, len(x), "; addresses:", len(p), len(q))
print("addresses that differ, by how much:", Counter(b - a for a, b in zip(p, q) if a != b).most_common(5))
