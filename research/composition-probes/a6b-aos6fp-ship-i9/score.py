"""Score a final cooperative bundle of bench-a6b-aos6fp-ship-i9[-text] by the README's frozen rule.

    python3 research/composition-probes/a6b-aos6fp-ship-i9/score.py BUNDLE.tar.gz [BUNDLE.tar.gz]
    python3 research/composition-probes/a6b-aos6fp-ship-i9/score.py --variant V1_BUNDLE.tar.gz
    python3 research/composition-probes/a6b-aos6fp-ship-i9/score.py --v2 V2_BUNDLE.tar.gz

The first bundle is the Wikidata plan's final bundle; the optional second is the text guard's.
Each bundle is checked by bench/cooperative.py `verify_bundle`, then its batch records by
bench/coop_measure.py `verify_grid`, before anything is scored. Ratios are paired by global
round within (threads), walls of X over `ship-open`, summarised by bench/coop_decoder.py
`geo_ci`. Below 1 means X is faster.
"""

from __future__ import annotations

import json
import statistics
import sys
import tarfile
import tempfile
from pathlib import Path

ROOT = Path(__file__).resolve().parents[3]
sys.path.insert(0, str(ROOT / "bench"))

import coop_decoder  # noqa: E402
import coop_measure  # noqa: E402
import cooperative  # noqa: E402

BASE = "ship-open"


def arm_name(arm):
    """The arm's name without its executable."""
    return arm.split("@", 1)[0]


def load(tarball):
    """A final bundle's plan, batch records and verified samples."""
    cooperative.verify_bundle(tarball)
    with tempfile.TemporaryDirectory() as tmp:
        with tarfile.open(tarball, mode="r:gz") as tf:
            tf.extractall(tmp, filter="data")
        root = next(p for p in Path(tmp).iterdir() if p.is_dir())
        plan = json.loads((root / "plan.json").read_text())
        recs = [
            json.loads(p.read_text()) for p in sorted(root.glob("batch-[0-9][0-9][0-9][0-9].json"))
        ]
    samples = coop_measure.verify_grid(plan, recs)
    return plan, recs, samples


def cells(samples):
    """Samples by threads, arm and round."""
    out = {}
    for s in samples:
        out.setdefault(s["threads"], {}).setdefault(arm_name(s["arm"]), {})[s["round"]] = s
    return out


def ratio(by_arm, a, b, key="wall"):
    """Paired ratios of `a` over `b` by round, as geo_ci's mean and interval."""
    rounds = sorted(set(by_arm.get(a, {})) & set(by_arm.get(b, {})))
    rs = [by_arm[a][r][key] / by_arm[b][r][key] for r in rounds]
    if not rs:
        return None
    gm, lo, hi = coop_decoder.geo_ci(rs)
    return {"gm": gm, "lo": lo, "hi": hi, "n": len(rs), "below1": sum(x < 1 for x in rs)}


def med(by_arm, arm, key):
    """The median of `key` over an arm's runs."""
    return statistics.median(s[key] for s in by_arm[arm].values())


def fmt(r):
    """A ratio summary as text."""
    if r is None:
        return "n/a"
    return f"{r['gm']:.4f} [{r['lo']:.4f}, {r['hi']:.4f}] {r['below1']}/{r['n']}<1"


def table(name, c):
    """Print a corpus's table; return its ratios by thread count."""
    print(f"\n## {name}\n")
    print(
        "| T | aa/ship | narrow/ship | aos6fp/ship | aos6fp/narrow | mibz2/ship | median wall ms ship, aos6fp | median RSS MiB ship, aos6fp | rss aos6fp/ship |"
    )
    print("|---|---|---|---|---|---|---|---|---|")
    res = {}
    for t in sorted(c):
        a = c[t]
        row = {
            "aa": ratio(a, "ship-open-aa", BASE),
            "narrow": ratio(a, "opt-narrow", BASE),
            "cand": ratio(a, "opt-aos6fp", BASE),
            "matched": ratio(a, "opt-aos6fp", "opt-narrow"),
            "xexe": ratio(a, "mibz2", BASE) if "mibz2" in a else None,
            "rss": med(a, "opt-aos6fp", "rss_kb") / med(a, BASE, "rss_kb"),
        }
        res[t] = row
        print(
            f"| {t} | {fmt(row['aa'])} | {fmt(row['narrow'])} | {fmt(row['cand'])} | {fmt(row['matched'])} | {fmt(row['xexe'])} "
            f"| {1e3 * med(a, BASE, 'wall'):.1f}, {1e3 * med(a, 'opt-aos6fp', 'wall'):.1f} "
            f"| {med(a, BASE, 'rss_kb') / 1024:.1f}, {med(a, 'opt-aos6fp', 'rss_kb') / 1024:.1f} | {row['rss']:.4f} |"
        )
    return res


def verdict(wiki, text):
    """The README's frozen rule."""
    shipped = [t for t in (4, 10, 20) if t in wiki]
    valid = [
        t
        for t in shipped
        if wiki[t]["aa"]["lo"] <= 1 <= wiki[t]["aa"]["hi"] and abs(wiki[t]["aa"]["gm"] - 1) <= 0.015
    ]
    print(f"\nA/A-valid shipped-shaped Wikidata cells: {valid} of {shipped}")
    if len(valid) < 2:
        return "VOID"
    regress = [("wikidata", t) for t in valid if wiki[t]["cand"]["lo"] > 1]
    regress += [("text", t) for t in (text or {}) if text[t]["cand"]["lo"] > 1]
    if regress:
        print(f"regressing cells: {regress}")
        return "REGRESSES"
    wins = [t for t in valid if wiki[t]["cand"]["hi"] < 1]
    rss_ok = all(wiki[t]["rss"] <= 1.05 for t in (10, 20) if t in wiki)
    text_ok = text is not None and all(text[t]["cand"]["gm"] <= 1.03 for t in text)
    print(f"wins (CI high < 1) at {wins}; RSS ok {rss_ok}; text guard ok {text_ok}")
    if len(wins) >= 2 and rss_ok and text_ok:
        return "TRANSFERS"
    return "INCONCLUSIVE"


def variant(c):
    """The variant's frozen rule (README record): 10 threads read, 1-thread endpoints ranked."""
    print("\n## Variant (bench-a6b-aos6fp-ship-i9-v1)\n")
    for t in sorted(c):
        a = c[t]
        for x in ("opt-aos6fp", "opt-aos6fp-lpair", "opt-aos6fp-allpair"):
            print(
                f"T={t} {x}: /ship {fmt(ratio(a, x, BASE))}  /narrow {fmt(ratio(a, x, 'opt-narrow'))}  /aos6fp {fmt(ratio(a, x, 'opt-aos6fp'))}  rss/ship {med(a, x, 'rss_kb') / med(a, BASE, 'rss_kb'):.4f}"
            )
        print(
            f"T={t} A/A {fmt(ratio(a, 'ship-open-aa', BASE))}; narrow/ship {fmt(ratio(a, 'opt-narrow', BASE))}; mibz2/ship {fmt(ratio(a, 'mibz2', BASE))}"
        )
    a = c[10]
    aa, cand = ratio(a, "ship-open-aa", BASE), ratio(a, "opt-aos6fp", BASE)
    if not (aa["lo"] <= 1 <= aa["hi"] and abs(aa["gm"] - 1) <= 0.015):
        reading = "INVALID (A/A)"
    elif cand["hi"] < 1:
        reading = "SHIPPED-SHAPE GAIN CONFIRMED at 10 threads"
    elif cand["lo"] > 1:
        reading = "REGRESSES"
    else:
        reading = f"NO SHIPPED-SHAPE GAIN RESOLVED (bound {fmt(cand)})"
    print(f"\nVARIANT 10-thread reading (frozen rule): {reading}")
    a = c[1]
    for x in ("opt-aos6fp-lpair", "opt-aos6fp-allpair"):
        r = ratio(a, x, "opt-aos6fp")
        print(f"1-thread {x} beats opt-aos6fp: {r['hi'] < 1} ({fmt(r)})")


def variant2(c):
    """The v2 rule (README record): LPAIR against shipped at 10 and 20 threads."""
    print("\n## v2 (bench-a6b-aos6fp-ship-i9-v2)\n")
    readings = []
    for t in sorted(c):
        a = c[t]
        aa = ratio(a, "ship-open-aa", BASE)
        lp = ratio(a, "opt-aos6fp-lpair", BASE)
        valid = aa["lo"] <= 1 <= aa["hi"] and abs(aa["gm"] - 1) <= 0.015
        print(
            f"T={t} A/A {fmt(aa)} valid={valid}; lpair/ship {fmt(lp)}; aos6fp/ship"
            f" {fmt(ratio(a, 'opt-aos6fp', BASE))}; lpair/aos6fp"
            f" {fmt(ratio(a, 'opt-aos6fp-lpair', 'opt-aos6fp'))};"
            f" rss lpair/ship {med(a, 'opt-aos6fp-lpair', 'rss_kb') / med(a, BASE, 'rss_kb'):.4f}"
        )
        readings.append((t, valid, lp))
    vals = [(t, lp) for t, v, lp in readings if v]
    if any(lp["lo"] > 1 for _, lp in vals):
        r = "REGRESSES"
    elif len(vals) == len(readings) and all(lp["hi"] < 1 for _, lp in vals):
        r = "LPAIR SHIPPED-SHAPE GAIN CONFIRMED"
    else:
        r = "NOT CONFIRMED"
    print(f"\nV2 READING (frozen rule): {r}")


def main():
    """Score the bundles named on the command line."""
    if sys.argv[1] == "--v2":
        _, recs, samples = load(sys.argv[2])
        print(f"v2: {len(recs)} batches, {len(samples)} runs, hash {samples[0]['hash']}")
        variant2(cells(samples))
        return
    if sys.argv[1] == "--variant":
        _, recs, samples = load(sys.argv[2])
        print(
            f"variant: {len(recs)} batches, {len(samples)} runs, effort {sum(r.get('effort_seconds', 0) for r in recs):.1f} s, hash {samples[0]['hash']}"
        )
        variant(cells(samples))
        return
    plan, recs, samples = load(sys.argv[1])
    print(
        f"wikidata: {len(recs)} batches, {len(samples)} runs, effort {sum(r.get('effort_seconds', 0) for r in recs):.1f} s, hash {samples[0]['hash']}"
    )
    wiki = table("Wikidata", cells(samples))
    text = None
    if len(sys.argv) > 2:
        _, trecs, tsamples = load(sys.argv[2])
        print(f"\ntext: {len(trecs)} batches, {len(tsamples)} runs, hash {tsamples[0]['hash']}")
        text = table("text", cells(tsamples))
    print(f"\nVERDICT (frozen rule): {verdict(wiki, text)}")


if __name__ == "__main__":
    main()
