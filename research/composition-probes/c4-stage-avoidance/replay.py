"""Replay the actual C4 task shapes under the frozen service substitutions."""

import sys
from math import isclose
from pathlib import Path

from price import (
    ALL,
    BASE,
    CASES,
    FRACTION,
    FREQ,
    LONG_MS,
    OUT,
    PRICES,
    TARGET,
    C,
    W,
    cost,
    eligible,
    geometry,
    save,
)
from record import D, pinned, read, sha


def project(c4, units, x, z, case, prices, late):
    """Change only eligible jobs and leave the other programs fully paid."""
    old = c4.task(z, "base")
    if x is None or not eligible(x, case):
        return old
    assert old.rank and x["m"] == units
    before, walk, emit = cost(x, case, prices)
    lit = x["m"] - x["crossings"]
    pre = old.pre - z["induction"] - z["wire"] + before
    write = old.write - z["short"] * lit / x["m"] + emit
    if late:
        pre += walk
        walk = 0
    assert pre >= 0 and write >= 0 and walk >= 0
    return c4.Task(pre, walk, write, True)


def replay(w, dst):
    """Reproduce baseline schedules and apply both length-claim assumptions."""
    prior = pinned(w)
    sys.path.insert(0, str(prior))
    import pricing as c4

    c4.tests()
    assert sha(D / "whole.json") == sha(prior / "data/whole.json")
    assert W == c4.W and FRACTION == c4.FACTOR and OUT == c4.N and BASE == c4.WALL
    assert (
        c4.CLOCK * 1e6 == FREQ
        and isclose(c4.LONG_MS, LONG_MS)
        and isclose(c4.COST["chase"] * FREQ / ALL, C)
    )
    g = c4.census()
    assert len(g) == 928 and sum(x["m"] for x in g.values()) + sum(c4.EXTRA.values()) == ALL
    assert sum(x["longs"] for x in g.values()) == int((D / "post-long.txt").read_text())
    raw = geometry(c4.TARGET)
    assert set(g) == set(raw)
    original = {
        (r["phase"], r["layout"], r["shape"]): r
        for r in read(prior / "data/forecast.tsv")
        if r["case"] == "base"
    }
    assert len(original) == 12 and sum(int(x["compatible"]) for x in original.values()) == 9
    rows = []
    limit = c4.S["magic_scan"]["cpu_ms"] / W
    for (phase, layout, shape), ref in original.items():
        b = c4.blocks(phase, layout)
        z = c4.allocate(b, g, shape)
        assert len(b) == len(z) == 1724
        base = c4.run([c4.task(y, "base") for y in z], W)
        for q, l in [
            ("replay_wall", "wall"),
            ("direct", "direct"),
            ("last", "last"),
            ("tail", "end_idle"),
            ("window", "window_idle"),
        ]:
            assert abs(getattr(base, l) - float(ref[q])) < 1e-7
        assert isclose(base.work + c4.S["magic_scan"]["cpu_ms"], c4.CPU)
        assert (BASE - base.wall >= limit) == bool(int(ref["compatible"]))
        for form in CASES:
            for label, charges in PRICES.items():
                for late in (0, 1):
                    worlds = [
                        project(c4, g.get(i, {}).get("m"), raw.get(i), y, form, charges, late)
                        for i, y in enumerate(z)
                    ]
                    calc = c4.run(worlds, W)
                    gross = base.work - calc.work
                    delta = base.wall - calc.wall
                    adjusted = delta * FRACTION if delta > 0 else delta
                    assert isclose(delta, gross / W + base.idle - calc.idle, abs_tol=1e-7)
                    rows.append(
                        dict(
                            phase=phase,
                            layout=layout,
                            shape=shape,
                            form=form,
                            price=label,
                            late=late,
                            compatible=int(ref["compatible"]),
                            baseline=base.wall,
                            residual=BASE - base.wall - limit,
                            old_direct=base.direct,
                            old_window=base.window_idle,
                            old_tail=base.end_idle,
                            gross_ms=gross,
                            ideal_ms=gross / W,
                            raw_ms=delta,
                            adjusted_ms=adjusted,
                            raw_wall=BASE - delta,
                            adjusted_wall=BASE - adjusted,
                            raw_gbs=OUT / 1e6 / (BASE - delta),
                            adjusted_gbs=OUT / 1e6 / (BASE - adjusted),
                            at_target=int(BASE - adjusted <= TARGET),
                            replay_wall=calc.wall,
                            window=calc.window_idle,
                            tail=calc.end_idle,
                            direct=calc.direct,
                            peak=calc.peak,
                            last=calc.last,
                        )
                    )
    save(dst / "replay.tsv", rows)
    print(
        "12 reference schedules verified. Compatible schedules only below. All saved in replay.tsv."
    )
    print("form price late core_ms raw_wall_delta adjusted_wall_delta adjusted_GBs hits direct")
    for form in CASES:
        for label in PRICES:
            for late in (0, 1):
                part = [
                    r
                    for r in rows
                    if r["compatible"] and (r["form"], r["price"], r["late"]) == (form, label, late)
                ]
                assert len(part) == 9

                def spread(k):
                    a = [r[k] for r in part]
                    return f"{min(a):.3f}..{max(a):.3f}"

                print(
                    form,
                    label,
                    late,
                    *(spread(k) for k in ("gross_ms", "raw_ms", "adjusted_ms", "adjusted_gbs")),
                    sum(r["at_target"] for r in part),
                    spread("direct"),
                )


if __name__ == "__main__":
    replay(*map(Path, sys.argv[1:]))
