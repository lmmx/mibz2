"""Census of code lengths on the first four block headers only."""

import sys
from collections import Counter
from pathlib import Path


def headers(path):
    data = path.read_bytes()
    magic = 0x314159265359
    hits = []
    for s in range(8):
        a = (magic << (8 - s)).to_bytes(7, "big")[1:6]
        k = 0
        for _ in range(4):
            k = data.find(a, k + 1)
            if k < 0:
                break
            v = int.from_bytes(data[k - 1 : k + 6], "big") >> (8 - s)
            if v & ((1 << 48) - 1) == magic:
                hits.append((k - 1) * 8 + s)
    assert len(set(hits)) >= 4
    for p in sorted(hits)[:4]:
        buf = data[(p >> 3) : (p >> 3) + 24000]
        pos = (p & 7) + 48 + 32 + 1 + 24

        def bits(n, buf=buf):
            nonlocal pos
            i = pos >> 3
            k = (int.from_bytes(buf[i : i + 4], "big") >> (32 - (pos & 7) - n)) & (
                (1 << n) - 1
            )
            pos += n
            return k

        alpha = 2 + sum(bits(16).bit_count() for _ in range(bits(16).bit_count()))
        t = bits(3)
        m = bits(15)
        order = list(range(t))
        groups = Counter()
        for _ in range(m):
            j = 0
            while bits(1):
                j += 1
            order.insert(0, order.pop(j))
            groups[order[0]] += 1
        for j in range(t):
            l = bits(5)
            lens = []
            for _ in range(alpha):
                while bits(1):
                    l += 1 - 2 * bits(1)
                lens.append(l)
            assert all(0 < l <= 20 for l in lens)
            yield p, j, groups[j], lens


if __name__ == "__main__":
    for name in sys.argv[1:]:
        for p, j, count, lens in headers(Path(name)):
            hist = Counter(lens)
            eight = [i for i, v in enumerate(lens[:-1]) if v == 8 and i <= 255]
            start = sum(k * (1 << (8 - v)) for v, k in hist.items() if v < 8)
            spans = Counter(x - i - start for i, x in enumerate(eight))
            print(
                Path(name).name,
                p,
                j,
                count,
                len(lens),
                start,
                len(eight),
                max(spans.values(), default=0),
                dict(sorted(hist.items())),
            )
