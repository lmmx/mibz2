#!/usr/bin/env python3
"""Reproduce the registered exact witness and audit archived cost ledgers."""

import csv
import hashlib
import importlib.util
import re
from pathlib import Path

ROOT = Path(__file__).resolve().parents[3]
PRODUCT = ROOT / "research/permutation-product-probes/return-bands-multi-interval"
CONSTRUCTOR = ROOT / "research/permutation-constructor-probes/band-bipartite-f1a"


def checked(path, digest):
    """Verify a primary source's full digest before reading its contents."""
    data = path.read_bytes()
    assert hashlib.sha256(data).hexdigest() == digest, path
    return data.decode()


def witness():
    """Reproduce the failed origin hypothesis and the corrected exact family."""
    path = PRODUCT / "check_finite.py"
    checked(path, "9aa7d8dd7b07a3feedfcc8cbdbb8672ded2d72c78c3ed83d43f5eb67a0e4ce42")
    spec = importlib.util.spec_from_file_location("interval_checker", path)
    mod = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(mod)
    # Preserve the first registered hypothesis's failure: the canonical
    # necklace name is not the rotated source with the receipt's orig_ptr.
    _, first, fl, _, orig = mod.build_bwt((0, 0, 0, 1, 0, 0, 1))
    mask = [c == 1 or i == orig for i, c in enumerate(first)]
    initial = mod.return_words_stats(first, fl, mask, orig)
    assert orig == 0 and initial[:2] == (6, 6)
    print("Original unrotated hypothesis: FAIL at q=2; orig_ptr=0, U1=dict=6.")
    for q in range(2, 129):
        word = (1,) + (0,) * q
        source = (0, 1) + (0,) * q + (1,) + (0,) * q
        assert mod.is_primitive(source)
        _, first, fl, _, orig = mod.build_bwt(source)
        assert orig == 2 * q
        intervals = mod.kgram_intervals(first, fl, max_k=2)
        mask = [False] * len(source)
        mask[orig] = True
        lo, hi = intervals[(1,)]
        mask[lo:hi] = [True] * (hi - lo)
        before = mod.return_words_stats(first, fl, mask, orig)
        assert before[:2] == (0, q + 1)
        assert before[4] == [(0,), word, word]
        assert sum(mask) == 3
        lo, hi = intervals[(0, 1)]
        mask[lo:hi] = [True] * (hi - lo)
        after = mod.return_words_stats(first, fl, mask, orig)
        assert sum(mask) == 4
        assert after[:2] == (2 * q + 1, 2 * q + 1)
        assert after[4] == [(0,), word[:-1], (0,), word]
    print("Exact family: q=2..128, 127/127 pass; one new anchor, U1=0 -> n-2.")


def constructor():
    """Calculate observed extrema and conditional phase-median differences."""
    text = checked(
        CONSTRUCTOR / "data/heldout_v6_baseline.txt",
        "2a38f3eec49a9892c4137deff0d27a2ea4a3a314e2bac171cf2a838e98aae3b3",
    )
    cold = text.split("[COLD]", 1)[1].split("=== GUARD", 1)[0]
    summary, phases = cold.split("--- Phase breakdown", 1)
    rows = {}
    for line in summary.splitlines():
        match = re.match(
            r"^(\S+)\s+([\d.]+)\s+([\d.]+)\s+([\d.]+)\s+"
            r"\(\s*([\d.]+)\.\.\s*([\d.]+)\)\s+[+\-\d.]+\s+"
            r"\(\s*([\d.]+)\.\.\s*([\d.]+)\)",
            line,
        )
        if match:
            rows[match[1]] = list(map(float, match.groups()[1:]))
    ranks = {}
    for line in phases.splitlines():
        fields = line.split()
        if fields and fields[0].startswith("v6_"):
            ranks[fields[0]] = float(fields[6])
    ctrl = rows["ctrl_fwd"]
    ctrl4 = rows["ctrl_fwd_4lane"]
    print("v6 baseline COLD; extrema are observed, phase subtraction is conditional:")
    for arm in ("v6_B4_lit_only", "v6_B2_compact"):
        row = rows[arm]
        gap = row[5] - ctrl4[4]
        residual = row[0] - ctrl[0] - ranks[arm]
        saving = ctrl[1] - row[1]
        assert gap > 0
        print(
            f"  {arm}: min C - max control4 C+E = {gap:.2f} ms; "
            f"zero-rank added C = {residual:.2f} ms; "
            f"single-lane E saving = {saving:.2f} ms; "
            f"remaining added-C cut needed = {100 * (1 - saving / residual):.1f}%"
        )


def census():
    """Sum exact held-out payload, navigation, and directory charges."""
    text = checked(
        PRODUCT / "data/census.tsv",
        "c91be84c0c93ac2d8178d1424fb96261d94bf22d1f4118c71eb8d3b4d2f02d68",
    )
    rows = list(csv.DictReader(text.splitlines(), delimiter="\t"))
    print("Held-out multi-interval census; exact integer sums, no timings:")
    for family in ("top_3gram", "t3_mix_l32_k16", "t3_mix_l16_k32"):
        selected = [r for r in rows if r["family"] == family and r["held_out"] == "1"]
        assert len(selected) == 116
        sums = {k: sum(int(r[k]) for r in selected) for k in selected[0] if k != "family"}
        bands = 16 * sums["b_bal"]
        payload = sums["dict_bytes"]
        directory = 4 * (sums["distinct_words"] + len(selected))
        print(
            f"  {family}: U1={sums['one_use_dict_bytes']}; "
            f"visits={sums['visits']}; one-use visits={sums['one_use_visits']}; "
            f"bands={bands}; payload={payload}; dir4={directory}; "
            f"total4={bands + payload + directory} bytes"
        )


if __name__ == "__main__":
    witness()
    constructor()
    census()
