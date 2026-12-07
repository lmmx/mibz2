"""Score the final cooperative bundle of bench-a6a-v2-transfer-i9 by the README's frozen rule.

    python3 research/composition-probes/a6a-v2-transfer/score.py WIKIDATA.tar.gz TEXT.tar.gz
    python3 research/composition-probes/a6a-v2-transfer/score.py --samples SAMPLES.jsonl

The two final bundles are bench-a6a-v2-transfer-i9 (Wikidata) and its -text panel (one corpus per
plan, because verify_grid requires one output hash per grid). Each is checked by bench/cooperative.py `verify_bundle`, then its batch records by
bench/coop_measure.py `verify_grid`, before anything is scored. `--samples` scores raw `ab run`
records (a local rehearsal; never evidence). Ratios are paired by global round within
(corpus, threads): wall, CPU and peak RSS of `cand` over `base`, and the A/A control `mibz2`
(the candidate inside the dispatched `ab`) over `cand` (the same source built by child.sh),
summarised by bench/coop_decoder.py `geo_ci`. Below 1 means the numerator is faster or smaller.
"""

from __future__ import annotations

import json
import sys
import tarfile
import tempfile
from pathlib import Path

ROOT = Path(__file__).resolve().parents[3]
sys.path.insert(0, str(ROOT / "bench"))

import coop_decoder  # noqa: E402

PRIMARY = ("wikidata", "text")
HASHES = {"wikidata": "a8830caee5c511a6", "text": "fc777964fd9417b8"}
AA_BAND = 0.02  # an A/A interval wholly outside [0.98, 1.02] marks its cell inconclusive
RSS_REPORT = 1.10  # PERFORMANCE-POLICY section 2 rule 4: peak RSS growth reported above this


def arm_name(arm):
    """The arm's name without its executable."""
    return arm.split("@", 1)[0]


def stem(path):
    """A corpus's stem, as ab records it."""
    return Path(path).name.split(".", 1)[0]


def load_bundle(tarball):
    """A final bundle's verified samples."""
    import coop_measure
    import cooperative

    cooperative.verify_bundle(tarball)
    with tempfile.TemporaryDirectory() as tmp:
        with tarfile.open(tarball, mode="r:gz") as tf:
            tf.extractall(tmp, filter="data")
        root = next(p for p in Path(tmp).iterdir() if p.is_dir())
        plan = json.loads((root / "plan.json").read_text())
        recs = [
            json.loads(p.read_text()) for p in sorted(root.glob("batch-[0-9][0-9][0-9][0-9].json"))
        ]
    return coop_measure.verify_grid(plan, recs)


def load_samples(path):
    """Raw `ab run` records as samples (rehearsal only)."""
    out = []
    for line in Path(path).read_text().splitlines():
        if line.strip():
            r = json.loads(line)
            out.append({**r, "file": r["corpus"]})
    return out


def ratios(cells, num, den, key):
    """Paired num/den ratios of `key` over the rounds both arms ran."""
    a, b = cells.get(num, {}), cells.get(den, {})
    return [a[r][key] / b[r][key] for r in sorted(a) if r in b and b[r][key] > 0]


def score(samples):
    """Per-cell intervals and the frozen verdict."""
    by = {}
    for s in samples:
        if s.get("err"):
            raise SystemExit(f"run error in round {s['round']}: {s['err']}")
        c = stem(s["file"])
        want = HASHES.get(c)
        if want and s["hash"] != want:
            raise SystemExit(f"{c} hash {s['hash']} != {want}")
        by.setdefault((c, s["threads"]), {}).setdefault(arm_name(s["arm"]), {})[s["round"]] = s
    rows, harm, gain, inconclusive, readable, rss_high = [], [], [], [], [], []
    for (c, t), cells in sorted(by.items()):
        w = coop_decoder.geo_ci(ratios(cells, "cand", "base", "wall"))
        cpu = coop_decoder.geo_ci(ratios(cells, "cand", "base", "cpu"))
        rss = coop_decoder.geo_ci(ratios(cells, "cand", "base", "rss_kb"))
        aa = coop_decoder.geo_ci(ratios(cells, "mibz2", "cand", "wall"))
        n = len(ratios(cells, "cand", "base", "wall"))
        bad_aa = aa[1] > 1 + AA_BAND or aa[2] < 1 - AA_BAND
        rows.append((c, t, n, w, cpu, rss, aa, bad_aa))
        if c not in PRIMARY:
            continue
        if rss[0] > RSS_REPORT:
            rss_high.append((c, t))
        if bad_aa:
            inconclusive.append((c, t))
            continue
        readable.append((c, t))
        if w[1] > 1.0:
            harm.append((c, t))
        elif w[2] < 1.0:
            gain.append((c, t))
    corpora = {c for c, _ in readable}
    if harm:
        verdict = "HARM"
    elif not all(c in corpora for c in PRIMARY):
        verdict = "INCONCLUSIVE"
    elif gain and any(c == "wikidata" for c, _ in gain):
        verdict = "GAIN"
    else:
        verdict = "NEUTRAL"
    return rows, verdict, harm, gain, inconclusive, rss_high


def fmt(ci):
    """An interval as `mean [low, high]`."""
    return f"{ci[0]:.4f} [{ci[1]:.4f}, {ci[2]:.4f}]"


def main(argv):
    """Score a bundle (or rehearsal samples) and print the table and verdict."""
    if len(argv) == 2 and argv[0] == "--samples":
        samples = load_samples(argv[1])
    elif len(argv) == 2:
        samples = load_bundle(argv[0]) + load_bundle(argv[1])
    else:
        raise SystemExit(__doc__)
    rows, verdict, harm, gain, inconclusive, rss_high = score(samples)
    print(
        "| corpus | T | n | wall cand/base | CPU cand/base | peak RSS cand/base | A/A mibz2/cand |"
    )
    print("|---|---|---|---|---|---|---|")
    for c, t, n, w, cpu, rss, aa, bad in rows:
        print(
            f"| {c} | {t} | {n} | {fmt(w)} | {fmt(cpu)} | {fmt(rss)} | {fmt(aa)}{' (!)' if bad else ''} |"
        )
    print()
    print(f"verdict: {verdict}")
    print(
        f"harm cells: {harm or 'none'}; gain cells: {gain or 'none'}; inconclusive: {inconclusive or 'none'}; "
        f"peak RSS above {RSS_REPORT}: {rss_high or 'none'}"
    )


if __name__ == "__main__":
    main(sys.argv[1:])
