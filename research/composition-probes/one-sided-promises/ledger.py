"""One owner, two addresses. Pay every contact on the original cost map."""

from pathlib import Path
from statistics import median
import random
import sys

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parent / "cell-return-trace"))
import cost as c

FIELDS = """index n m strips bands init_nodes gd gi steps top_wins bot_wins equal self_close
    top_owner final_nodes terminal_a immediate puts touches_a tape raw codes suffix interior""".split()
TARGET = 0.97 * c.WALL


def bill(r):
    """Exact cost at a fixed right-end schedule, with no isolated join credit."""
    k = r["steps"]
    a, b, e, d = (r[f] for f in ("top_wins", "bot_wins", "equal", "self_close"))
    i, f, h = r["init_nodes"], r["final_nodes"], r["strips"]
    assert k == a + b + e + d
    assert i == h + r["gd"] + r["gi"] == f + e + d
    assert f == r["gi"] + r["terminal_a"] <= r["bands"]
    assert r["terminal_a"] <= b
    assert 0 <= f - r["gd"] <= a
    assert f <= r["touches_a"] <= k - d
    assert f <= r["top_owner"] <= k - d
    assert k - d >= r["immediate"]
    assert 4 * (5 * h + 4) <= 8 * (3 * h + 3) and 5 * h + 3 <= 65535
    # One record per initial node. Newborns exclude diagonals.
    writes = k - d
    reads = k + e
    assert i + writes == reads + f
    assert 5 * (a + b) + 6 * e + 2 * d == 5 * writes + e + 2 * d
    # Source-level stores in uninstrumented BM8, excluding the two
    # common sentinel stores after the loop and the separate word tape.
    link_halves = 5 * (a + b) + 6 * e + 2 * d
    old = 2 * link_halves + 8 * writes
    return dict(
        final=f,
        reads=reads,
        writes=writes,
        forward=r["terminal_a"],
        lower=f - r["gd"],
        immediate=r["immediate"],
        link_halves=link_halves,
        old_loop_bytes=old,
        new_loop_bytes=16 * writes,
        # candidate reserves 5s+4 IDs, old links reserve 3s+3 plus the rule space
        peak_slot_bytes=16 * (5 * h + 4),
        peak_rule_arena=32 * (3 * h + 3),
        initials=i,
        seal_repeats=r["bands"] - f,
    )


def audit():
    ref = c.archived()
    known = [row for row in c.rows(c.MAP / "results/block-costs.tsv") if int(row["is_open"])]
    cases = []
    for j, (line, old, base) in enumerate(
        zip((HERE / "a/census").read_text().splitlines(), known, ref, strict=True)
    ):
        r = dict(zip(FIELDS, map(int, line.split()), strict=True))
        assert j == r["index"]
        assert all(r[x] == int(old[x]) for x in r if x in old)
        assert r["raw"] == base["n"]
        assert r["puts"] <= r["steps"]
        extra = r["tape"] - int(old["put_bytes"])
        assert extra >= 0 and extra % 4 == 0
        if extra:
            print("escape bytes", old["block"], extra)
        cases.append({**r, **bill(r), "payload": int(old["put_bytes"])})
    print("wall_ms full_cost(core-ms) need3 need10 gate3 gate+20 gate-20 no-overlap3")
    print(
        c.fmt(
            [
                c.WALL,
                c.CREDIT,
                c.need(TARGET),
                c.need(c.GOAL),
                c.ceiling(TARGET),
                c.ceiling(TARGET, 1.2),
                c.ceiling(TARGET, 0.8),
                1 - c.need(TARGET, 0) / c.CREDIT,
            ]
        )
    )
    cols = FIELDS[2:] + [
        "reads",
        "writes",
        "lower",
        "link_halves",
        "old_loop_bytes",
        "new_loop_bytes",
        "seal_repeats",
        "payload",
    ]
    print("split", " ".join(cols), "max_slots_bytes max_rule_arena")
    for name, s in c.groups():
        print(
            name,
            *[sum(r[x] for r in cases[s]) for x in cols],
            *[max(r[x] for r in cases[s]) for x in ("peak_slot_bytes", "peak_rule_arena")],
        )
    return cases


def sample(pairs):
    rng = random.Random(20261224)

    def ratio(x):
        return sum(b for _, b in x) / sum(a for a, _ in x)

    values = sorted(ratio(rng.choices(pairs, k=len(pairs))) for _ in range(10000))
    return [values[249], values[9749]]


def score(data, mode):
    folder = HERE / "a"
    assert (folder / f"{mode}.reach").read_text().strip() == (
        folder / "controls"
    ).read_text().splitlines()[0]
    pairs = []
    for line, r in zip((folder / f"{mode}.pairs").read_text().splitlines(), data, strict=True):
        row = list(map(int, line.split()))
        assert row[:6] == [r[k] for k in ("index", "n", "m", "strips", "bands", "steps")]
        assert len(row) == 32 and min(row[6:]) > 0
        pairs.append((median(row[8::2]), median(row[9::2])))
    print(
        "layout split base_ms paid_ms ratio p025 p975 model_wall pctSaved(.8 1 1.2) core_ms_short3 pB noBstep_ratio noBshare_ratio"
    )
    for name, s in c.groups():
        b, t = [sum(x) / 1e6 for x in zip(*pairs[s], strict=True)]
        r = t / b
        c.check(r)
        p = sum(d["bot_wins"] for d in data[s]) / sum(d["steps"] for d in data[s])
        print(
            mode,
            name,
            c.fmt(
                [
                    b,
                    t,
                    r,
                    *sample(pairs[s]),
                    c.wall(r),
                    *[100 * (1 - c.wall(r, scale=z) / c.WALL) for z in (0.8, 1.0, 1.2)],
                    c.need(TARGET) - (1 - r) * c.CREDIT,
                    p,
                    r * (1 - p * c.PRICES[1] / c.CREDIT),
                    r * (1 - p),
                ]
            ),
        )
        if name == "held":
            held = r * (1 - p)
    return held


if __name__ == "__main__":
    rows = audit()
    offer = max(score(rows, "default"), score(rows, "jcc32"))
    print(
        "reversal worst generous ratio",
        c.fmt([offer]),
        "passes" if offer <= c.ceiling(TARGET, 1.2) else "stop",
    )
