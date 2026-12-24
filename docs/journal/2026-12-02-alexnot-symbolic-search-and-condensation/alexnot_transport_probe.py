import itertools, collections, numpy as np, time


# Fixed choices: arbitrary L arrays, exhaustive depths 1–4; 3 train families,
# independent test seeds plus a new family; threshold rules and balanced accuracy.
def profiles(L, depth=4):
    n = len(L)
    F = sorted(L)
    p = sorted(range(n), key=lambda i: L[i])
    allmaps = [{(): (list(range(n)), list(range(n)))}]
    for k in range(depth):
        buckets = collections.defaultdict(lambda: ([], []))
        for x in range(n):
            y = x
            w = []
            for _ in range(k + 1):
                w.append(F[y])
                y = p[y]
            a, b = buckets[tuple(w)]
            a.append(x)
            b.append(y)
        allmaps.append(dict(buckets))
    rows = []
    checks = 0
    for k in range(depth):
        for u, (xs, ds) in allmaps[k].items():
            a, b = xs[0], xs[-1] + 1
            assert len(xs) == b - a
            cuts = [xs[j] for j in range(1, len(xs)) if ds[j] != ds[j - 1] + 1]
            rc = collections.Counter([L[a]])
            for j in range(a + 1, b):
                if L[j] != L[j - 1]:
                    rc[L[j]] += 1
            hc = collections.Counter(L[j] for j in cuts if L[j] == L[j - 1])
            cnt = collections.Counter(L[a:b])
            for c, occ in cnt.items():
                _, d = allmaps[k + 1][(c,) + u]
                m = 1 + sum(d[j] != d[j - 1] + 1 for j in range(1, len(d)))
                assert len(d) == occ and m == rc[c] + hc[c], (L, u, c, m, rc[c], hc[c])
                checks += 1
                if k >= 1 and occ >= 4:
                    rows.append(
                        [
                            occ,
                            occ / len(xs),
                            len(xs) / (len(cuts) + 1),
                            occ / rc[c],
                            int(occ >= 2 * m),
                            m,
                            rc[c],
                            hc[c],
                        ]
                    )
    return rows, checks


t = time.time()
checks = 0
for n in range(1, 9):
    for L in itertools.product(range(2), repeat=n):
        _, c = profiles(L)
        checks += c
print("exhaustive", 510, checks, "child count identities", flush=True)


def cyclic_bwt(x):
    n = len(x)
    return [x[(i - 1) % n] for i in sorted(range(n), key=lambda j: tuple(x[j:] + x[:j]))]


def make_L(rng, f, n=192):
    if f == "iid":
        return rng.integers(0, 4, n).tolist()
    if f == "runs":
        x = [int(rng.integers(4))]
        while len(x) < n:
            x.append(x[-1] if rng.random() < 0.8 else int(rng.integers(4)))
        return x
    if f == "motif BWT":
        motif = rng.integers(0, 4, 24).tolist()
        x = (motif * ((n + 23) // 24))[:n]
        for i in rng.choice(n, size=n // 15, replace=False):
            x[i] = int(rng.integers(4))
        return cyclic_bwt(x)
    if f == "mixed BWT":
        x = []
        while len(x) < n:
            if rng.random() < 0.5:
                x.extend([int(rng.integers(4))] * int(rng.integers(1, 25)))
            else:
                x.extend(rng.integers(0, 4, int(rng.integers(1, 25))).tolist())
        return cyclic_bwt(x[:n])


def dataset(seed, families, blocks):
    rng = np.random.default_rng(seed)
    d = {}
    for f in families:
        a = []
        for _ in range(blocks):
            a += profiles(make_L(rng, f))[0]
        d[f] = np.array(a)
    return d


train = dataset(20261202, ["iid", "runs", "motif BWT"], 24)
test = dataset(20261203, ["iid", "runs", "motif BWT", "mixed BWT"], 24)
X = np.concatenate(list(train.values()))
features = {
    0: ("occurrences", [4, 8, 16, 32, 64]),
    1: ("child/parent frequency", [0.125, 0.25, 0.5, 0.75, 0.9]),
    2: ("parent mean width", [1.25, 1.5, 2, 3, 4, 8]),
    3: ("child optimistic mean width", [1.25, 1.5, 2, 3, 4, 8]),
}
preds = [(i, op, v) for i, (name, vs) in features.items() for v in vs for op in (">=", "<")]


def pred(data, r):
    i, op, v = r
    return data[:, i] >= v if op == ">=" else data[:, i] < v


def evaluate(data, rule):
    y = data[:, 4].astype(bool)
    yp = np.logical_and.reduce([pred(data, r) for r in rule])
    tp = np.sum(yp & y)
    fp = np.sum(yp & ~y)
    tn = np.sum(~yp & ~y)
    fn = np.sum(~yp & y)
    return (
        float((tp / max(1, tp + fn) + tn / max(1, tn + fp)) / 2),
        float(tp / max(1, tp + fp)),
        float(tp / max(1, tp + fn)),
        int(tp),
        int(fp),
        int(tn),
        int(fn),
    )


rules = [(r,) for r in preds] + [
    (a, b) for a, b in itertools.combinations(preds, 2) if a[0] != b[0]
]


def best(rs):
    return max(rs, key=lambda r: (evaluate(X, r)[0], -len(r)))


def names(r):
    return " AND ".join(f"{features[i][0]} {op} {v}" for i, op, v in r)


print("train", len(X), "rules", len(rules), "positives", int(X[:, 4].sum()))
for rule in [
    best([r for r in rules if len(r) == 1 and r[0][0] == 0]),
    best([r for r in rules if len(r) == 1]),
    best(rules),
]:
    print(
        names(rule),
        "train",
        evaluate(X, rule),
        "pooled heldout",
        evaluate(np.concatenate(list(test.values())), rule),
    )
    for f, d in test.items():
        print(f, len(d), evaluate(d, rule))
print("heldout rows", sum(map(len, test.values())), "elapsed", round(time.time() - t, 2))
