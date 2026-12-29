"""Connect the graph charge to exact direct admissions, including stock fallbacks."""

from pathlib import Path
from statistics import median
import sys

from cost import M, RATES, WALL, WIRE, budget, census, fmt, need, wall

ROOT = Path(__file__).resolve().parent
DATA = ROOT / "whole/results"
sys.path.insert(0, str(ROOT / "whole"))
from score import SUITE


def read(path):
    lines = (DATA / path).read_text().splitlines()
    header = lines[0].split()[1:]
    return {k: dict(zip(header, map(int, xs), strict=True)) for k, *xs in map(str.split, lines[1:])}


def regressions():
    """A mutation is compared across both implementations and both routes."""
    total = failed = ok = 0
    for panel in ("panel", "adversaries"):
        for line in (DATA / panel).read_text().splitlines():
            if line.startswith("mutations "):
                _, _, n, e, k = line.split()
                assert int(n) == int(e) + int(k)
                total += int(n)
                failed += int(e)
                ok += int(k)
    print("differentials", total, "errors", failed, "accepted", ok)


def live():
    """Count logical visits. Do not apply the Wikidata visit mix to distinct."""
    ref = census()["C"]
    panel = read("census")
    edits = read("edits")
    x1, x4 = panel["begin-wikidata"], panel["begin-x4"]
    assert sum(r[0][0] for r in ref) == x1["m"]
    assert sum(r[1] for r in ref) == x1["d"]
    for key in x1:
        if not key.startswith("max"):
            assert x4[key] == 4 * x1[key]
    # Bypasses are accepted stock programs and cost their original visits.
    tag, size, kept, bits, compressed, accepted = (DATA / "bypass").read_text().split()
    assert (tag, compressed, accepted) == ("program", "0", "1")
    assert 0 < int(kept) <= min(int(size), 1 << int(bits))
    print("route programs prefixed untouched_m total_m cuts visits cuts_pct hits edits")
    for name in SUITE:
        t = panel["begin-" + name]
        assert t["program"] == t["accepted"] and not t["declined"]
        assert t["wired"] == t["captured"]
        if not t["program"]:
            assert not any(t.values())
            print(name, *(0 for _ in range(9)))
            continue
        b = int(name == "distinct")
        assert t["accepted"] - t["captured"] == b
        m = t["m"] + b * int(kept)
        d = t["d"]
        v = t["heads"] + b * int(kept)
        assert m == d + v
        print(
            name,
            t["program"],
            t["captured"],
            b * int(kept),
            m,
            d,
            v,
            fmt([100 * d / m]),
            t["hits"],
            t["edits"],
        )
        if name in edits:
            a = edits[name]
            assert a["edited"] == t["edits"] and not a["merged"]
            assert a["captured"] == t["captured"] and a["accepted"] == t["accepted"]
    assert edits["isolated"]["internal"] == edits["isolated"]["merged"] == 36
    assert edits["collision"]["attempts"] == 1 and edits["collision"]["accepted"] == 0


def headroom():
    """Required marginal saving for one more charged crossing.

    At fixed physical m let f = cuts/m, c = chase + marginal spell price,
    w = stock wire price and b = the candidate/stock wire ratio. Then
      f*c - w*(b - 1) - additional >= need(goal)
    is necessary. Count, validation, any dictionary change and all other
    overhead together must fit in 'additional'. Solve also for the minimum
    fraction of the nominal m-based price that must actually vanish.
    """
    blocks = census()["C"][117:]
    m = sum(r[0][0] for r in blocks)
    d = sum(r[1] for r in blocks)
    q = sum(r[2] for r in blocks)
    f = d / m
    prices = budget(d, m)
    target = WALL * 0.97
    print(
        "held stable extra_ns/m residual_ns/m residual_core_ms fixed117_ms pair_ms min_effective_ns/visit min_pct"
    )
    for line in (ROOT / "measured.txt").read_text().splitlines():
        fields = line.split()
        if not fields[0].startswith("scalar-") or fields[1] != "held":
            continue
        rows = (ROOT / (fields[0] + ".tsv")).read_text().splitlines()[117:]
        assert len(rows) == len(blocks)
        pairs = [list(map(int, row.split()[8:])) for row in rows]
        r = sum(median(a[1::2]) for a in pairs) / sum(median(a[::2]) for a in pairs)
        assert fmt([r]) == fields[4]
        extra = (r - 1) * WIRE
        residual = [p - extra for p in prices]
        effective = (need(target) + extra) / f
        assert abs(wall(f * RATES[0] - extra - residual[0]) - target) < 1e-9
        print(
            fields[0],
            fmt(
                [
                    extra,
                    residual[0],
                    *(M * x for x in residual),
                    effective,
                    effective / RATES[0] * 100,
                ]
            ),
        )
    print("free reads ceiling ns/queried-row", fmt([p * m / q for p in prices]))


def gates():
    """Use the registered point and interval gate independently by build."""
    seen = set()
    for line in (DATA / "score").read_text().splitlines():
        f = line.split()
        if f[1:3] != ["x4", "direct"]:
            continue
        assert f[0] not in seen and f[3:5] == ["12", "4"]
        seen.add(f[0])
        ratio, lo, hi = map(float, f[7:10])
        passed = ratio <= 0.97 and hi < 1
        print(
            f[0],
            "direct",
            fmt([ratio, lo, hi]),
            "passed",
            passed,
            "reduction from trial % to reach 0.97",
            fmt([100 * (1 - 0.97 / ratio)]),
        )
    assert seen == {"default", "jcc32"}


if __name__ == "__main__":
    regressions()
    live()
    headroom()
    gates()
