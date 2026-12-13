"""Read back the one C5 role transposition (scanner-worker-swap-queue). Frozen before the result.

Uses only the #3152 instrument and topology checks (scanner-edge/readback.py); its 5% verdict
does not apply. NEW Worker is 67aa05c1 (tree identical to ad7679f1, #3162), OLD Issuer b772bec1.
Primary: ab's printed paired OLD / NEW (Issuer / Worker) 95% wall interval at ten requested threads.
"""

from collections import Counter
import json
from pathlib import Path
import runpy
from statistics import median
import sys

NEW = "67aa05c1f6e4bf461c6c4a4939a1e6a8fe346991"
OLD = "b772bec115f1d46c3ad7f6020575ad7b1af7336d"
EDGE = runpy.run_path(str(Path(__file__).resolve().parents[1] / "scanner-edge" / "readback.py"))


def interval(text):
    return tuple(map(float, text.split("[")[1].rstrip("]").split(",")))


def verdict(text):
    lo, hi = interval(text)
    if lo > 1.100:
        return "supports a material role premium"
    if hi < 1.100:
        return "rejects that much role premium here"
    return "unresolved"


def ticks(batch, role):
    out = []
    for r in batch:
        parts = dict(field.split("=") for field in r["thread_cpu"].split())
        out.append(round(100 * float(parts[role])) if role in parts else -1)
    return out


def read(root, ab):
    summary, rows, other = EDGE["instrument"]["validate"](root, ab, NEW, OLD)
    EDGE["route"](json.loads((root / "env.json").read_text()), rows)
    print("T median ms wall, CPU, max RSS KiB (Worker then Issuer)  Issuer / Worker paired wall and CPU")
    for t in EDGE["instrument"]["WIDTHS"]:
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
            worker, issuer = batches
            order = "".join("I" if rows.index(i) < rows.index(w) else "W" for w, i in zip(worker, issuer))
            print("  first in each pair", order, "Issuer slower", sum(i["wall"] > w["wall"] for w, i in zip(worker, issuer)))
            # Samples show activity only; never allocate jobs or service from them.
            for name, batch in (("Worker", worker), ("Issuer", issuer)):
                for role in ("mibz2-scan", "mibz2-0"):
                    tk = ticks(batch, role)
                    print(f"  {name} {role} ticks (-1 missing)", sorted(Counter(tk).items()))
                print(f"  {name} wall ms", *(round(r["wall"] * 1000, 2) for r in batch))
                print(f"  {name} CPU ms", *(round(r["cpu"] * 1000, 2) for r in batch))
        if t == 8:
            lo, hi = interval(wall)
            print("Control interval inside [0.950, 1.050]", lo >= 0.950 and hi <= 1.050)
        if t == 10:
            print("Primary", verdict(wall))


if __name__ == "__main__":
    assert __debug__
    read(Path(sys.argv[1]), sys.argv[2])
