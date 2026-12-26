"""P5. Count exact whole intervals in the recorded geometry. No decoder or clocks."""
from bisect import bisect_left, bisect_right
from collections import Counter
import csv
from itertools import accumulate
from pathlib import Path
import sys

from inventory import blocks
from profile import save

HERE = Path(__file__).resolve().parent
LIMIT = 32_768


def endpoints(r, thin, rows, strips):
    # Original raw coordinates. Derive F monotonically within each byte.
    first = list(accumulate(rows, initial=0))
    out = []
    for x, t, w, c in strips:
        y = first[c] + t
        first[c] += w
        out.append((x, y, w, c))
    assert list(accumulate(rows)) == [a+b for a, b in zip(first, thin)]
    a = {(x, w): i for i, (x, _, w, _) in enumerate(out)}
    assert len(a) == len(strips)
    exact = {i: a[y, w] for i, (_, y, w, _) in enumerate(out) if (y, w) in a}
    assert len(set(exact.values())) == len(exact)
    return out, exact


def visible(raw, n, forward, mode, size):
    def address(p):
        return ((p >> 4) & (size-1)) if mode == "lo" else (p*size // n)
    # Hint still present at the time of the other end, with a *full*
    # position and width check. Cleared hints can stand for no match.
    cells = {}
    keep = {}
    for i, (x, y, w, _) in enumerate(raw):
        read = x if forward else y
        j = cells.get(address(read))
        if j is not None and (raw[j][1 if forward else 0], raw[j][2]) == (read, w):
            if forward:
                keep[j] = i
            else:
                keep[i] = j
        if not forward or y > x:
            cells[address(y if forward else x)] = i
    return keep


def projected(raw, choice, n, oracle):
    killed = set(choice.values())
    cuts = [(raw[i][0], raw[i][2]) for i in sorted(killed)]
    offsets = [x for x, _ in cuts]
    before = list(accumulate((w for _, w in cuts), initial=0))

    def project(pos):
        return pos - before[bisect_left(offsets, pos)]

    out = []
    lengths = Counter()
    initial = 0
    for i, (x, y, w, c) in enumerate(raw):
        if i in killed:
            continue
        path = bytearray([c])
        while i in choice:
            j = choice[i]
            u, v, width, d = raw[j]
            assert w == width and u == y and j in killed
            path.append(d)
            i, y = j, v
        z = len(path)
        lengths[z] += 1
        if z > 1:
            # Oracle may form the entire path once. Incremental hints
            # append one atom to the path at a time.
            initial += (z+4*int(z >= 8191) if oracle
                        else z*(z+1)//2-1+max(0, z-8190)*4)
        out.append((project(x), project(y), w, bytes(reversed(path))))
    # Zero cycles expected on this corpus. A cycle carries inaccessible mass.
    used = sum(k*v for k, v in lengths.items())
    assert used == len(raw), (len(raw), used)
    return out, project(n), lengths, initial


def fill(edges, span, m):
    # Nonpositive terminal ends. Merge neighbours after removing whole strips.
    result = [(x+w, y+w, w, word) for x, y, w, word in edges]
    counts = []
    for axis in range(2):
        cursor = count = 0
        terminal = -m
        for edge in sorted(edges, key=lambda e:e[axis]) + [(span, span, 0, b"")]:
            x = edge[axis]
            gap = x-cursor
            assert gap >= 0
            if gap:
                terminal += gap
                ends = (terminal, x) if axis else (x, terminal)
                result.append((*ends, gap, b""))
                count += 1
            cursor = x + edge[2]
        assert terminal == 0
        counts.append(count)
    return result, counts


def induction(edges, n, m, thin, mass, pieces=None, witness=None):
    # Independent word-valued recurrence, checked against P0 and P1.
    a = {e[0]: e for e in edges}
    b = {e[1]: e for e in edges}
    assert len(a) == len(b) == len(edges)
    d = n
    steps = puts = copied = prefix = 0
    while d:
        x = a.pop(d)
        y = b.pop(d)
        steps += 1
        assert x != y
        _, j, aw, wx = x
        k, _, bw, wy = y
        other_y, other_x = a.pop(k), b.pop(j)
        assert other_y == y and other_x == x
        w = min(aw, bw)
        assert 0 < w <= d
        if witness is not None and (wx or wy):
            witness.append((d, w, wx, wy, k <= 0, j <= 0))
        d -= w
        if aw != bw:
            if aw < bw:
                u, v, r, s = k-w, d, bw-w, wy
            else:
                u, v, r, s = d, j-w, aw-w, wx
            assert u not in a and v not in b
            a[u] = b[v] = (u, v, r, s)
        z = wx + wy
        if wx and wy:
            puts += 1
            copied += len(z)
            prefix += 4 * (len(z) >= 8191)
        assert k not in a and j not in b
        a[k] = b[j] = (k, j, w, z)
    end = sorted(set(accumulate(thin)))
    bands = total = 0
    merged = []
    last = -m
    # Translation, multiplicity and all word bytes agree after refinement.
    # The last atom comes from thin, with exactly the same boundary cuts.
    for p in sorted(a):
        x, y, w, word = a[p]
        assert x-w == last
        bands += 1 + bisect_left(end, m+x) - bisect_right(end, m+last)
        last = x
        total += w * (len(word)+1)
        if pieces is not None:
            pieces.append((x+m-w, y+m-w, w, word))
        if merged and merged[-1][1] == y-w and merged[-1][3] == word:
            w += merged.pop()[2]
        merged.append((x, y, w, word))
    assert last == 0 and total == mass
    last = -m
    for p in sorted(b):
        assert p-b[p][2] == last
        last = p
    assert last == 0
    return Counter(steps=steps, put=puts, put_bytes=copied, prefix=prefix, tt=len(a),
                   bands=bands), merged


FIELDS = "strips hits removed_rows G I nodes steps put put_bytes prefix tt bands initial_bytes " \
         "stop tape_over widest wide band_change"
FIELDS = FIELDS.split()


def prices(stock, x):
    diff = {k:stock[k]-x[k] for k in FIELDS}
    credit = (7.538*x["hits"] + 4.5*diff["steps"] + 5.55*diff["put"]
              + .095*diff["put_bytes"] + (9.3+3.76)*diff["bands"] + 2.181240525*diff["tt"])
    return credit, (credit-.1*x["initial_bytes"])/x["strips"]


def main(trace, out):
    out.mkdir(exist_ok=True, parents=True)
    with (HERE/"results/P1.tsv").open() as f:
        p1 = {int(x["block"]):x for x in csv.DictReader(f, delimiter="\t")
              if x["block"] != "total"}
    sums, history, hist = {}, [], []
    geom, freq = [], Counter()
    for r, thin, _, rows, strips in blocks(trace, 217):
        k = r["block"]
        orig = p1[k]
        raw, exact = endpoints(r, thin, rows, strips)
        assert len(exact) == int(orig["SS_exact"])
        n, m = r["n"], r["m"]
        chunks = sum((k+1007)//1008 for k in thin)
        limit = min(524288, n+16+256*2048-2048*chunks-32)
        choices = {"stock":{}}
        for d, forward in (("f", True), ("r", False)):
            oracle = {i:j for i,j in exact.items() if (i < j if forward else i > j)}
            choices[d] = oracle
            for mode in ("lo", "prop"):
                for size in (512, 2048, 8192):
                    use = visible(raw, n, forward, mode, size)
                    assert use.items() <= oracle.items()
                    geom.append([k, d, mode, size, len(oracle), len(use),
                                 sum(abs(j-i) for i,j in use.items()),
                                 sum(abs(raw[i][0]-raw[j][0]) for i,j in use.items())])
                    if size == 2048:
                        choices[d+"-"+mode] = use
        choices["full"] = exact
        assert len(exact) == len(choices["f"])+len(choices["r"])
        expected = None
        for d, kept in choices.items():
            live, span, lens, charged = projected(raw, kept, n, d=="full")
            labels, (g, h) = fill(live, span, m)
            data, proof = induction(labels, span, m, thin, n)
            if d == "stock":
                for key in ("steps", "put", "put_bytes", "tt", "bands"):
                    assert data[key] == int(orig[key])
                assert (len(labels), g, h) == (r["nodes"], int(orig["G"]), int(orig["I"]))
                assert (r["bands"], r["steps"]) == (data["bands"], data["steps"])
                expected = proof
            assert expected == proof, (k, d)
            for z, count in lens.items():
                freq[d, z] += count
            stop = 256+charged+data["put_bytes"]+data["prefix"]
            widest = max(e[2] for e in labels)
            data.update(strips=len(raw), hits=len(kept), removed_rows=n-span,
                        G=g, I=h, nodes=len(labels), initial_bytes=charged, stop=stop,
                        tape_over=int(stop > limit), widest=widest, wide=int(widest > LIMIT),
                        band_change=int(data["bands"] != r["bands"]))
            if d=="stock":
                assert not data["wide"] and not data["tape_over"]
            sums.setdefault(d, Counter()).update(data)
            history.append([k, d, limit]+[data[x] for x in FIELDS])
    assert len(history) == len(p1)*8 == 936
    report = []
    for d, c in sums.items():
        credit, available = prices(sums["stock"], c)
        max_chain = max(z for (kind,z) in freq if d==kind)
        report.append([d, max_chain]+[c[x] for x in FIELDS if x != "widest"]
                      + [f"{credit:.2f}", f"{available:.6f}"])
        print(d, "max", max_chain, "hits", c["hits"], "steps", c["steps"], "bands", c["bands"],
              "wide",c["wide"], "tape",c["tape_over"], "allowance", round(available, 4))
    for d in ("f", "r"):
        for mode in ("lo", "prop"):
            for size in (512, 2048, 8192):
                group = [v for v in geom if v[1:4] == [d,mode,size]]
                raw = [sum(t) for t in zip(*(v[4:] for v in group))]
                hist.append([d,mode,size,*raw])
    gfields = ["direction","index","cells","exact","live","sum_strip_distance","sum_row_distance"]
    save(out/"visibility.tsv",gfields,hist)
    save(out/"matches.tsv",["block"]+gfields,geom)
    save(out/"lengths.tsv",["rule","strips","paths"],
         [[d,z,freq[d,z]] for d,z in sorted(freq)])
    save(out/"counts.tsv",["block","rule","limit"]+FIELDS,history)
    save(out/"prices.tsv",["rule","max_chain"] + [x for x in FIELDS if x != "widest"]
         + ["free_ns", "budget_ns_per_strip"],report)


if __name__=="__main__":
    main(*map(Path, sys.argv[1:]))
