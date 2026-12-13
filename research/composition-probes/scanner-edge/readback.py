"""Check both controlled cells in the standing C5 pair. Require the original printed summary."""

from collections import Counter
import hashlib
import json
from math import isclose
from pathlib import Path
import runpy
from statistics import mean, median
import sys

END = "cc9e9a9817d6ba4f26a9e2b1df105acff6182a8b"
INNER = "97c58e60f937e3482dc850f24a7a1c2a7d9f3674"
PREV = Path(__file__).resolve().parents[1] / "scanner-local-finish" / "readback.py"
assert hashlib.sha256(PREV.read_bytes()).hexdigest() == "8c572d0b7a430d5b5d84a931e0fd8a1d2b7974c76d1a85d077bf64906560f489"
instrument = runpy.run_path(str(PREV))


def route(env, rows):
    assert env["core_cpus"] == [f"{i},{i+10}" for i in range(10)]
    for r in rows:
        t = r["threads"]
        if t not in (8, 10) or r["arm"] == "lbzip2":
            continue
        s = r["held_spinner"]
        assert s["cpu"] == 19 and s["auto"] and s["owner"] == "run" and s["cpu_s"] > 0
        assert s["overlap"] == (t == 10)
        assert r["cpus"] == s["decoder_cpus"] == ",".join(map(str, range(t)))
        roles = set(r["observed_threads"].split())
        workers = {x for x in roles if x.startswith("mibz2-") and x[-1].isdigit()}
        assert workers == {f"mibz2-{i}" for i in range(7 if t == 10 else 6)}
        assert {"mibz2-read", "mibz2-scan"} <= roles


def interval(text):
    return tuple(map(float, text.split("[")[1].rstrip("]").split(",")))


def verdict(text):
    lo, hi = interval(text)
    if lo > 1.050:
        return "supports a material endpoint cost"
    if hi < 1.050:
        return "rejects that much endpoint cost here"
    return "unresolved"


def describe(inner, end, positions):
    # Do not convert samples to service or drop any slow child.
    for arm, batch in (("Inner", inner), ("End", end)):
        ticks = []
        for r in batch:
            parts = dict(field.split("=") for field in r["thread_cpu"].split())
            ticks.append(round(100 * float(parts["mibz2-scan"])) if "mibz2-scan" in parts else -1)
        print(arm, "ticks (-1 missing)", sorted(Counter(ticks).items()),
              ">=4", sum(x >= 4 for x in ticks),
              "median concurrency", round(median(r["cpu"] / r["wall"] for r in batch), 3))
        print("  wall ms", *(round(r["wall"] * 1000, 2) for r in batch))
        print("  CPU ms", *(round(r["cpu"] * 1000, 2) for r in batch))
        print("  scan", *ticks)
    work, residual, total = [], [], []
    for e, i in zip(end, inner):
        ec, ic = e["cpu"], i["cpu"]
        eu, iu = ec / e["wall"], ic / i["wall"]
        work.append((ec - ic) * (1 / eu + 1 / iu) / 2)
        residual.append((ec + ic) * (1 / eu - 1 / iu) / 2)
        total.append(e["wall"] - i["wall"])
        assert isclose(total[-1], work[-1] + residual[-1], abs_tol=1e-12)
    print("First in each pair", positions, "End slower", sum(x > 0 for x in total))
    print("End minus Inner, mean ms (wall, work, concurrency terms)",
          *(round(1000 * mean(col), 3) for col in (total, work, residual)))


def read(root, ab):
    summary, rows, other = instrument["validate"](root, ab, INNER, END)
    route(json.loads((root / "env.json").read_text()), rows)
    print("T median ms wall, CPU, max RSS KiB (Inner then End)  End / Inner paired wall and CPU")
    for t in instrument["WIDTHS"]:
        section = summary.split(f"### wikidata, {t} thread")[1].split("###")[0]
        line, = [s for s in section.splitlines() if s.startswith("| " + other)]
        wall, cpu = (s.strip() for s in line.split("|")[8:10])
        print(t, end=" ")
        batches = []
        for arm in ("mibz2", other):
            batch = sorted([r for r in rows if (r["threads"], r["arm"]) == (t, arm)], key=lambda r: r["round"])
            batches.append(batch)
            for k in ("wall", "cpu"):
                print(f"{1000 * median(r[k] for r in batch):.2f}", end=" ")
            print(max(r["rss_kb"] for r in batch), end="  ")
        print(wall, cpu)
        if t in (8, 10):
            positions = "".join("E" if rows.index(e) < rows.index(i) else "I" for i, e in zip(*batches))
            describe(*batches, positions)
        if t == 8:
            lo, hi = interval(wall)
            print("Control interval inside band", lo >= 0.950 and hi <= 1.050)
        if t == 10:
            print("Primary", verdict(wall))


if __name__ == "__main__":
    assert __debug__
    read(Path(sys.argv[1]), sys.argv[2])
