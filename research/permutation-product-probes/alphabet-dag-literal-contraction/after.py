"""Exact extra deletions in a descending K-bounded literal constructor."""

import itertools
from pathlib import Path
import re
import sys
from verify_theorems import build_lf_psi, first_return_fwd

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parents[1] / "composition-probes/fenced-prefix-links"))
import cost


def compare(last, chosen, mark, rank, cap):
    """Use the word at the predecessor to classify the incoming edge.
    Recompute the whole result by first return on the original raw column.
    """
    lf, _ = build_lf_psi(last)
    nxt, word = first_return_fwd(last, chosen)
    first = sorted(last)
    keys = {u: rank[first[u]] if len(word[u]) == 1 else -1 for u in chosen}
    level = {u: 1 + rank[last[u]] if lf[u] in chosen else 0 for u in chosen}
    jump = dict(nxt)
    text = dict(word)
    depth = dict.fromkeys(chosen, 0)
    strict, extra = set(), set()
    for u in sorted(chosen, key=keys.get, reverse=True):
        v = nxt[u]
        assert (lf[v] in chosen) == (len(word[u]) == 1)
        if v == mark or len(word[v]) > 1:
            continue
        rising = rank[last[v]] < rank[first[v]]
        if rising or len(word[u]) > 1:
            assert keys[v] > keys[u]
            assert level[v] < level[nxt[v]]
            if depth[v] < cap:
                depth[u] = depth[v] + 1
                jump[u] = jump[v]
                text[u] += text[v]
                (strict if rising else extra).add(v)
    for remove in [strict, strict | extra]:
        keep = chosen - remove
        assert mark in keep
        actual, words = first_return_fwd(last, keep)
        hits = set()
        for u in keep:
            v = nxt[u]
            hit = v in remove
            assert (jump[u] if hit else v) == actual[u]
            assert (text[u] if hit else word[u]) == words[u]
            while v in remove:
                assert v not in hits
                hits.add(v)
                v = nxt[v]
        assert hits == remove
    return strict, extra


def tiny():
    assert compare((1, 0, 0), {0, 1}, 1, [0, 1], 3) == (set(), {0})
    cases = different = 0
    for a, limit in ((2, 6), (3, 5)):
        ranks = [list(range(a)), list(reversed(range(a))), [0] * a]
        for n in range(1, limit + 1):
            for last in itertools.product(range(a), repeat=n):
                for mask in range(1, 1 << n):
                    chosen = {x for x in range(n) if mask >> x & 1}
                    for mark, rank, cap in itertools.product(chosen, ranks, (1, 3)):
                        _, more = compare(last, chosen, mark, rank, cap)
                        cases += 1
                        different += bool(more)
    print("witness L=(1,0,0) S={0,1} mark=1 order=(0,1) strict={} extra={0}")
    print("cases different", cases, different)


def money():
    # Same prices as the subsequent packed-link comparison. Never
    # fit a price per corpus. Only Wikidata has the standard x4 target.
    lines = [s.split()[1:] for s in (HERE / "matched.txt").read_text().splitlines()]
    print(
        "visit_sensitivities_and_required_ns_m",
        *[f"{r:.6f}" for r in cost.RATES + [cost.need(0.97 * cost.WALL)]],
    )
    print("set ordered_pct actual_pct extra_pct alt_pct freed_ns_m_low freed_ns_m_high")
    data = {}
    for key, *rest in lines[1:]:
        _, m, lit, up, extra, strict, left, tails, cross, alt = map(int, rest[:10])
        assert m - strict == lit + up
        assert strict - left == extra
        assert cross <= up + extra <= tails <= 3 * (up + extra)
        assert f"{100 * alt / m:.6f}" == rest[10]
        assert f"{8 * left / (6 * m):.6f}" == rest[11]
        assert f"{8 * left / (4 * m):.6f}" == rest[12]
        assert m - left > alt
        data[key] = (m, m - left)
        print(
            key,
            *[
                f"{r:.6f}"
                for r in [
                    100 * (1 - strict / m),
                    100 * (1 - left / m),
                    100 * extra / m,
                    100 * alt / m,
                    min(cost.RATES) * extra / m,
                    max(cost.RATES) * extra / m,
                ]
            ],
        )
    held, train = data["held"], data["train"]
    total = tuple(map(sum, zip(held, train)))
    assert total[0] == cost.P.c1["m"]
    print("x4 m nominal_visits free3_ns_m_optimistic_fixed117_pair")
    m, d = total
    print(4 * m, 4 * (m - d), *[f"{v:.6f}" for v in cost.budget(d, m)])
    print("held_budget", *[f"{v:.6f}" for v in cost.budget(held[1], held[0])])
    # The factory dissection and the complete benchmark have distinct
    # controls. W4 and A1 have the same verified nominal visit count.
    records = (HERE / "results-dissect.txt").read_text()
    wire = dict(re.findall(r"^\s*(W\d)_\w+\s*:\s*([0-9.]+) ms", records, re.M))
    for arm in ("W4", "W5"):
        delta = cost.WIRE * (float(wire[arm]) / float(wire["W0"]) - 1)
        print("held", arm, "wire_increment_ns_m", f"{delta:.6f}")
    bench = (HERE / "results-bench.txt").read_text().split("=== Pinned-core bench:")[1]
    w = dict(re.findall(r"^\s*(A\d)_\w+.*?wire=\s*([0-9.]+) ms", bench, re.M))
    for arm in ("A1", "A3"):
        delta = cost.WIRE * (float(w[arm]) / float(w["A0"]) - 1)
        print("held", arm, "wire_increment_ns_m", f"{delta:.6f}")


if __name__ == "__main__":
    tiny()
    money()
