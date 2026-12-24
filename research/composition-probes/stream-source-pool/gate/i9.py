#!/usr/bin/env python3
"""bench-stream-pool-gate-i9: `i9.py run OUT INPUTS BIN_default BIN_jcc32`, `i9.py score OUT`.
README.md beside this file holds the cells, the rule and the predictions, frozen before any data.
The inputs, the decode and the interval are the first run's (../i9.py)."""
import importlib.util, json, os, re, sys, time
from pathlib import Path

_spec = importlib.util.spec_from_file_location("first_i9", Path(__file__).resolve().parents[1] / "i9.py")
first = importlib.util.module_from_spec(_spec)
_spec.loader.exec_module(first)

ROUNDS = 12
SETTLE = float(os.environ.get("SETTLE", "1.5"))
PRIMARY = ["wikidata-x4", "distinct-1200"]
GUARDS = ["text-x8", "pattern", "random"]
CAPS = [6, 5, 7]  # (tried in this order)
CAPS_AT_SIX = [5, 4]
CPU_AT_MOST = 1.8  # (text, pool over serial: above it at caps 6 and 5 alike, every cap is dropped)


def caps(cs, w=""):
    return [f"pool{w}-c{c}" for c in cs]


# (build, placement, threads, inputs, arms)
CELLS = [
    ("default", "all", 10, PRIMARY, ["serial", "pool", "pool-c6"]),
    ("jcc32", "all", 10, PRIMARY, ["serial", "pool-c6"]),
    ("default", "all", 10, GUARDS, ["serial", "pool", *caps(CAPS), "mem", "mem-c6"]),
    ("default", "all", 10, ["zeros"], ["serial", "pool-c6"]),
    ("jcc32", "all", 10, ["text-x8", "pattern"], ["serial", *caps(CAPS)]),
    ("default", "pinned", 10, PRIMARY, ["serial", "pool-c6"]),
    ("default", "pinned", 10, GUARDS, ["serial", *caps(CAPS)]),
    ("default", "all", 8, PRIMARY, ["serial", "pool-c6"]),
    ("default", "all", 8, GUARDS, ["serial", *caps(CAPS)]),
    ("default", "all", 20, PRIMARY, ["serial", "pool-w10-c6"]),
    ("default", "all", 20, GUARDS, ["serial", *caps(CAPS, "-w10")]),
    ("default", "pinned", 6, PRIMARY, ["serial", "pool-c5"]),
    ("default", "pinned", 6, GUARDS, ["serial", *caps(CAPS_AT_SIX)]),
    ("default", "all", 4, PRIMARY, ["serial", "pool-w5"]),
    ("default", "all", 4, GUARDS, ["serial", "pool-w5"]),
]
WIDE = [("all", 10), ("pinned", 10), ("all", 8), ("all", 20)]


def grid():
    for build, place, t, names, arms in CELLS:
        for n in names:
            yield build, place, t, n, arms


def run(out, inputs, bins):
    one = first.cores()
    path = lambda n: str(inputs / f"{n}.bz2")
    arms = {}
    for build, _, _, n, a in grid():
        arms.setdefault((build, n), []).extend(x for x in a if x not in arms.get((build, n), []))
    refs = {}
    with (out / "exact.jsonl").open("w") as o:
        for (build, n), a in arms.items():
            for arm in dict.fromkeys(["serial", *(caps([*CAPS, *CAPS_AT_SIX]) if n in PRIMARY else []), *a]):
                r = first.decode(bins[build], arm, path(n), 10, check=True)
                print(json.dumps({"input": n, "build": build, "arm": arm, **r}), file=o, flush=True)
                ref = refs.setdefault(n, (r["bytes"], r["crc"]))
                if ref != (r["bytes"], r["crc"]):
                    raise SystemExit(f"{n} {build} {arm}: output differs")
                if arm.startswith("pool") and "repaired: 0," not in r["note"]:
                    raise SystemExit(f"{n}: the pool did not decode every block: {r['note']}")
    with (out / "rows.jsonl").open("w") as o:
        for build, place, t, n, arms in grid():
            if place == "pinned" and len(one) < t:
                raise SystemExit(f"pinned {t} needs {t} cores, have {len(one)}")
            cpus = set(one[:t]) if place == "pinned" else None
            for i in range(-1, ROUNDS):  # (round -1 is a warm-up, dropped)
                k = i % len(arms)
                order = arms[k:] + arms[:k]
                for arm in order if i // len(arms) % 2 == 0 else order[::-1]:
                    time.sleep(SETTLE)
                    r = first.decode(bins[build], arm, path(n), t, cpus)
                    if r["bytes"] != refs[n][0]:
                        raise SystemExit(f"{n} {arm}: {r['bytes']} bytes")
                    if i >= 0:
                        print(json.dumps({"build": build, "place": place, "threads": t, "input": n,
                                          "round": i, "arm": arm, **r}), file=o, flush=True)


def admits(primary, guards):
    """The rule at one placement: intervals [ratio, low, high] of pool/serial wall, a guard's in each build"""
    if max(v[2] for v in primary) > 0.95:
        return "a primary's gain is under 5%"
    gain = 1 - min(v[2] for v in primary)
    for n, v in guards:
        if v[0] > 1.05 or (n == "text-x8" and v[1] > 1 and gain < 3 * (v[0] - 1)):
            return f"{n} {v[0]:.3f}"
    return ""


def verdict(c, cpu, held):
    """`c[(build, place, threads, input, arm)]` = arm/serial wall [ratio, low, high], and `cpu` the
    same of CPU; `held` the caps that held a block on a primary input"""
    def at(place, t, cap, w="", prim=None):
        g = [(n, c["default", place, t, n, f"pool{w}{cap}"]) for n in GUARDS]
        p = [c["default", place, t, n, f"pool{w}{prim or cap}"] for n in PRIMARY]
        if (place, t) == ("all", 10):
            p += [c["jcc32", place, t, n, "pool-c6"] for n in PRIMARY]
            g.append(("zeros", c["default", place, t, "zeros", "pool-c6"]))
            g += [(n, c["jcc32", place, t, n, f"pool{cap}"]) for n in ("text-x8", "pattern")]
        return admits(p, g)

    burnt = [cpu["default", "all", 10, "text-x8", f"pool-c{x}"][0] for x in (6, 5)]
    dropped = min(burnt) > CPU_AT_MOST

    def refused(x):
        return "dropped, text's CPU" if dropped else "held a primary's block" if x in held else ""

    lines, admitted, cap = [f"text's CPU at caps 6 and 5: {burnt[0]:.3f} and {burnt[1]:.3f} of serial's"], [], None
    for x in CAPS:
        no = refused(x) or at("all", 10, f"-c{x}", prim="-c6")
        lines.append(f"all 10, cap {x}: {no or 'passes'}")
        if not no:
            cap = x
            break
    for place, t in WIDE if cap else []:
        no = at(place, t, f"-c{cap}", "-w10" if t == 20 else "", prim="-c6")
        lines.append(f"{place} {t}, cap {cap}: {no or 'passes'}")
        admitted += [] if no else [f"{place}_{t}:c{cap}"]
    for x in CAPS_AT_SIX:
        no = refused(x) or at("pinned", 6, f"-c{x}", prim="-c5")
        lines.append(f"pinned 6, cap {x}: {no or 'passes'}")
        if not no:
            admitted.append(f"pinned_6:c{x}")
            break
    no = at("all", 4, "", "-w5")
    lines.append(f"all 4, five threads: {no or 'passes'}")
    admitted += [] if no else ["all_4:w5"]
    return lines, "ADMIT " + ",".join(admitted) if admitted else "NONE"


def score(out):
    rows = {}
    for l in (out / "rows.jsonl").open():
        r = json.loads(l)
        rows.setdefault((r["build"], r["place"], r["threads"], r["input"], r["arm"]), {})[r["round"]] = r
    held = set()  # (in the exact pass, which runs every cap on the primaries, or in a timed decode)
    exact = [json.loads(l) for l in (out / "exact.jsonl").open()]
    for r in exact + [r for cell in rows.values() for r in cell.values()]:
        m = re.search(r"held: (\d+)", r["note"])
        if r["input"] in PRIMARY and m and int(m[1]):
            held.add(int(r["arm"].rsplit("-c", 1)[1]))
    text, cells, cpu = [], {}, {}
    for build, place, t, n, arms in grid():
        got = {a: rows.get((build, place, t, n, a), {}) for a in arms}
        if any(sorted(g) != list(range(ROUNDS)) for g in got.values()):
            raise SystemExit(f"incomplete cell {build} {place} {t} {n}")
        for a in arms[1:]:
            rs = {}
            for m in ("wall", "cpu", "rss"):
                rs[m] = first.ratio(*([max(got[x][i][m], 1e-2 if m == "cpu" else 0) for i in range(ROUNDS)]
                                      for x in (a, "serial")))
            cells[build, place, t, n, a], cpu[build, place, t, n, a] = rs["wall"], rs["cpu"]
            med = [sorted(got[x][i]["wall"] for i in range(ROUNDS))[ROUNDS // 2] * 1e3 for x in (a, "serial")]
            mib = max(got[a][i]["rss"] for i in range(ROUNDS)) - min(got["serial"][i]["rss"] for i in range(ROUNDS))
            text.append(f"{build:7} {place:6} {t:2} {n:13} {a:12} " + "  ".join(
                f"{m} {v[0]:.3f} [{v[1]:.3f}, {v[2]:.3f}]" for m, v in rs.items())
                + f"  {med[0]:.1f} vs {med[1]:.1f} ms, at most {mib / 1024:+.0f} MiB")
    lines, v = verdict(cells, cpu, held)
    text += [*lines, "VERDICT " + v]
    (out / "summary.txt").write_text("\n".join(text) + "\n")
    (out / "outcome.txt").write_text(text[-1] + "\n")
    print("\n".join(text))


if __name__ == "__main__":
    if sys.argv[1] == "run":
        run(Path(sys.argv[2]), Path(sys.argv[3]), {"default": sys.argv[4], "jcc32": sys.argv[5]})
    else:
        score(Path(sys.argv[2]))
