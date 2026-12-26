"""Tables from ../results/ARM/*.tsv, written to ../results/*.txt. usage: sum.py [ARM ...] (every arm there is; S first)

U is the weighted count of the b2v9/LB64 comparison: Ir/4 + 14 a mispredict + first-level data misses + 4 a miss of the
256 KiB level + 8 a first-level instruction miss. It is not a time.
"""
import json
import pathlib
import sys
from collections import defaultdict
from statistics import median

here = pathlib.Path(__file__).resolve().parent
res = here.parent / "results"
ORDER = ["huffman", "front", "constructor", "wiring", "edit", "walk", "inverse", "finish", "pool"]
NAMES = ["none", "huffman", "front", "constructor", "wiring", "edit", "walk", "finish", "pool", "inverse"]
FULL = {"wikidata": 233, "h06": 136}
KNOWN = ["S", "S2", "SP", "SP2", "J", "J1", "B", "L", "JB", "JL"]
arms = sys.argv[1:] or sorted((p.name for p in res.iterdir() if list(p.glob("*.tsv"))), key=lambda a: (KNOWN.index(a) if a in KNOWN else 99, a))


def rows(arm, kind):
    p = res / arm / f"{kind}.tsv"
    if not p.exists():
        return []
    head, *lines = p.read_text().splitlines()
    h = head.split("\t")
    return [dict(zip(h, x.split("\t"))) | {"key": x.split("\t")[0]} for x in lines]


def counts(arm):
    """(set, cache) -> stage -> event -> sum; and the parts each sum has"""
    t, parts = defaultdict(lambda: defaultdict(lambda: defaultdict(int))), defaultdict(set)
    seen = set()
    for r in rows(arm, "counts"):
        s, cache, part = r["key"].split("/")
        if s not in FULL:
            s += " " + part  # (a guard's ranges are different kinds of blocks)
        assert (r["key"], r["stage"]) not in seen, f"{arm}: {r['key']} twice"
        seen.add((r["key"], r["stage"]))
        parts[s, cache].add(part)
        for k, v in r.items():
            if k not in ("key", "stage", "set/cache/blocks"):
                t[s, cache][r["stage"]][k] += int(v)
    return t, parts


def weigh(e, issue=1.0, miss=1.0):
    return issue * e["Ir"] / 4 + miss * (14 * (e["Bcm"] + e["Bim"]) + e["D1mr"] + e["D1mw"] + 4 * (e["DLmr"] + e["DLmw"]) + 8 * e["I1mr"])


def add(es):
    t = defaultdict(int)
    for e in es:
        for k, v in e.items():
            t[k] += v
    return t


def model(arm):
    """set -> pair -> stage -> column -> value (two blocks)"""
    t = defaultdict(lambda: defaultdict(dict))
    for r in rows(arm, "model"):
        s, pair = r["key"].split("/")
        n = int(r["stage"])
        if n < 100:
            assert NAMES[n] not in t[s][pair], f"{arm}: {r['key']} twice"
            t[s][pair][NAMES[n]] = {k: int(v) for k, v in r.items() if k not in ("key", "stage", "set/pair")}
    return t


C = {a: counts(a) for a in arms}


def whole(arm, s, cache="256k"):
    """whether the parts of a whole file are all there, end to end"""
    at, end = 0, {"wikidata": 431, "h06": 142}[s]
    for lo, hi in sorted(tuple(map(int, x.split("-"))) for x in C[arm][1].get((s, cache), ())):
        if lo != at:
            return False
        at = hi
    return at == end


P = {a: model(a) for a in arms}
base = arms[0]


def write(name, lines):
    (res / name).write_text("\n".join(lines) + "\n")


# ---- counts
out = ["Counts by Callgrind, one worker of the production pool, millions. U: see sum.py. No time.",
       "D1: first-level data misses. LL256k and LL2m: misses of a last level of 256 KiB, 8 ways, and of 2 MiB, 16 ways.", ""]
GUARDS = ["text", "cargo", "rustc", "records", "random", "runs", "pattern", "onebyte"]
SETS = ["wikidata", "h06"] + sorted({s for a in arms for s, _ in C[a][0] if s not in FULL}, key=lambda s: (GUARDS.index(s.split()[0]), int(s.split()[1].split("-")[0])))
for s in SETS:
    here_ = [a for a in arms if (s, "256k") in C[a][0]] if (s, "256k") in C[base][0] else []
    if not here_:
        continue
    want = C[base][1][s, "256k"]
    first = sorted(int(x.split("-")[0]) for x in want)[0]
    last = max(int(x.split("-")[1]) for x in want)
    out += [f"{s}, blocks {first} to {last - 1}",
            f"{'arm':5}{'stage':13}{'Ir':>10}{'mispred.':>10}{'indirect':>10}{'I1':>8}{'D1':>9}{'LL256k':>9}{'LL2m':>9}{'U':>10}{'U/' + base:>8}"]
    for a in here_:
        t, parts = C[a]
        if parts[s, "256k"] != want or parts[s, "2m"] not in (want, set()):
            out.append(f"{a:5}not all parts are there")
            continue
        two = t.get((s, "2m"), {})
        stages = [x for x in ORDER if x in t[s, "256k"]]
        for x in stages + ["plan", "all"]:
            pick = [x] if x in stages else [y for y in stages if x == "all" or y not in ("finish", "pool")]
            e, e2 = add(t[s, "256k"][y] for y in pick), add(two.get(y, {}) for y in pick)
            b = add(C[base][0][s, "256k"].get(y, {}) for y in (pick if x in stages else [y for y in ORDER if x == "all" or y not in ("finish", "pool")]))
            m = 1e6
            digits = 6 if weigh(e) < 1e5 else 4
            out.append(f"{a:5}{x:13}{e['Ir'] / m:10.{digits - 2}f}{(e['Bcm']) / m:10.{digits}f}{e['Bim'] / m:10.6f}{e['I1mr'] / m:8.4f}"
                       f"{(e['D1mr'] + e['D1mw']) / m:9.{digits}f}{(e['DLmr'] + e['DLmw']) / m:9.{digits}f}"
                       + (f"{(e2['DLmr'] + e2['DLmw']) / m:9.{digits}f}" if two else f"{'':9}")
                       + f"{weigh(e) / m:10.{digits - 2}f}" + (f"{weigh(e) / weigh(b):8.4f}" if weigh(b) else f"{'':8}"))
        out.append("")
write("counts.txt", out)

# ---- the model
COL = ["cycles", "instructions", "slots", "mispredicts", "l1_misses", "l2_misses", "bytes_in", "bytes_out", "rep_bytes"]


def mean(arm, s, pairs):
    """stage -> column -> mean of a full block"""
    t = defaultdict(lambda: defaultdict(float))
    for p in pairs:
        for x, e in P[arm][s][p].items():
            for k, v in e.items():
                t[x][k] += v / (2 * len(pairs))
    return t


def show(arm, t, b):
    lines = []
    for x in [y for y in ORDER if y in t] + ["all"]:
        e = t[x] if x != "all" else add(t.values())
        o = b.get(x) if x != "all" else add(b.values())
        lines.append(f"{arm:5}{x:13}" + "".join(f"{e[k] / 1e3:{w}.1f}" for k, w in zip(COL, (10, 10, 10, 9, 9, 9, 10, 10, 10)))
                     + (f"{(e['cycles'] - o['cycles']) / 1e3:10.1f}" if o else ""))
    return lines


out = ["The model of the i9's core (../../sim, present rules), thousands a full block, mean over the sample's pairs, each pair after the pair",
       "before it. L1 and L2: misses. In and out: KB (1,000 bytes) into the second level and written back from it. rep: bytes moved by `rep`, in",
       "Callgrind's instructions but not in these. Last column: cycles less " + base + "'s. No time.", ""]
common = {}
for s in ("wikidata", "h06"):
    with_ = [a for a in arms if P[a][s]]
    if not with_:
        continue
    want = {f"{x}+{y}" for x, y in json.loads((here.parent / "sample.json").read_text())[s]}
    pairs = sorted(set.intersection(*(set(P[a][s]) for a in with_)), key=lambda p: int(p.split("+")[0]))
    common[s] = pairs
    out += [f"{s}: {len(pairs)} of {len(want)} pairs of the sample" + ("" if len(pairs) == len(want) else " ONLY"),
            f"{'arm':5}{'stage':13}{'cycles':>10}{'instr.':>10}{'slots':>10}{'mispr.':>9}{'L1':>9}{'L2':>9}{'in':>10}{'out':>10}{'rep':>10}{'less ' + base:>10}"]
    b = mean(base, s, pairs)
    for a in with_:
        out += show(a, mean(a, s, pairs), b) + [""]
    out += [f"{s}, cycles of both blocks of a pair, thousands", f"{'pair':10}" + "".join(f"{a:>10}" for a in with_)
            + "".join(f"{a + '-' + base:>10}" for a in with_[1:])]
    for p in pairs:
        c = {a: sum(e["cycles"] for e in P[a][s][p].values()) / 1e3 for a in with_}
        out.append(f"{p:10}" + "".join(f"{c[a]:10.1f}" for a in with_) + "".join(f"{c[a] - c[base]:10.1f}" for a in with_[1:]))
    out.append("")
write("model.txt", out)

# ---- the null arms
NULLS = {"S2": "S2 is stock built again in a directory of another name and depth. Every function comes out at the same address, and\n"
               "the simulators are deterministic: S2 less S is zero wherever the stack lies in the same place too. It says nothing of how code is placed.",
         "SP": "SP is stock with its functions put in another order by the linker (placed.sh), no instruction compiled differently: SP less S is what the\n"
               "place of the code does. Every arm's code is placed anew, so what an arm shows within these is nothing.",
         "SP2": "SP2 is SP by another seed."}
out = ["Null arms: stock against stock.", ""]
for n, says in NULLS.items():
    if n not in arms or "S" not in arms:
        continue
    out += [says, ""]
    if C[n][0]:
        out += [f"Counts, {n} less S, percent of S:", f"{'set':16}{'stage':13}{'Ir':>9}{'mispred.':>10}{'I1':>9}{'D1':>9}{'LL256k':>9}{'LL2m':>9}{'U':>9}{'dU, k a block':>15}"]
    for s in SETS:
        a, b = (C[x][0].get((s, "256k")) for x in ("S", n))
        if not a or not b or C["S"][1][s, "256k"] != C[n][1][s, "256k"]:
            continue
        a2, b2 = (C[x][0].get((s, "2m"), {}) for x in ("S", n))
        blocks = FULL.get(s) or sum(int(x.split("-")[1]) - int(x.split("-")[0]) for x in C["S"][1][s, "256k"])
        for st in ([x for x in ORDER if x in a] if s in FULL else []) + ["all"]:
            g = lambda t: add(t.values()) if st == "all" else add([t.get(st, {})])
            pc = lambda f, x, y: f"{100 * (f(y) / f(x) - 1):+.3f}" if f(x) else ""
            x, y, x2, y2 = g(a), g(b), g(a2), g(b2)
            out.append(f"{s:16}{st:13}{pc(lambda e: e['Ir'], x, y):>9}{pc(lambda e: e['Bcm'] + e['Bim'], x, y):>10}{pc(lambda e: e['I1mr'], x, y):>9}{pc(lambda e: e['D1mr'] + e['D1mw'], x, y):>9}"
                       f"{pc(lambda e: e['DLmr'] + e['DLmw'], x, y):>9}{pc(lambda e: e['DLmr'] + e['DLmw'], x2, y2):>9}{pc(weigh, x, y):>9}{(weigh(y) - weigh(x)) / blocks / 1e3:15.2f}")
    if C[n][0]:
        out.append("")
    out += [f"Model, {n} less S, thousands of cycles a block: mean, and least and most over the pairs", f"{'set':10}{'stage':13}{'pairs':>6}{'S':>10}{n + '-S':>9}{'least':>9}{'most':>9}"]
    for s in ("wikidata", "h06"):
        pairs = [p for p in P["S"][s] if p in P[n][s]]
        for st in ORDER + ["all"] if pairs else []:
            g = lambda a, p: (sum(e["cycles"] for e in P[a][s][p].values()) if st == "all" else P[a][s][p].get(st, {}).get("cycles", 0)) / 2e3
            d = [g(n, p) - g("S", p) for p in pairs]
            if st == "all" or sum(g("S", p) for p in pairs):
                out.append(f"{s:10}{st:13}{len(pairs):6}{sum(g('S', p) for p in pairs) / len(pairs):10.1f}{sum(d) / len(d):9.2f}{min(d):9.2f}{max(d):9.2f}")
    out.append("")
shift = res / "shift.txt"
if shift.exists():
    out += ["S priced with the stack moved by a filler in the environment (check-shift.sh S):", *shift.read_text().splitlines(), ""]
out += ["Bytes: see bytes.txt, rows S and S2"]
write("null.txt", out)

# ---- the interaction: (J - JX) - (S - X)
out = ["I(X) = (J - JX) - (S - X), a full block, by stage. Counts: thousands of U and of instructions. Model: thousands of cycles.", ""]
for x in ("B", "L"):
    four = ["J", "J" + x, "S", x]
    if not set(four) <= set(arms):
        out.append(f"I({x}): " + " ".join(a for a in four if a not in arms) + " not measured yet")
        continue
    for s in ("wikidata", "h06"):
        if not all(whole(a, s) for a in four):
            out.append(f"I({x}), {s}: not all parts are there")
            continue
        out.append(f"I({x}), {s}: {'stage':13}{'U':>9}{'Ir':>9}{'model':>9}")
        j, jx, o, y = ([C[a][0].get((s, "256k"), {}) for a in four])
        m = [mean(a, s, common[s]) for a in four] if s in common and all(P[a][s] for a in four) else None
        for st in ORDER + ["all"]:
            g = [weigh(add(t.values()) if st == "all" else add([t.get(st, {})])) / FULL[s] / 1e3 for t in (j, jx, o, y)]
            i = [(add(t.values()) if st == "all" else add([t.get(st, {})]))["Ir"] / FULL[s] / 1e3 for t in (j, jx, o, y)]
            c = [(add(t.values()) if st == "all" else t[st])["cycles"] / 1e3 for t in m] if m else None
            f = lambda v: (v[0] - v[1]) - (v[2] - v[3])
            out.append(f"{'':16}{st:13}{f(g):9.1f}{f(i):9.1f}" + (f"{f(c):9.1f}" if c else ""))
write("interaction.txt", out)

# ---- against the published counts
pub = here.parents[4] / "target/cfe-join/arms/research/composition-probes/strip-constructor-lb64-i9/results/counts.tsv"
out = ["Ratios of U here and in the b2v9/LB64 comparison's results/counts.tsv (default layout). Its `plan` is what is called",
       "plan in counts.txt; the pool's own work is in neither.", "",
       f"{'pair':14}{'set':10}{'part':14}{'U_base here':>14}{'published':>14}{'ratio here':>12}{'published':>12}{'issue only':>12}{'published':>12}"]
if pub.exists():
    for line in pub.read_text().splitlines()[1:]:
        c = line.split("\t")
        new, old = ({"stock": "S", "b2v9": "B", "lb64": "L"}.get(v) for v in c[0].split("/"))
        s, layout = c[2].split("-")
        s = {"wiki": "wikidata"}.get(s, s)
        if layout != "D" or new not in arms or old not in arms:
            continue
        if not (whole(new, s) and whole(old, s)):
            out.append(f"{c[0]:14}{s:10}{c[1]:14}not all parts are there")
            continue
        pick = {"plan": lambda y: y not in ("finish", "pool"), "finish": lambda y: y == "finish", "plan+finish": lambda y: y != "pool"}[c[1]]
        a, b = (add(e for y, e in C[v][0][s, "256k"].items() if pick(y)) for v in (old, new))
        if weigh(a) and weigh(b):
            out.append(f"{c[0]:14}{s:10}{c[1]:14}{weigh(a):14.0f}{int(c[3]):14}{weigh(b) / weigh(a):12.5f}{float(c[4]):12.5f}{weigh(b, 1, 0) / weigh(a, 1, 0):12.5f}{float(c[5]):12.5f}")
write("published.txt", out)

# ---- bytes
out = ["Bytes by a counting allocator, MB (1e6): median, and least and most over the runs. `direct`: the contiguous attempt with that",
       "many workers. `public`: decode_parallel with that many threads on ten cores of two threads: from ten threads it is the same",
       "attempt, below that the stream decoder, which this change does not touch. small: without pieces of 32 MiB and more, that is, without",
       "the destination. resident: the process's most, less what it held with the input read.", "",
       f"{'set':10}{'route':8}{'workers':>8} {'arm':5}{'runs':>5}{'peak live':>28}{'small':>26}{'allocated':>28}{'small':>26}{'allocations':>26}{'resident':>28}"]
B = {a: defaultdict(list) for a in arms}
for a in arms:
    for r in rows(a, "bytes"):
        s, route, w, k = r["key"].split("/")
        B[a][s, route, int(w)].append(r)
for key in sorted({k for a in arms for k in B[a]}, key=lambda k: (["wikidata", "x4", "h06"].index(k[0]), k[1:])):
    for a in arms:
        r = B[a][key]
        if not r:
            continue
        line = f"{key[0]:10}{key[1]:8}{key[2]:8} {a:5}{len(r):5}"
        for k, w, u in (("peak_live", 28, 1e6), ("peak_live_small", 26, 1e6), ("allocated", 28, 1e6), ("allocated_small", 26, 1e6), ("allocations", 26, 1), ("peak_resident_over_input", 28, 1e6)):
            v = [int(x[k]) / u for x in r]
            d = 0 if u == 1 else 2
            line += f"{f'{median(v):.{d}f} ({min(v):.{d}f}-{max(v):.{d}f})':>{w}}"
        out.append(line)
write("bytes.txt", out)
