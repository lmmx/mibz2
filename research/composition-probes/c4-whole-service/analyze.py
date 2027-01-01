"""Paired analysis of all rounds. Time columns in outputs are ms unless marked."""

import math
import random
import statistics as st
import sys
from collections import defaultdict
from functools import lru_cache

from evidence import D, read, tsv

MEAN = st.fmean
MED = st.median
B = 20000


@lru_cache(maxsize=4)
def resamples(n):
    rng = random.Random(542)
    return [rng.choices(range(n), k=n) for _ in range(B)]


def boot(values):
    n = len(values)
    out = sorted(sum(values[i] for i in b) / n for b in resamples(n))
    return (MEAN(values), out[B // 40], out[B - B // 40 - 1])


def ratio(values):
    return [math.exp(x) for x in boot([math.log(v) for v in values])]


def stock():
    groups = defaultdict(list)
    for phase in ("main", "over", "guards"):
        for row in read(D / (phase + ".tsv")):
            if row["build"] == "stock":
                groups[(row["file"], int(row["workers"]), row["layout"])].append(row)
    for (name, w, layout), rows in sorted(groups.items()):

        def values(k):
            return [int(r[k]) for r in rows]

        ms = [x / 1e6 for x in values("ns")]
        yield dict(
            case=name,
            w=w,
            layout=layout,
            n=len(rows),
            median=MED(ms),
            low=min(ms),
            high=max(ms),
            user=10 * MED(values("uticks")),
            system=10 * MED(values("sticks")),
            minor=MED(values("minor")),
            major=sum(values("major")),
            rss_kb=MED(values("rss_kb")),
            max_rss_kb=max(values("rss_kb")),
            exact=sum(values("exact")),
            hash=rows[0]["hash"],
        )


def point(r, field):
    return (r["api"] if field == "paid" else r["fresh_equiv"]) / 1e6


def contrast(a, b, name, kind):
    # Ratio a/b. Positive wall or work difference means a saves time vs b.
    n = len(a)
    assert n == len(b) >= 8
    w = a[0]["w"]
    assert all(x["round"] == y["round"] and x["w"] == y["w"] == w for x, y in zip(a, b))
    left = [point(x, kind) for x in a]
    right = [point(x, kind) for x in b]
    gm, lo, hi = ratio([x / y for x, y in zip(left, right)])
    wall, wlo, whi = boot([y - x for x, y in zip(left, right)])

    def delta(k, scale=1):
        return MEAN([(y[k] - x[k]) / scale for x, y in zip(a, b)])

    cpu = delta("work", 1e6 * w)
    touch = delta("touch_cpu", 1e6 * w) if kind == "paid" else 0
    warm = delta("again", 1e6 * w)
    added = delta("added", 1e6 * w)
    active = delta("active", 1e6 * w)
    assert math.isclose(
        wall,
        active
        + delta("idle_active", 1e6)
        + delta("extern", 1e6)
        + (delta("prepare", 1e6) if kind == "paid" else 0.0),
        abs_tol=1e-7,
    )
    return dict(
        arm=name,
        basis=kind,
        n=n,
        gm=gm,
        low=lo,
        high=hi,
        wall=wall,
        wall_lo=wlo,
        wall_hi=whi,
        med_a=MED(left),
        med_b=MED(right),
        wins=sum(x < y for x, y in zip(left, right)),
        cpu_w=cpu,
        touch_w=touch,
        added_w=added,
        warm_w=warm,
        active_w=active,
        idle=delta("idle_active", 1e6),
        external=delta("extern", 1e6),
        prepare=delta("prepare", 1e6),
        model=delta("model_wall", 1e6),
        user_w=delta("user", 1e6 * w),
        kernel_w=delta("kernel", 1e6 * w),
        minor=delta("minor"),
        rss_kb=delta("rss_kb"),
        pass_fraction=wall / cpu if cpu > 0 else "NA",
        gate=int(hi < 1 and cpu > 0 and wall >= cpu / 2) if name.startswith("remove") else "NA",
    )


def variants(phase, layout):
    groups = defaultdict(list)
    for r in read(D / f"service-{phase}.tsv"):
        if r["layout"] == layout:
            groups[int(r["extra"]), int(r["prep"])].append(
                {k: float(v) for k, v in r.items() if k not in ("trace", "layout", "file")}
            )
    return groups


def summary(phase, layout, g):
    for (e, p), rows in sorted(g.items()):
        out = dict(phase=phase, layout=layout, extra=e, prep=p, n=len(rows))
        for key in rows[0]:
            if key in ("extra", "prep", "seq", "round"):
                continue
            v = [r[key] for r in rows]
            out[key] = MED(v)
        for key in (
            "api",
            "work",
            "active",
            "touch_cpu",
            "idle_active",
            "prepare",
            "user",
            "kernel",
            "pass_again",
            "pass_added",
            "again",
            "added",
        ):
            out[key + "_mean"] = MEAN(r[key] for r in rows)
        out["idle_pct"] = 100 * MED(r["idle_active"] / r["epoch"] for r in rows)
        out["model_idle_pct"] = 100 * MED(r["model_idle"] / r["model_wall"] for r in rows)
        out["pass_again_min"] = min(r["pass_again"] for r in rows)
        out["pass_again_max"] = max(r["pass_again"] for r in rows)
        out["model_direct_mae"] = MEAN(abs(r["direct"] - r["model_direct"]) for r in rows)
        out["dropped_ms"] = MED((r["work"] - r["again"]) / r["w"] / 1e6 for r in rows)
        yield out


def pairs(phase, layout, g):
    a, b = g[0, 0], g[1, 0]
    yield contrast(a, b, "remove_fresh", "paid")
    if phase != "dose":
        c, d = g[0, 1], g[1, 1]
        for kind in ("paid", "excl_touch"):
            yield contrast(c, d, "remove_prepared", kind)
            yield contrast(c, a, "prepay_0", kind)
            yield contrast(d, b, "prepay_1", kind)


def interactions(phase, layout, g):
    for kind in ("paid", "excl_touch"):
        v = []
        for a, b, c, d in zip(g[0, 0], g[1, 0], g[0, 1], g[1, 1]):
            assert len({x["round"] for x in (a, b, c, d)}) == 1
            v.append(point(d, kind) * point(a, kind) / (point(c, kind) * point(b, kind)))
        gm, lo, hi = ratio(v)
        yield dict(
            phase=phase,
            layout=layout,
            basis=kind,
            n=len(v),
            multiplier=gm,
            low=lo,
            high=hi,
            log_interaction=math.log(gm),
        )


def rounded(rows):
    for row in rows:
        yield {k: round(v, 7) if isinstance(v, float) else v for k, v in row.items()}


def run(phases):
    stats = []
    table = []
    cross = []
    for name in phases:
        for layout in "DJ":
            g = variants(name, layout)
            stats.extend(summary(name, layout, g))
            for row in pairs(name, layout, g):
                table.append(dict(phase=name, layout=layout, **row))
                print(
                    f"{name:5} {layout} {row['arm']:16} {row['basis']:10} {row['gm']:.3f} [{row['low']:.3f},{row['high']:.3f}]"
                    f" wall {row['wall']:7.1f} cpu/W {row['cpu_w']:7.1f} warm/W {row['warm_w']:7.1f} idle {row['idle']:6.1f} gate {row['gate']}"
                )
            if name != "dose":
                cross.extend(interactions(name, layout, g))
    tsv(D / "stock.tsv", rounded(stock()))
    tsv(D / "cells.tsv", rounded(stats))
    tsv(D / "pairs.tsv", rounded(table))
    tsv(D / "interaction.tsv", rounded(cross))


if __name__ == "__main__":
    run(sys.argv[1:] or ["main", "over", "dose"])
