"""Replay every investigation lease through the advisory listing and a refusing threshold.

python3 -I docs/notebook/2026-12-07-programme-entry-question-overlap/replay.py
Inputs: leases.json (all hold/<programme>--<slug> leases on origin, read at origin/master
f842fa96a5, 2026-12-07T00:40Z) and CLUSTERS below (labelled by reading the questions).
For each acquisition b, the leases live at b's claimed_at (claimed before, not yet expired)
are what b would have seen. Prints the sweep and writes table.tsv.
"""

import datetime as dt, json, pathlib, sys

HERE = pathlib.Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parents[2] / "frontier" / "tools"))
import frontier as f  # noqa: E402

CLUSTERS = {
    "D01 wavefront (incident 5d70b8)": [
        "permutation-constructor-golf--derived-column-wavefront-constructor",
        "permutation-constructor-golf--wavefront-factored-column-constructor",
    ],
    "D02 lead-4 acquisition by composition (run 20dde1)": [
        "permutation-product-discovery--derived-acquisition-by-composition",
        "permutation-product-discovery--derived-text-composition-acquisition",
    ],
    "D03 depth-one storage (run 20dde1)": [
        "permutation-product-discovery--depth-one-storage-pricing",
        "permutation-product-discovery--depth-one-interval-tree-storage",
    ],
    "D04 dense composition-tree census (run 20dde1)": [
        "permutation-product-discovery--dense-corpora-composition-tree-census",
        "permutation-product-discovery--dense-composition-tree-census",
    ],
    "D05 #2616 ledger row (run aff835)": [
        "decoder-composition--ledger-2616-research-row",
        "decoder-composition--ledger-2616-experimental-row",
        "explore--ledger-2616-experimental-row",
        "decoder-composition--ledger-2616-feature-gated-row",
    ],
    "D06 run-space band squaring": [
        "decoder-composition--move-pointer-band-squaring",
        "decoder-composition--move-band-squaring",
    ],
    "D07 selective contraction + Open fallback": [
        "decoder-composition--selective-open-fallback",
        "decoder-composition--open-selective-contraction",
        "decoder-composition--selective-open-contraction",
        "decoder-composition--open-runskip-selective-hybrid",
    ],
    "D08 induction-band / L_D correspondence": [
        "permutation-product-discovery--induction-band-correspondence",
        "permutation-product-discovery--context-section-band-correspondence",
    ],
    "D09 origPtr transport property test": [
        "decoder-composition--primary-index-transport-property",
        "decoder-composition--derived-origptr-transport",
    ],
    "D10 derived-column move structure": [
        "permutation-product-discovery--derived-move-branchless",
        "permutation-product-discovery--derived-column-move-structure",
    ],
    "D11 backward-LF Open wiring": [
        "decoder-composition--open-lf-seq-wire",
        "decoder-composition--inverse-lf-open-wiring",
    ],
    "D12 L2 SoA endpoint induction": [
        "permutation-constructor-golf--top3gram-multisentinel-induction",
        "permutation-constructor-golf--top3gram-l2-hybrid-induction",
    ],
}
T = dt.datetime.fromisoformat
R = json.loads((HERE / "leases.json").read_text())
dup = {(a, b) for ids in CLUSTERS.values() for a in ids for b in ids if a != b}
f.live = lambda v: True  # liveness is decided below from the replay clock
rows, listed = [], set()
for b in R:
    tb = T(b["claimed_at"])
    seen = {
        a["id"]: (None, a) for a in R if a is not b and T(a["claimed_at"]) < tb < T(a["expires"])
    }
    for score, k, _ in f.question_overlaps(b["id"], b["mechanisms"], b["question"], seen, limit=99):
        listed.add((k, b["id"]))
    for k, (_, a) in seen.items():
        qj = f._jaccard(f._overlap_tokens(a["question"]), f._overlap_tokens(b["question"]))
        rows.append(
            (
                k,
                b["id"],
                int((tb - T(a["claimed_at"])).total_seconds()),
                round(qj, 3),
                (k, b["id"]) in dup,
                (k, b["id"]) in listed,
            )
        )
D = [r for r in rows if r[4]]
N = [r for r in rows if not r[4]]
print(f"{len(R)} leases, {len(rows)} concurrently-live ordered pairs, {len(D)} duplicate pairs")
print(
    "refusing on question Jaccard >= t: t | duplicate pairs refused | clusters | distinct pairs refused"
)
for t in (0.30, 0.40, 0.50, 0.51, 0.52, 0.60):
    c = {
        n
        for n, ids in CLUSTERS.items()
        if any(r[3] >= t and r[0] in ids and r[1] in ids for r in D)
    }
    print(
        f"  {t:.2f} | {sum(r[3] >= t for r in D)}/{len(D)} | {len(c)}/12 | {sum(r[3] >= t for r in N)}"
    )
c = {n for n, ids in CLUSTERS.items() if any(r[5] and r[0] in ids and r[1] in ids for r in D)}
print(
    f"advisory listing: clusters {len(c)}/12, distinct pairs listed {sum(r[5] for r in N)}/{len(N)}, "
    f"listings per acquisition {len(listed) / len(R):.2f}"
)
keep = [r for r in rows if r[4] or r[5] or r[3] >= 0.3]
(HERE / "table.tsv").write_text(
    "earlier\tlater\tdt_s\tquestion_jaccard\tduplicate\tlisted\n"
    + "".join("\t".join(map(str, r)) + "\n" for r in sorted(keep, key=lambda r: -r[3]))
)
