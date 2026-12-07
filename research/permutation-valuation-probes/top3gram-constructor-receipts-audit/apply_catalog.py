#!/usr/bin/env python3
"""Apply this audit's catalogue disposition to frontier/atlas/catalog.json (idempotent).

Sets the two superseded top-3gram-flat-c32-1lane levers to `attempted`, records the current
best online constructor in the target's scope note, and imports one family prior scope per
audited receipt. No price or record is imported: none of these receipts has a matched price.
"""

import json, pathlib

REPO = pathlib.Path(__file__).resolve().parents[3]
CAT = REPO / "frontier/atlas/catalog.json"
C = "frontier/atlas/constructors/"
V = "frontier/atlas/valuations/2026-12-07-top3gram-constructor-audit.md"

LEVERS = {
    "narrow-node-inline-dfs": (
        "attempted",
        "Superseded by labelled endpoint induction, which removes the multi-row DFS trie this lever "
        "targeted: v4b/v4d inline 7-byte word handles (arena rules -63.2%), v4c NarrowNode16 rejected "
        "on dev; v5h fused surgical induction C 392.9-443.0 ms = 0.50-0.53x v2 (held-out, 2-vCPU "
        "Haswell VM, recomputed from raw TSVs). See " + V + ".",
    ),
    "fused-bnb-discover-and-pack": (
        "attempted",
        "Done in v4b/v4d (branch-and-bound discovery; guard_runs +2.8% <= +5% PASS) and v5h (fused "
        "Pass-1a, Phase-2 tbl 115.9 -> 3.3 ms). Residual disc ~107 ms in v5h; reusing Open's own "
        "first-pass counts is the receipt's named follow-up. See " + V + ".",
    ),
}

FAMILIES = [
    (
        "top3gram-v3-level-bwt-stop",
        "63b6c2bd14ab87340253ceb1e17da8ba9bf16e77",
        C + "2026-12-02-top3gram-v3-level-bwt.md",
        "SCOPED STOP: level-synchronous affine-piece frontier replacing v2's DFS trie is exact but 1.23-1.30x slower C than v2 on a 2.10 GHz 4-vCPU Xeon dev screen (instruction-bound, 1.304x callgrind instructions). Manifest 15/15 audited.",
    ),
    (
        "top3gram-v4-endpoint-induction",
        "5c76f5ccd86b43d34f704e4122c9546ffe34fc1f",
        C + "2026-12-02-top3gram-v4-endpoint-induction.md",
        "ONLINE RECORD (superseded by v5h): v4d_endpoint_direct7 labelled interval-exchange endpoint induction, 0.66-0.68x v2 C on 3/3 VALID held-out cells (baseline EVICT64 VOID x2), C+E 2.07-2.12x four-lane Open; branch-and-bound discovery fixes guard_runs. Manifest 37/37 and frozen registration digest audited (squash-merged branch commits fetched by SHA).",
    ),
    (
        "top3gram-v5-l2-hybrid-induction",
        "a11a51dbbea50aa0ff04c1cbf1e7f9e0d6ece1aa",
        C + "2026-12-02-top3gram-v5-l2-hybrid-induction.md",
        "v5c_open_pre_l24 (Open-precontracted 4-lane first return) 0.74-0.83x v4d C in 6/6 VALID cells, strict <=0.80x gate 3/6; C+E 1.74-1.89x four-lane Open; 3.29x lower scratch than v4d. Manifest 25/25 and registration audited.",
    ),
    (
        "top3gram-v5h-fused-surgical-induction",
        "ddc4efa5bf8d387736f8e446b5dd83cb6921fcac",
        C + "2026-12-02-top3gram-v5-multisentinel-induction.md",
        "CURRENT BEST ONLINE CONSTRUCTOR on the #2132 Haswell VM cell: v5h_fused_surgical C 392.9/399.3/431.7/443.0 ms (base WARM/EVICT64, native WARM/EVICT64), 0.67-0.74x v4d and 0.50-0.53x v2, zero overlap; C+E 1.56-1.65x four-lane Open (Rule B break-even FAIL); avg peak scratch 2,261.7 KiB/blk (3.5x v2). Recomputed exactly from raw TSVs. Multi-sentinel ILP (v5b-d) and wider handles (v5f) falsified. Remaining: elim ~184 ms, mat ~122 ms, disc ~107 ms.",
    ),
    (
        "top3gram-v5e-open-strip-contracted",
        "6a73ae9697d801135c444e661de3f4f6cc1530ec",
        C + "2026-12-02-top3gram-v5-open-contracted.md",
        "v5e_dir12 open-strip contracted trigram induction 0.73x v4d C on its 1/1 VALID held-out cell (3 cells VOID), C+E 1.62x four-lane Open; separate slower host cell, not comparable in absolute ms. Manifest 15/15 and registration audited.",
    ),
    (
        "anytime-endpoint-induction",
        "3d161497ab2f391f8536cc722e1b841e6644c05c",
        C + "2026-12-02-anytime-endpoint-induction.md",
        "Anytime/selective bucket-width induction: exact at every stop on exhaustive small inputs; cheap Pass-1 stopping rule regret +15.5% vs <=5% bar (FAIL); hybrid L16 cuts visits -22.1% below Open yet runs 1.57-1.68x slower. Manifest 27/27 and registration audited.",
    ),
    (
        "derived-column-rle-constructor-stop",
        "2c6e22304109676de13231a186702eb2cc798a1d",
        C + "2026-12-06-derived-column-rle-constructor.md",
        "STOP: v4d's bands are the derived-column runs; a direct derived_select_rle_u8 constructor does not beat v4d. Manifest 27/27 and registration audited.",
    ),
    (
        "derived-column-wavefront-constructor-stop",
        "b786e265468bc2252730f1bef71c31e23f7d18bb",
        C + "2026-12-06-derived-column-wavefront-constructor.md",
        "i9 STOP: run-space wavefront constructor (no n-entry table, no elimination) for derived_select_rle_u8 plus dictionary is 2.46-3.00x four-lane Open on the i9. Manifest 51/51 and registration audited.",
    ),
]


def main():
    """Rewrite catalog.json with this audit's lever states, scope note and families."""
    cat = json.loads(CAT.read_text())
    t = next(x for x in cat["targets"] if x["id"] == "top-3gram-flat-c32-1lane")
    for l in t["levers"]:
        if l["id"] in LEVERS:
            l["state"], l["note"] = LEVERS[l["id"]]
    tail = (
        " Audit 2026-12-07 (" + V + "): current best online constructor is v5h_fused_surgical, "
        "C 392.9-443.0 ms, C+E 1.56-1.65x four-lane Open on the #2132 Haswell VM cell; no matched price, no record."
    )
    if "Audit 2026-12-07" not in t["scope_note"]:
        t["scope_note"] += tail
    have = {f["id"] for f in cat["families"]}
    for fid, commit, path, note in FAMILIES:
        if fid not in have:
            cat["families"].append(
                {"id": fid, "source": {"commit": commit, "path": path}, "note": note}
            )
    CAT.write_text(json.dumps(cat, indent=2) + "\n")


if __name__ == "__main__":
    main()
