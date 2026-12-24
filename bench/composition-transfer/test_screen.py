"""Tests for bench/composition-transfer/screen.py's frozen statistics and verdict rule."""

import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))

import screen as s  # noqa: E402


def ci(median, lo, hi):
    return {"median": median, "lo": lo, "hi": hi, "wins": 0, "n": 10}


def test_classify():
    assert s.classify(ci(1.05, 1.01, 1.09), True) == "HARM"
    assert s.classify(ci(1.015, 1.005, 1.03), True) == "NEUTRAL"  # credible but under 2%
    assert s.classify(ci(0.9, 0.85, 0.95), True) == "WIN"
    assert s.classify(ci(0.99, 0.97, 1.01), True) == "NEUTRAL"
    assert s.classify(ci(0.5, 0.4, 0.6), False) == "INVALID"


def test_paired_ratio_ci_is_deterministic_and_bracketing():
    base = [100.0 + i for i in range(10)]
    cand = [b * 0.9 for b in base]
    a = s.paired_ratio_ci(cand, base, 7)
    b = s.paired_ratio_ci(cand, base, 7)
    assert a == b
    assert abs(a["median"] - 0.9) < 1e-12 and a["lo"] <= 0.9 <= a["hi"] and a["wins"] == 10


def test_iqr_ratio():
    assert s.iqr_ratio([1.0, 1.0, 1.0, 1.0]) == 0.0
    assert s.iqr_ratio([1.0, 2.0]) == 0.0
    assert abs(s.iqr_ratio([90, 95, 100, 100, 100, 105, 110, 120]) - 0.10) < 1e-12


def cells(comp, cls):
    out = {}
    for name, t in s.DECIDING[comp]:
        out[(name, "wikidata", t)] = cls
    return out


def test_verdicts():
    assert s.verdict("2391", cells("2391", "WIN"), False) == "TRANSFERS"
    assert s.verdict("2391", cells("2391", "WIN"), True) == "VOID"
    c = cells("2392", "WIN")
    c[("2392-composition", "text", 12)] = "HARM"
    assert s.verdict("2392", c, False) == "REGRESSES"
    c = cells("2392", "WIN")
    c[("2392-vs-ship", "wikidata", 8)] = "HARM"  # secondary: not deciding
    c[("2392-composition", "records", 8)] = "HARM"  # guard: scoped only
    assert s.verdict("2392", c, False) == "TRANSFERS"
    c = cells("2391", "WIN")
    c[("2391-composition", "wikidata", 10)] = "INVALID"
    assert s.verdict("2391", c, False) == "INCONCLUSIVE"
    c = cells("2391", "WIN")
    c[("2391-kernel", "wikidata", 1)] = "NEUTRAL"
    assert s.verdict("2391", c, False) == "NO-TRANSFER"
    assert s.verdict("2391", {}, False) == "INCONCLUSIVE"


def test_analyse_end_to_end():
    rows = []
    for t in (1, 8, 10):
        for r in range(10):
            jitter = 1 + 0.001 * r
            for arm in s.arms_for(t):
                w = 100.0
                if arm in ("da:bar:V2_a32_k12_dual2inl", "da:ov:V2_a32_k12_dual2inl"):
                    w = 90.0
                if arm in ("dm:par:V1_lf_dmtf_backra", "dm:par:V4_lf_dmtf_co_k12_s32"):
                    w = 110.0
                rows.append(
                    {
                        "corpus": "wikidata",
                        "arm": arm,
                        "t": t,
                        "round": r,
                        "wall_ns": int(w * jitter * 1e6),
                    }
                )
    res = s.analyse(rows, {})
    assert res["verdicts"] == {"2391": "TRANSFERS", "2392": "REGRESSES"}


def test_every_contrast_arm_is_registered():
    for name, comp, cand, base, ts, _ in s.CONTRASTS:
        for t in ts:
            assert cand in s.arms_for(t) and base in s.arms_for(t), (name, t)


def test_reference_handles_multistream(tmp_path):
    import bz2
    import hashlib

    data = b"abc" * 1000
    p = tmp_path / "x.bz2"
    p.write_bytes(bz2.compress(data) * 3)
    assert s.reference(p) == (hashlib.sha256(data * 3).hexdigest(), 3 * len(data))


def test_crossover_grid_covers_intermediate_counts_and_guards():
    cells = s.crossover_cells()
    for corpus in (*s.PRIMARY, *s.GUARDS):
        for t in range(1, 9):
            for placement in ("pinned", "unpinned"):
                assert any(c[:3] == (corpus, t, placement) for c in cells)
    assert not any(t > 10 and p == "pinned" for _, t, p, _ in cells)


def test_crossover_rejects_missing_duplicate_and_failed_rows():
    rows = [
        {
            "arm": arm,
            "corpus": "text",
            "t": 3,
            "round": r,
            "wall_ns": 100_000_000 if arm == "ship" else 90_000_000,
        }
        for r in range(8)
        for arm in s.crossover_arms(3)
    ]
    assert s.crossover_cell(rows, "text", 3, 8, "ok")["class"] == "FASTER"
    for broken in (rows[:-1], rows + [rows[0]], []):
        assert s.crossover_cell(broken, "text", 3, 8, "ok")["class"] == "INVALID"
    assert s.crossover_cell(rows, "text", 3, 8, "exit 3")["class"] == "INVALID"
    for row in rows:
        if row["arm"] != "ship":
            row["wall_ns"] = 101_000_000
    # The historical transfer screen's 2% harm line cannot hide a primary loss.
    assert s.crossover_cell(rows, "text", 3, 8, "ok")["class"] == "SLOWER"
