"""Price packed prefixes of elementary right-end orbit-grammar joins.

Pass raw input files. The first 200,000 raw bytes of each are RLE1-encoded.
Use --base64-bz2 for repository files in that transport encoding. NumPy is
used for cyclic suffix sorting. No prefix contents need to be materialised.
"""

import argparse
import base64
import bz2
import numpy as np


def rle1(raw):
    out = bytearray()
    i = 0
    while i < len(raw):
        j = i + 1
        while j < len(raw) and raw[j] == raw[i] and j - i < 259:
            j += 1
        count = j - i
        if count >= 4:
            out.extend(bytes([raw[i]]) * 4)
            out.append(count - 4)
        else:
            out.extend(raw[i:j])
        i = j
    return bytes(out)


def cyclic_sa(t):
    n = len(t)
    ranks = np.frombuffer(t, np.uint8)
    jump = 1
    while True:
        following = np.roll(ranks, -jump)
        order = np.lexsort((following, ranks))
        a, b = ranks[order], following[order]
        changed = np.r_[True, (a[1:] != a[:-1]) | (b[1:] != b[:-1])]
        ranks = np.empty(n, dtype=np.int64)
        ranks[order] = np.cumsum(changed) - 1
        if ranks.max() == n - 1:
            return order
        if jump >= n:
            raise ValueError("expected a primitive block")
        jump *= 2


class BandList:
    def __init__(self, order):
        self.prev, self.next = [-1] * len(order), [-1] * len(order)
        for a, b in zip(order, order[1:]):
            self.next[a], self.prev[b] = b, a
        self.last = order[-1]

    def remove(self, band):
        left, right = self.prev[band], self.next[band]
        if left >= 0:
            self.next[left] = right
        if right >= 0:
            self.prev[right] = left
        else:
            self.last = left

    def insert_after(self, band, anchor):
        right = self.next[anchor]
        self.prev[band], self.next[band], self.next[anchor] = anchor, right, band
        if right >= 0:
            self.prev[right] = band
        else:
            self.last = band

    def replace(self, old, new):
        a, b = self.prev[old], self.next[old]
        self.prev[new], self.next[new] = a, b
        if a >= 0:
            self.next[a] = new
        if b >= 0:
            self.prev[b] = new
        else:
            self.last = new


def rule_lengths(last):
    starts = np.r_[0, np.nonzero(last[1:] != last[:-1])[0] + 1]
    r = len(starts)
    widths = np.diff(np.r_[starts, len(last)]).tolist()
    labels = last[starts].tolist()
    bottom = BandList(list(range(r)))
    top = BandList(sorted(range(r), key=labels.__getitem__))
    size = [1] * r
    while top.last != bottom.last:
        a, z = top.last, bottom.last
        left = size[z]
        both = size[z] + size[a]
        yield left, both
        if widths[a] > widths[z]:
            widths[a] -= widths[z]
            size[z] = both
            bottom.remove(z)
            bottom.insert_after(z, a)
        elif widths[a] < widths[z]:
            widths[z] -= widths[a]
            size[a] = both
            top.remove(a)
            top.insert_after(a, z)
        else:
            top.remove(a)
            bottom.remove(z)
            bottom.replace(a, z)
            size[z] = both
    root = top.last
    assert widths[root] == 1 and size[root] == len(last)


def price(text, order, caps, word_bytes):
    last = np.frombuffer(text, np.uint8)[(order - 1) % len(text)]
    r = 1 + np.count_nonzero(last[1:] != last[:-1])
    g = 0
    terms = {b: [0, 0, 0] for b in caps}
    for left, length in rule_lengths(last):
        g += 1
        for b, out in terms.items():
            words = (min(b, length) + word_bytes - 1) // word_bytes
            out[0] += words
            if left < b:
                out[1] += words
                out[2] += 1
    return int(r), g, terms


def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("raw", nargs="*")
    p.add_argument("--base64-bz2", nargs="*", default=[])
    p.add_argument("--limit", type=int, default=200_000)
    args = p.parse_args()
    for path in args.raw + args.base64_bz2:
        with open(path, "rb") as f:
            if path in args.base64_bz2:
                raw = bz2.BZ2Decompressor().decompress(
                    base64.b64decode(f.read()), max_length=args.limit
                )
            else:
                raw = f.read(args.limit)
        text = rle1(raw)
        r, g, terms = price(text, cyclic_sa(text), (15, 63), 8)
        print(f"{path}: n={len(text)}, r={r}, g={g}, g/r={g / r:.4f}")
        for b, (compact, owned, new) in terms.items():
            print(
                f"  B={b}: compact={compact} ({compact / len(text):.5f}/n), "
                f"nonalias={owned} ({owned / len(text):.5f}/n), nonalias joins={new}"
            )


if __name__ == "__main__":
    main()
