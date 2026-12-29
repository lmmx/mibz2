#!/usr/bin/env python3
"""The rule of bench-wide-symbol-front-i9 (README.md).

`python3 score.py PIN BUNDLE`, or `python3 score.py PIN BUNDLE REPEAT_PIN REPEAT_BUNDLE` once a
PRIMARY LOSS has been repeated. A BUNDLE is the extracted directory of a final bundle and its PIN
the dispatched commit.

wide-whole over base-whole at each (corpus, threads): the geometric mean of the paired rounds'
ratios of `api_s`, the time of the decode_parallel call, with a 95% Student t interval on their
logarithms. `wall`, which adds reading the file and hashing the output, and peak RSS are printed
beside it.
"""

import json
import math
import re
import sys
from pathlib import Path
from statistics import median

ROOT = Path(__file__).resolve().parents[3]
sys.path.insert(0, str(ROOT / "bench"))
import cooperative  # noqa: E402
from coop_decoder import geo_ci  # noqa: E402

RECIPE = ROOT / "bench/cooperative/bench-wide-symbol-front-i9.json"
CAND, REF = "wide-whole", "base-whole"
ROUNDS = 16
THREADS = (4, 10, 20)
GAIN = ("wide-exe", "wide-lib")  # a gain at one thread count or more, a loss at none
PRIMARY = ("wikidata-x4", "wikidata", "text")  # no loss beyond noise
SECONDARY = ("wide-source", "runs", "random", "records")  # PERFORMANCE-POLICY section 2, rule 3
SECONDARY_LIMIT = 1.05
RSS_LIMIT = 1.10  # rule 4: growth above this is reported and weighed
CORPORA = (*GAIN, *PRIMARY, *SECONDARY)


def read(directory, pin):
    """{(corpus, threads): [{arm: sample} of each round]} of one final, complete bundle"""
    plan = json.loads(RECIPE.read_text())
    digest = cooperative.registration_digest(plan)
    if cooperative.registration_digest(json.loads((directory / "plan.json").read_text())) != digest:
        raise ValueError("the bundle's plan is not the registered one")
    identity = json.loads((directory / "identity.json").read_text())
    if not re.fullmatch(r"[0-9a-f]{40}", pin) or identity["pin"] != pin:
        raise ValueError("the bundle is of another pin")
    comp = json.loads((directory / "completeness.json").read_text())
    if not comp["attempt"].startswith(RECIPE.stem + "/") or comp != cooperative.completeness(
        comp["attempt"], digest, plan["batches"] - 1, plan["batches"]
    ):
        raise ValueError("not a final bundle of this recipe")
    cells = {}
    # verify: checksums, identity, budget, the whole grid in order, one output hash a file
    for batch in cooperative.verify(directory, plan, identity):
        if batch["machine"]["files"] != plan["measure"]["files"]:
            raise ValueError("another corpus digest")
        for s in batch["samples"]:
            corpus, arm = Path(s["file"]).stem, s["arm"].split("@", 1)[0]
            for key in ("api_s", "wall", "rss_kb"):
                v = s.get(key)
                if type(v) not in (int, float) or not math.isfinite(v) or v <= 0:
                    raise ValueError(f"{corpus} at {s['threads']}: {key} is {v!r}")
            cells.setdefault((corpus, s["threads"]), {}).setdefault(s["round"], {})[arm] = s
    if set(cells) != {(c, t) for c in CORPORA for t in THREADS}:
        raise ValueError("the grid is not the rule's")
    if any(len(r) != ROUNDS or any(set(p) != {CAND, REF} for p in r.values()) for r in cells.values()):
        raise ValueError(f"not {ROUNDS} pairs in every cell")
    return {k: list(v.values()) for k, v in cells.items()}


def ratio(pairs, key):
    return geo_ci([p[CAND][key] / p[REF][key] for p in pairs])


def loses(pairs):
    return ratio(pairs, "api_s")[1] > 1.0


def misses(cells):
    """(the primary cells that lose, what else misses its line)"""
    primary = [(c, t) for c in PRIMARY for t in THREADS if loses(cells[c, t])]
    other = []
    for c in GAIN:
        other += [f"{c} loses at {t}" for t in THREADS if loses(cells[c, t])]
        if not any(ratio(cells[c, t], "api_s")[2] < 1.0 for t in THREADS):
            other.append(f"{c} gains at no thread count")
    for c in SECONDARY:
        for t in THREADS:
            if loses(cells[c, t]) and ratio(cells[c, t], "api_s")[0] > SECONDARY_LIMIT:
                other.append(f"{c} loses more than 5% at {t}")
    return primary, other


def decide(first, repeat=None):
    """(verdict, reasons) of one run, or of a PRIMARY LOSS and its repeat"""
    primary, other = misses(first)
    named = [f"{c} loses at {t}" for c, t in primary]
    if repeat is None:
        if other:
            return "FAIL", other + named
        return ("PRIMARY LOSS", named) if primary else ("PASS", [])
    if other or not primary:
        raise ValueError("only a PRIMARY LOSS is repeated")
    again, other = misses(repeat)
    for cell in again:
        name = "{} at {}".format(*cell)
        if cell in primary:
            other.append(f"{name} loses in both runs")
        elif loses(first[cell] + repeat[cell]):
            other.append(f"{name} loses in the repeat and over both runs' {2 * ROUNDS} pairs")
    return ("FAIL", other) if other else ("PASS", [])


def show(cells):
    def interval(v):
        return f"{v[0]:.4f} [{v[1]:.4f}, {v[2]:.4f}]"

    for (corpus, t), pairs in sorted(cells.items(), key=lambda kv: (CORPORA.index(kv[0][0]), kv[0][1])):
        api = ratio(pairs, "api_s")
        note = "gain" if api[2] < 1.0 else "loss" if api[1] > 1.0 else "level"
        rss = [median(p[arm]["rss_kb"] for p in pairs) / 1024 for arm in (REF, CAND)]
        grown = "  RSS GREW BY MORE THAN 10%: rule 4" if rss[1] > RSS_LIMIT * rss[0] else ""
        print(
            f"{corpus:12} {t:2} threads: {interval(api)} {note:5}  wall {interval(ratio(pairs, 'wall'))}"
            f"  RSS {rss[0]:.1f} to {rss[1]:.1f} MiB{grown}"
        )


def main(argv):
    if len(argv) not in (2, 4):
        sys.exit(__doc__)
    try:
        if len(argv) == 4 and argv[0] == argv[2]:
            raise ValueError("a repeat has a pin of its own")
        runs = [read(Path(d), pin) for pin, d in zip(argv[::2], argv[1::2])]
        verdict, reasons = decide(*runs)
    except (ValueError, TypeError, OSError, KeyError, ArithmeticError) as exc:
        sys.exit(f"INVALID: {type(exc).__name__}: {exc}")
    for i, cells in enumerate(runs):
        print(("The run", "The repeat")[i])
        show(cells)
    for reason in reasons:
        print("-", reason)
    print(verdict)


if __name__ == "__main__":
    main(sys.argv[1:])
