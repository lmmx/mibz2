"""Independent initial partitions and width-only stock contacts. No timers."""
import argparse
import csv
import hashlib
import struct
from bisect import bisect_left, bisect_right
from collections import Counter
from itertools import accumulate
from pathlib import Path

HERE = Path(__file__).resolve().parent
TRACE = "497f5f4c5d4cac0d6ff098a296d85984c4780c7e8ea01296fba8b6a5645fd1ce"


def blocks(path, end):
    raw = path.read_bytes()
    assert hashlib.sha256(raw).hexdigest() == TRACE
    off = 0
    with (HERE / "results/stock.tsv").open() as f:
        for row in csv.DictReader(f, delimiter="\t"):
            r = {k: int(v) for k, v in row.items()}
            if r["block"] >= end:
                break
            if r["attempt"] == 0:
                continue
            n, m, mark, ns = struct.unpack_from("<4I", raw, off)
            thin = struct.unpack_from("<256I", raw, off + 16)
            thick = struct.unpack_from("<256I", raw, off + 1040)
            rows = struct.unpack_from("<256I", raw, off + 2064)
            off += 3088
            strips = [(x, t, wb >> 8, wb & 255)
                      for x, t, wb in struct.iter_unpack("<III", raw[off:off + 12*ns])]
            off += 12*ns
            assert (sum(thin), sum(thick), sum(rows)) == (m, ns, n)
            assert (n, m, ns) == (r["n"], r["m"], r["strips"])
            yield r, thin, thick, rows, strips
    if end >= 431:
        assert off == len(raw)


def partitions(r, thin, thick, rows, strips, c):
    """Edges are [end in raw L, end in raw F, width, number of thick letters].
    Relative terminal ends run from 1-m through 0. Active ends are 1..n.
    Derive from absolute F via byte counts here, independent of stock code.
    """
    n, m, ns = r["n"], r["m"], len(strips)
    c.update(blocks=1, n=n, m=m, strips=ns, nodes=r["nodes"])
    c["active_bytes"] = sum(bool(k) for k in thick)
    c["byte_seams"] = c["active_bytes"] + 1
    c["thin_bytes"] = sum(bool(k) for k in thin)
    c["one_strip_bytes"] = thick.count(1)
    full = list(accumulate(rows, initial=0))
    consumed = [0]*256
    count = [0]*256
    out = []
    prev = {}
    f = d = 0
    for x, t, w, a in strips:
        assert w > 0 and x >= d and 0 <= t <= thin[a]
        f = full[a] + consumed[a] + t
        out.append((x + w, f + w, w, 1))
        if a in prev:
            assert t >= prev[a]
            if t > prev[a]:
                c["intra_I"] += 1
                c["intra_I_rows"] += t - prev[a]
        prev[a] = t
        consumed[a] += w
        count[a] += 1
        d = x + w
    assert tuple(count) == thick and all(consumed[i]+thin[i] == rows[i] for i in range(256))
    image = sorted(out, key=lambda p: p[1])
    d = f = 0
    G, I = [], []
    for coord, seq, gaps in [(0, out, G), (1, image, I)]:
        last, terminal = 0, -m
        for edge in seq + [(n, n, 0, 0)]:
            x = edge[coord] - edge[2]
            gap = x - last
            assert gap >= 0
            if gap:
                terminal += gap
                p = (x, terminal) if coord == 0 else (terminal, x)
                gaps.append(p + (gap, 0))
            last = edge[coord]
        assert terminal == 0
    c.update(G=len(G), I=len(I), seam_I=len(I)-c["intra_I"],
             seam_I_rows=m-c["intra_I_rows"])
    assert len(out)+len(G)+len(I) == r["nodes"]
    # Each initial overlap occupies one contiguous interval.
    top = sorted(G+out)
    bottom = sorted(I+image, key=lambda x: x[1])
    left = i = j = 0
    A, B = set(), set()
    while left < n:
        x, y = top[i], bottom[j]
        right = min(x[0], y[1])
        assert right > left
        k = ("S" if x[3] else "G") + ("S" if y[3] else "I")
        c[k] += 1
        c[k+"_rows"] += right-left
        c[k+"_exact"] += int(right-left == x[2] == y[2])
        if k == "SI" and x[2] == right-left:
            A.add(x)
        if k == "GS" and y[2] == right-left:
            B.add(y)
        if k == "GI":
            c["G_in_I"] += int(x[2] == right-left)
            c["I_in_G"] += int(y[2] == right-left)
        left = right
        i += int(x[0] == right)
        j += int(y[1] == right)
    for key, edges in [("domain_in_I", A), ("image_in_G", B), ("leaf", A & B)]:
        c[key] = len(edges)
        c[key+"_rows"] = sum(x[2] for x in edges)
    return out + G + I


def contacts(r, thin, edges, c, finals=None, check_stock=True):
    # Exact contacts without lists, splices, node slots, words or copying.
    a = {e[0]: e for e in edges}
    b = {e[1]: e for e in edges}
    assert len(a) == len(b) == len(edges)
    original = set(edges)
    left = r["n"]
    last_product = None
    while left:
        x, y = a[left], b[left]
        if x == last_product or y == last_product:
            c["immediate"] += 1
        last_product = None
        i, j, aw, wx = x
        k, l, bw, wy = y
        w = min(aw, bw)
        assert w > 0 and w <= left
        c["steps"] += 1
        c["untouched"] += int(x in original and y in original)
        c["x_original"] += int(x in original)
        c["y_original"] += int(y in original)
        del a[i], b[j]
        left -= w
        if x == y:
            c["same"] += 1
            continue
        del a[k], b[l]
        kind = ("t" if k <= 0 else "a") + ("t" if j <= 0 else "a")
        c[kind] += 1
        c[kind + "_rows"] += w
        if wx and wy:
            c["put"] += 1
            c["put_bytes"] += wx + wy
            if finals is not None and wx + wy >= 8191:
                c["prefix"] += 4
            if wx <= 32 and wy <= 32:
                c["put_small"] += 1
        else:
            c["alias"] += 1
        if aw < bw:
            c["B_wins"] += 1
            c["I_split"] += int(k <= 0)
            p = (k-w, left, bw-w, wy)
            assert k-w not in a and left not in b
            a[k-w] = b[left] = p
        elif aw > bw:
            c["A_wins"] += 1
            c["G_split"] += int(j <= 0)
            p = (left, j-w, aw-w, wx)
            assert left not in a and j-w not in b
            a[left] = b[j-w] = p
        else:
            c["equal"] += 1
        assert k not in a and j not in b
        last_product = (k, j, w, wx+wy)
        a[k] = b[j] = last_product
    if check_stock:
        assert c["steps"] == r["steps"]
    assert len(a) == len(b) == c["tt"] == c["G"] + c["G_split"] == c["I"] + c["I_split"]
    assert len(a) + c["same"] + c["equal"] == r["nodes"]
    m = r["m"]
    ends = sorted(set(accumulate(thin)))
    for coord, terminals in [(0, a), (1, b)]:
        at = -m
        for end in sorted(terminals):
            e = terminals[end]
            assert end == e[coord] and end == at + e[2]
            if coord == 0:
                count = 1 + bisect_left(ends, m+end) - bisect_right(ends, m+at)
                c["bands"] += count
                size = e[3] + 1
                q = "literal" if size == 1 else ("short" if size <= 16 else "long")
                c[q+"_bands"] += count
                c[q+"_nodes"] += 1
                c[q+"_rows"] += e[2]
                c["mass"] += size * e[2]
            at = end
        assert at == 0
    if check_stock:
        assert c["bands"] == r["bands"]
    if finals is not None:
        finals.extend(sorted(a.values()))
    assert c["mass"] == r["n"]
    return c


def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("trace", type=Path)
    p.add_argument("out", type=Path)
    p.add_argument("--end", type=int, default=217)
    args = p.parse_args()
    data = []
    total = Counter()
    for r, thin, thick, rows, strips in blocks(args.trace, args.end):
        c = Counter()
        contacts(r, thin, partitions(r, thin, thick, rows, strips, c), c)
        data.append((r["block"], c))
        total.update(c)
    ks = sorted(total)
    with args.out.open("w") as out:
        print("block", *ks, sep="\t", file=out)
        for idx, c in data + [("total", total)]:
            print(idx, *[c[k] for k in ks], sep="\t", file=out)
    for k in ks:
        print(k, total[k])


if __name__ == "__main__":
    main()
