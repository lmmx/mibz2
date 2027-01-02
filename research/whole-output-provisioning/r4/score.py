#!/usr/bin/env python3
"""score.py smoke ROWS EXPECTED | judge ROWS EXPECTED

`judge` applies README.md's rule to the i9 rows. Ratios are to v0.5.35's `decode_parallel`, paired by
round: the geometric mean and a 95% t interval. Exit 1 and `VOID` if any row fails its own checks.
"""

import functools
import json
import math
import statistics as st
import sys
from collections import defaultdict
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[3] / "bench"))
from release_preflight import paired_ratio_ci  # noqa: E402

BASE = "0.5.35"
WIKI = ["wikidata-x4", "wikidata-distinct-1200"]
ORDERS = ["smallest first", "largest first", "mixed"]
GUARDS = ["small-32", "text-x8", "text", "random"]
FEW = ["x4, 4 threads", "mixed, 4 threads", "text, 4 threads"]
EVERY = [BASE, "api", "into", "bare", "once", "plain"]
WANT = dict.fromkeys([*WIKI, *GUARDS], EVERY)
WANT |= dict.fromkeys(ORDERS, [a for a in EVERY if a != "once"])
WANT |= dict.fromkeys(FEW, [BASE, "into", "plain"])
# a process has one first call, so the cells that decide on it have twice the rounds
ROUNDS = dict.fromkeys(WANT, 12) | dict.fromkeys([*WIKI, FEW[0]], 24)


def lap(r: dict, n: int, *keys: str) -> float:
    return sum(c[k] for c in r["calls"] if c["lap"] == n for k in keys)


def later(r: dict, *keys: str) -> float:
    laps = sorted({c["lap"] for c in r["calls"]})[1:]
    return st.median(lap(r, n, *keys) for n in laps)


def first(r: dict) -> float:
    return r["calls"][0]["call_ms"]


def call(r: dict) -> float:
    return later(r, "call_ms")


def once_each(r: dict) -> float:
    """The first lap and every free: what a caller pays to decode each file once."""
    return lap(r, 0, "call_ms", "free_ms") + r["last_free_ms"]


def alone(r: dict) -> float:
    """A later call and its own free (`once`: a buffer made, used and released)."""
    return later(r, "call_ms", "free_ms")


def group(rows: list[dict]) -> dict:
    g: dict = defaultdict(dict)
    for r in rows:
        key = (r["round"], r["arm"])
        if key in g[r["build"], r["cell"]]:
            raise ValueError(f"two rows for {r['build']} {r['cell']} {key}")
        g[r["build"], r["cell"]][key] = r
    return g


def ratio(cell: dict, arm: str, f, base: str = BASE) -> tuple[float, float, float]:
    rounds = sorted({k[0] for k in cell})
    return paired_ratio_ci([f(cell[r, arm]) for r in rounds], [f(cell[r, base]) for r in rounds])


@functools.cache
def t_crit(df: int, tail: float) -> float:
    """Student's t with `tail` above it: Simpson's rule on the density, then bisection."""
    c = math.exp(math.lgamma((df + 1) / 2) - math.lgamma(df / 2)) / math.sqrt(df * math.pi)

    def above(x: float) -> float:
        n, h = 400, x / 400
        y = [(1 + (i * h) ** 2 / df) ** (-(df + 1) / 2) for i in range(n + 1)]
        return 0.5 - c * h / 3 * (y[0] + y[-1] + 4 * sum(y[1:-1:2]) + 2 * sum(y[2:-1:2]))

    lo, hi = 0.0, 60.0
    for _ in range(60):
        mid = (lo + hi) / 2
        lo, hi = (mid, hi) if above(mid) > tail else (lo, mid)
    return hi


def widen(t: tuple, among: int, n: int) -> tuple:
    """`t`'s interval over `n` rounds, widened so that all of `among` such hold at once (95%)."""
    k = t_crit(n - 1, 0.025 / among) / t_crit(n - 1, 0.025)
    half = math.log(t[2] / t[0]) * k
    return t[0], t[0] * math.exp(-half), t[0] * math.exp(half)


def bounded(deciding: dict, guards: dict, n: int, good: str) -> tuple[str, list[str]]:
    """`good` needs every deciding cell's upper bound at 1.03 or less; the guards, too noisy for
    a bound, can only say SLOWER, by intervals widened for their number. Maps a name to (ratio, by).
    """
    guards = {k: (widen(t, len(guards), n), by) for k, (t, by) in guards.items()}
    if any(slower(t, by) for t, by in [*deciding.values(), *guards.values()]):
        cls = "SLOWER"
    else:
        cls = good if all(t[2] <= 1.03 for t, _ in deciding.values()) else "UNCLEAR"
    why = [f"{k}: {show(t)}" for k, (t, _) in deciding.items()]
    why += [f"guard, {k}: {show(t)}, widened for {len(guards)}" for k, (t, _) in guards.items()]
    return cls, why


def slower(t: tuple, by: float = 1.01) -> bool:
    """Beyond noise and by more than `by`: one of many cells passes 1 by chance alone."""
    return t[1] > 1 and t[0] > by


def show(t: tuple) -> str:
    return "{:.3f} [{:.3f}, {:.3f}]".format(*t)


def faults(rows: list[dict], expected: dict, i9: bool) -> list[str]:
    """Why the run is void; empty if it is not. `i9` False: the dry run, on a chosen route."""
    bad = [] if rows else ["no rows"]
    for r in rows:
        where = f"{r['build']} {r['cell']} {r['arm']} round {r['round']}"
        few = r["cell"] in FEW
        for c in r["calls"]:
            name = r["files"][c["file"]]
            if [c["out"], c["hash"]] != expected.get(name):
                bad.append(f"{where}: {name} is not libbzip2's bytes")
            if r["arm"] in (BASE, "api"):
                continue
            if c["direct"] == few:
                bad.append(
                    f"{where}: {name} took the {'direct' if c['direct'] else 'general'} route"
                )
            if c["grows"] and (not few or c["lap"]):
                # (on a 10-thread first lap: `decode_parallel` would have had to start again)
                bad.append(f"{where}: {name} grew the buffer")
            keeps = r["arm"] in ("into", "plain") and not few and (c["lap"] or c["file"])
            if (c["warm"] > 0) != bool(keeps):
                bad.append(f"{where}: {c['warm']} decoders kept")
        if i9 and (r["route"] is not None or r["workers"] != (4 if few else 10)):
            bad.append(f"{where}: {r['workers']} threads, route {r['route']}")
        if (r["admitted"] > 0) == few:
            bad.append(f"{where}: the direct route admits {r['admitted']} workers")
    try:
        g = group(rows)
    except ValueError as e:
        return [*bad, str(e)]
    for (b, cell), d in g.items():
        want = [a for a in WANT[cell] if b == "default" or a != "plain"]
        if set(d) != {(r, a) for r in {k[0] for k in d} for a in want}:
            bad.append(f"{b} {cell}: a round is incomplete")
    return bad


def classify(g: dict) -> list[tuple[str, str, list[str]]]:
    """(question, class, reasons), from the default build alone."""
    d = {c: g["default", c] for c in WANT}
    out = []

    n = len({k[0] for k in d[GUARDS[0]]})
    both = (("first call", first, 1.02), ("later calls", call, 1.01))

    # 1. the existing call is left as it was
    def api(cells: list[str]) -> dict:
        return {f"{c}, {w}": (ratio(d[c], "api", f), by) for c in cells for w, f, by in both}

    out.append(("decode_parallel", *bounded(api(WIKI), api(GUARDS), n, "UNCHANGED")))

    # 2. later calls into a kept buffer
    x = {c: ratio(d[c], "into", call) for c in WIKI}
    if any(slower(v) for v in x.values()):
        cls = "SLOWER"
    elif all(v[2] < 1 and v[0] <= 0.97 for v in x.values()):
        cls = "MATERIAL"
    elif all(v[2] < 1 for v in x.values()):
        cls = "SMALL"
    else:
        cls = "NOT ESTABLISHED"
    out.append(("later calls", cls, [f"{c}: {show(v)}" for c, v in x.items()]))

    # 3. the first call on either route, and a buffer used once, its release charged
    x = {c: (ratio(d[c], "into", first), 1.02) for c in [*WIKI, FEW[0]]}
    x |= {f"{c}, made, used and released": (ratio(d[c], "once", alone), 1.02) for c in WIKI}
    y = {c: (ratio(d[c], "into", first), 1.02) for c in [*GUARDS, FEW[2]]}
    out.append(("first call", *bounded(x, y, n, "NO COST")))

    # 4. different files, each decoded once, every growth and free charged
    x = {o: ratio(d[o], "into", once_each) for o in ORDERS}
    if any(slower(v) for v in x.values()):
        cls = "SLOWER"
    else:
        cls = "HOLDS" if all(v[2] < 1 for v in x.values()) else "NOT ESTABLISHED"
    out.append(("files in sequence", cls, [f"{o}: {show(v)}" for o, v in x.items()]))

    # 5. the small-output regression of the bare kept buffer
    x = {(c, a): ratio(d[c], a, call) for c in GUARDS for a in ("into", "bare")}
    x |= {("text, 4 threads", "into"): ratio(d["text, 4 threads"], "into", call)}
    v = [t for (c, a), t in x.items() if a == "into"]
    if any(slower(t) for t in v):
        cls = "NOT RESOLVED"
    else:
        cls = "RESOLVED" if all(t[2] <= 1.03 for t in v) else "UNCLEAR"
    why = [
        f"{c}: {show(t)}" + (f"; bare {show(x[c, 'bare'])}" if (c, "bare") in x else "")
        for (c, a), t in x.items()
        if a == "into"
    ]
    out.append(("small outputs", cls, why))

    # 6. the general route, and the room of a system without mremap
    x = {(c, "into", "later calls"): call for c in FEW[:1]}
    x |= {(FEW[1], a, "each once"): once_each for a in ("into", "plain")}
    x |= {(o, "plain", "each once"): once_each for o in ORDERS}
    x |= {(c, "plain", w): f for c in [*WIKI, FEW[0]] for w, f, _ in both}
    y = {(c, "plain", w): f for c in [*GUARDS, FEW[2]] for w, f, _ in both}
    y |= {(FEW[2], "into", "later calls"): call}

    def fall(v: dict) -> dict:
        return {f"{c}, {a}, {w}": (ratio(d[c], a, f), 1.03) for (c, a, w), f in v.items()}

    out.append(("fallbacks", *bounded(fall(x), fall(y), n, "NO LOSS")))

    # 7. memory: peak, both relatively and absolutely
    why = []
    for c in WANT:
        r = ratio(d[c], "into", lambda r: r["hwm_kib"])[0]
        more = st.median(
            d[c][k, "into"]["hwm_kib"] - d[c][k, BASE]["hwm_kib"] for k in {k[0] for k in d[c]}
        )
        if r > 1.02 and more > 8 << 10:
            why.append(f"{c}: {r:.3f}, {more / 1024:.0f} MiB more")
    out.append(("peak RSS", "HIGHER" if why else "WITHIN 2% OR 8 MiB", why))
    return out


def table(g: dict) -> None:
    for (b, c), d in sorted(g.items()):
        rounds = sorted({k[0] for k in d})
        arms = [a for a in WANT[c] if (rounds[0], a) in d]
        print(f"\n### {c}, {b} build, {len(rounds)} rounds\n")
        head = ["arm", "first lap ms", "ratio", "later lap ms", "ratio", "later, with frees", "each once, with frees",
                "last release ms", "process wall", "CPU", "faults a lap", "grows", "peak", "held between calls", "after release", "others"]  # fmt: skip
        print("| " + " | ".join(head) + " |\n|---|" + "--:|" * (len(head) - 1))
        for a in arms:
            m = lambda f: st.median(f(d[r, a]) for r in rounds)  # noqa: B023, E731
            q = lambda f: "1" if a == BASE else show(ratio(d, a, f))  # noqa: B023, E731
            mib = lambda f: f"{m(f) / 1024:.0f}"  # noqa: B023, E731
            print("| " + " | ".join([
                a, f"{m(lambda r: lap(r, 0, 'call_ms')):.1f}", q(lambda r: lap(r, 0, "call_ms")), f"{m(call):.1f}", q(call),
                q(alone), q(once_each), f"{m(lambda r: r['last_free_ms']):.1f}", q(lambda r: r["wall_ms"]), q(lambda r: r["cpu_ms"]),
                f"{m(lambda r: later(r, 'minflt')):.0f}", f"{m(lambda r: sum(c['grows'] for c in r['calls'])):.0f}",
                mib(lambda r: r["hwm_kib"]), mib(lambda r: r["calls"][-1]["idle_rss_kib"]), mib(lambda r: r["end_rss_kib"]),
                f"{m(lambda r: r['others_busy']):.2f}",
            ]) + " |")  # fmt: skip


def main() -> None:
    mode, rows, expected = (
        sys.argv[1],
        [json.loads(x) for x in open(sys.argv[2])],
        json.load(open(sys.argv[3])),
    )
    bad = faults(rows, expected, mode == "judge")
    g = group(rows) if not bad else {}
    if mode == "judge" and not bad:
        want = {("default", c, n) for c, n in ROUNDS.items()} | {
            ("jcc32", c, 6) for c in [*WIKI, *ORDERS]
        }
        have = {(b, c, len({k[0] for k in d})) for (b, c), d in g.items()}
        if have != want:
            bad.append(f"cells or rounds differ from the plan: {sorted(have ^ want)}")
    if bad:
        print("VOID\n" + "\n".join(f"- {b}" for b in bad[:40]))
        sys.exit(1)
    if mode == "smoke":
        print(f"{len(rows)} rows, none void")
        return
    for q, cls, why in classify(g):
        print(f"{q}: {cls}")
        for w in why:
            print(f"- {w}")
    print(
        "\nMiB for memory. The default build decides. The 32-byte-aligned build is reported and never decides."
    )
    table(g)


if __name__ == "__main__":
    main()
