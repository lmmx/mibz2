"""Re-score a stage-counters-i9 bundle with the TMA single-active-thread slot count.

Usage: python3 -I rescore_smt.py research/explorations/stage-counters-i9 RUN_DIR OUT.md
(writes OUT.md and OUT.md.tsv; the bundle itself is never modified).

Only compute_topdown_l1's sysfs_skl branch changes: SLOTS = 4 * CPU_CLK_UNHALTED.THREAD_ANY.
The kernel's SMT encoding (`any=1`, scale 2) gives 2 * THREAD_ANY, which assumes both SMT
siblings are counted and summed; the harness counts one thread with an idle sibling
(any_ratio.py). Everything else is the frozen scorer.
"""

import sys
from pathlib import Path

sys.path.insert(0, sys.argv[1])
import score  # noqa: E402

frozen_l1 = score.compute_topdown_l1


def corrected_l1(td_mode: str, evs: dict[str, float]) -> dict[str, float | None]:
    """Level 1 fractions with slots = 4 * THREAD_ANY; other modes defer to the frozen scorer."""
    if td_mode != "sysfs_skl":
        return frozen_l1(td_mode, evs)
    res: dict[str, float | None] = {
        "retiring_pct": None,
        "bad_spec_pct": None,
        "fe_bound_pct": None,
        "be_bound_pct": None,
    }
    sa = evs.get("td_l1a:topdown_total_slots", 0.0)  # 2 * THREAD_ANY after the sysfs scale
    sb = evs.get("td_l1b:topdown_total_slots", 0.0)
    if sa > 0 and sb > 0:
        ret = evs.get("td_l1a:topdown_slots_retired", 0.0) / (2.0 * sa)
        fe = evs.get("td_l1a:topdown_fetch_bubbles", 0.0) / (2.0 * sa)
        iss = evs.get("td_l1b:topdown_slots_issued", 0.0) / (2.0 * sb)
        rec = evs.get("td_l1b:topdown_recovery_bubbles", 0.0) / sb  # = REC_ANY / ANY
        bs = iss - ret + rec
        res["retiring_pct"] = 100.0 * ret
        res["fe_bound_pct"] = 100.0 * fe
        res["bad_spec_pct"] = 100.0 * bs
        res["be_bound_pct"] = 100.0 * (1.0 - ret - fe - bs)
    return res


def main() -> None:
    """Score RUN_DIR with the corrected Level 1 and write the report and summary."""
    score.compute_topdown_l1 = corrected_l1
    md, tsv, outcome = score.score_run(Path(sys.argv[2]))
    Path(sys.argv[3]).write_text(md.rstrip("\n") + "\n")
    Path(sys.argv[3] + ".tsv").write_text("\n".join(tsv) + "\n")
    print(outcome)


if __name__ == "__main__":
    main()
