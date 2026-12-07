"""Score the A6a V2 i9 transfer confirmation by ADOPTION.md's frozen C6 rule.

    python3 research/composition-probes/a6a-v2-transfer/adopt.py WIKI.tar.gz TEXT.tar.gz RUNS.tar.gz PATTERN.tar.gz
    python3 research/composition-probes/a6a-v2-transfer/adopt.py --samples SAMPLES.jsonl

Each final bundle (bench-a6a-v2-adopt-i9, -text, -runs, -pattern) is checked by
bench/cooperative.py `verify_bundle` and bench/coop_measure.py `verify_grid` before scoring, and
must be the plan its position names. Ratios are wall, CPU and peak RSS of `cand` over `base`,
paired by global round within (corpus, threads), summarised by bench/coop_decoder.py `geo_ci`.
`--samples` scores raw `ab run` records (a rehearsal; never evidence).
"""

from __future__ import annotations

import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))

import score  # noqa: E402

ROOT = Path(__file__).resolve().parents[3]
sys.path.insert(0, str(ROOT / "frontier" / "tools"))

PANELS = (
    "bench-a6a-v2-adopt-i9",
    "bench-a6a-v2-adopt-i9-text",
    "bench-a6a-v2-adopt-i9-runs",
    "bench-a6a-v2-adopt-i9-pattern",
)
PRIMARY = ("wikidata", "text")
GUARDS = ("runs", "pattern")
HASHES = {
    "wikidata": "a8830caee5c511a6",
    "text": "fc777964fd9417b8",
    "runs": "2327458fba6bc7db",
    "pattern": "ef99ff17b498f7af",
}
RSS_LIMIT = 1.10  # PERFORMANCE-POLICY section 2 rule 4 (point estimate)
SECONDARY_FREE = 1.05  # section 2 rule 3: accepted and listed
SECONDARY_TRADE = 1.10  # up to here only with a primary gain at that count at least twice the loss


def load(tarball, recipe):
    """A final bundle's verified samples, refusing a bundle of another plan."""
    import json
    import tarfile

    with tarfile.open(tarball, mode="r:gz") as tf:
        for m in tf.getmembers():
            if m.name.endswith("/plan.json") and m.name.count("/") == 1:
                plan = json.load(tf.extractfile(m))
                break
        else:
            raise SystemExit(f"{tarball}: no plan.json")
    import experiment_lifecycle

    committed = json.loads((ROOT / "bench" / "cooperative" / f"{recipe}.json").read_text())
    if experiment_lifecycle.registration_digest(plan) != experiment_lifecycle.registration_digest(
        committed
    ) or plan.get("roles") != committed.get("roles"):
        raise SystemExit(f"{tarball} is not the registered {recipe} plan")
    return score.load_bundle(tarball)


def cells(samples):
    """Intervals per (corpus, threads)."""
    by = {}
    for s in samples:
        if s.get("err"):
            raise SystemExit(f"run error in round {s['round']}: {s['err']}")
        c = score.stem(s["file"])
        if HASHES.get(c) and s["hash"] != HASHES[c]:
            raise SystemExit(f"{c} hash {s['hash']} != {HASHES[c]}")
        by.setdefault((c, s["threads"]), {}).setdefault(score.arm_name(s["arm"]), {})[
            s["round"]
        ] = s
    out = {}
    for key, arms in sorted(by.items()):
        g = score.coop_decoder.geo_ci
        w = g(score.ratios(arms, "cand", "base", "wall"))
        aa = g(score.ratios(arms, "mibz2", "cand", "wall"))
        out[key] = {
            "n": len(score.ratios(arms, "cand", "base", "wall")),
            "wall": w,
            "cpu": g(score.ratios(arms, "cand", "base", "cpu")),
            "rss": g(score.ratios(arms, "cand", "base", "rss_kb")),
            "aa": aa,
            "readable": not (aa[1] > 1 + score.AA_BAND or aa[2] < 1 - score.AA_BAND),
        }
    return out


def verdict(cs):
    """ADOPTION.md's frozen rule: (verdict, reasons)."""
    reasons = []
    prim = {k: v for k, v in cs.items() if k[0] in PRIMARY}
    readable = {k: v for k, v in prim.items() if v["readable"]}
    loss = [k for k, v in readable.items() if v["wall"][1] > 1.0]
    if loss:
        return "REJECT", [f"primary loss beyond noise at {loss}"]
    hidden = [k for k, v in prim.items() if not v["readable"] and v["wall"][1] > 1.0]
    if hidden:
        return "INCONCLUSIVE", [
            f"unreadable primary cell(s) with a wall interval above 1 at {hidden}"
        ]
    for c in PRIMARY:
        n_all = sum(1 for k in prim if k[0] == c)
        n_ok = sum(1 for k in readable if k[0] == c)
        if n_all == 0 or 2 * n_ok < n_all:
            return "INCONCLUSIVE", [f"{c}: {n_ok} of {n_all} cells readable"]
    gain = [k for k, v in readable.items() if v["wall"][2] < 1.0]
    if not gain:
        return "NOT-ESTABLISHED", ["no primary wall gain beyond noise"]
    over = [k for k, v in cs.items() if v["rss"][0] > RSS_LIMIT]
    if over:
        return "WEIGH", [
            f"peak RSS above {RSS_LIMIT} at {over}: not accepted by rule; "
            "the integrating author weighs it (section 2 rule 4)"
        ]
    big = [k for k, v in cs.items() if k[0] in GUARDS and v["wall"][0] > SECONDARY_TRADE]
    if big:
        return "OWNER", [f"secondary loss above 10% at {big}"]
    for k, v in cs.items():
        if k[0] not in GUARDS:
            continue
        loss_pt = v["wall"][0]
        if loss_pt <= SECONDARY_FREE:
            if loss_pt > 1.0:
                reasons.append(f"listed secondary loss {k}: {loss_pt:.4f}")
            continue
        if loss_pt > SECONDARY_TRADE:
            return "OWNER", [f"secondary loss above 10% at {k}: {loss_pt:.4f}"]
        t = k[1]
        best = min(
            (p["wall"][0] for pk, p in readable.items() if pk[1] == t and p["wall"][2] < 1.0),
            default=None,
        )
        if best is None or (1 - best) < 2 * (loss_pt - 1):
            return "DEFER", [
                f"secondary loss {k} {loss_pt:.4f} without a primary gain twice it at {t}T"
            ]
        reasons.append(f"traded secondary loss {k}: {loss_pt:.4f} against primary {best:.4f}")
    return "ADOPT", [f"primary gain at {gain}"] + reasons


def main(argv):
    """Score the four final bundles (or rehearsal samples) and print the table and verdict."""
    if len(argv) == 2 and argv[0] == "--samples":
        samples = score.load_samples(argv[1])
    elif len(argv) == 4:
        samples = [s for b, r in zip(argv, PANELS) for s in load(b, r)]
    else:
        raise SystemExit(__doc__)
    cs = cells(samples)
    print("| corpus | T | n | wall cand/base | CPU | peak RSS | A/A mibz2/cand |")
    print("|---|---|---|---|---|---|---|")
    for (c, t), v in cs.items():
        f = score.fmt
        flag = "" if v["readable"] else " (!)"
        print(
            f"| {c} | {t} | {v['n']} | {f(v['wall'])} | {f(v['cpu'])} | {f(v['rss'])} | {f(v['aa'])}{flag} |"
        )
    v, why = verdict(cs)
    print(f"\nverdict: {v}")
    for r in why:
        print(f"- {r}")


if __name__ == "__main__":
    main(sys.argv[1:])
