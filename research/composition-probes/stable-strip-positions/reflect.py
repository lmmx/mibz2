"""Price a reflection with exactly the stock width recurrence, without building a kernel."""
import sys
from collections import Counter
from pathlib import Path
from inventory import blocks, contacts, partitions


def reflect(e, r):
    x, y, w, wc = e
    def flip(i):
        return (r["n"] if i > 0 else -r["m"]) - (i - w)
    return flip(x), flip(y), w, wc


def score(c):
    return 4.50*c["steps"] + 5.55*c["put"] + .095*c["put_bytes"]


def main():
    ks = ["steps", "put", "put_small", "put_bytes", "prefix", "tt", "bands", "immediate"]
    labels = ["block", "different", "tape_limit"]
    for d in ["R", "L"]:
        labels.extend(d+k for k in ks+["stop", "fail"])
    print(*labels, sep="\t")
    sums = Counter()
    for r, thin, thick, rows, strips in blocks(Path(sys.argv[1]), 217):
        c = Counter()
        e = partitions(r, thin, thick, rows, strips, c)
        f = [reflect(i, r) for i in e]
        assert all(reflect(j, r) == i for i, j in zip(e, f))
        d = c.copy()
        a, b = [], []
        contacts(r, thin, e, c, a)
        contacts(r, thin[::-1], f, d, b, check_stock=False)
        same = a == [reflect(i, r) for i in reversed(b)]
        chunks = sum((k+1007)//1008 for k in thin)
        limit = min(524288, r["n"]+16+256*2048-2048*chunks-32)
        assert limit >= 4096
        result = [int(not same), limit]
        for counts in [c, d]:
            stop = 256 + counts["put_bytes"] + counts["prefix"]
            result += [counts[k] for k in ks] + [stop, int(stop > limit)]
        print(r["block"], *result, sep="\t")
        sums.update(dict(zip(labels[1:], result)))
    print("total", *(sums[k] for k in labels[1:]), sep="\t")
    for k in ["different", "Rfail", "Lfail"]:
        print(k, sums[k], file=sys.stderr)
    groups = [{k: sums[x+k] for k in ks} for x in ["R", "L"]]
    for k in ks:
        print(k, groups[0][k], groups[1][k], groups[1][k]/max(1, groups[0][k]), file=sys.stderr)
    print("ns", *map(score, groups), score(groups[1])/score(groups[0]), file=sys.stderr)


if __name__ == "__main__":
    main()
