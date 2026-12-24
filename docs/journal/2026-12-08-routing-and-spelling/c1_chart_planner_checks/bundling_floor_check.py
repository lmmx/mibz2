"""Width-only sharp lower bound on the saving for fixed overlays after W16 bundling."""

from argparse import ArgumentParser
from bisect import bisect_left, bisect_right
from collections import deque
from itertools import accumulate, product
from pathlib import Path

from c1_certificate_sweep import chart_lists, rle1
from w16_proxy_overlay_check import marked_grammar, tape


def floor(boundaries, weights, limit):
    best = [weights[0]]
    window = deque()
    for j in range(1, len(boundaries)):
        i = j - 1
        while window and best[window[-1]] >= best[i]:
            window.pop()
        window.append(i)
        while window and boundaries[j] - boundaries[window[0]] > limit:
            window.popleft()
        # An existing event can always stand alone, including one wider than W.
        val = min(best[i], best[window[0]]) if window else best[i]
        best.append(val + weights[j])
    return best[-1]


def check():
    cases = 0
    from random import Random

    rng = Random(87271)
    for _ in range(1500):
        widths = [rng.randrange(1, 12) for _ in range(rng.randrange(1, 12))]
        n = len(widths)
        marks = [0, *accumulate(widths)]
        w = [rng.randrange(2) for p in marks]
        cap = rng.randint(1, 14)
        optimum = n + 2
        for chosen in product(range(2), repeat=n - 1):
            kept = [0, *[i for i, x in enumerate(chosen, 1) if x], n]
            if all(j == i + 1 or marks[j] - marks[i] <= cap for i, j in zip(kept, kept[1:])):
                optimum = min(optimum, sum(w[i] for i in kept))
        assert floor(marks, w, cap) == optimum
        cases += 1
    print(cases, "checks against every admissible width-only coarsening")


def price(path):
    t = rle1(Path(path).read_bytes()[:200000])
    _, roots, rules, size, labels, _ = marked_grammar(t)
    pre = tape(roots, rules, size, labels, 0)
    post = tape(roots, rules, size, labels, 16)
    pre = [e[0] for e in pre] + [len(t)]
    post = [e[0] for e in post] + [len(t)]
    assert set(post) <= set(pre)
    charts = chart_lists(t)
    cur = [0, 0]
    p = 0
    intervals = []
    while p < len(t):
        reach = p
        for j, group in enumerate(charts):
            while cur[j] < len(group) and group[cur[j]][1] <= p:
                cur[j] += 1
            if cur[j] < len(group):
                a, b, d = group[cur[j]]
                if a <= p:
                    reach = max(reach, min(b, p + d))
        if reach - p >= 8:
            intervals.append((p, reach))
            p = reach
        else:
            p += 1
    a = [x for x, y in intervals]
    b = [y for x, y in intervals]

    def weights(boundaries):
        return [int(bisect_right(a, q) > bisect_left(b, q)) for q in boundaries]

    ne = len(set(a) | set(b))
    w = weights(pre)
    print(
        path,
        "fixed c=1 L=8: width-only floor / actual W16 / unbundled savings",
        floor(pre, w, 16) - ne,
        sum(weights(post)) - ne,
        sum(w) - ne,
        flush=True,
    )


if __name__ == "__main__":
    ap = ArgumentParser(description=__doc__)
    ap.add_argument("--check", action="store_true")
    ap.add_argument("paths", nargs="*")
    args = ap.parse_args()
    if args.check:
        check()
    for p in args.paths:
        price(p)
