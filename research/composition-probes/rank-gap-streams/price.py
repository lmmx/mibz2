"""Use plan.py for marginal i9 wall time, conditional on the split worker stack."""
import json
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[3]
sys.path.insert(0, str(ROOT / "research/cost-map"))
from plan import CostPlanner, IdeaSpec  # noqa: E402

MODE = "10t_par_fused"
IMPL = {"elimination": "V6_in_ctx", "elim_construct": "V6b"}
# #3772 evidence 05a14bed0, then conservative #3780 predictions at 6efb039ec.
ANCHORS = {"default": (101.13, 95.79), "jcc32": (102.13, 96.79)}
NBYTES = 838_800_784


def oracle(build):
    planner = CostPlanner(build)
    control, free = [planner.predict(IdeaSpec(
        impls=IMPL, price_deltas={"elim_construct": scale}), MODE)
        for scale in ("1x", "0x")]
    room = control["predicted"]["wall_ms"] - free["predicted"]["wall_ms"]
    stack, split = ANCHORS[build]
    return dict(stack_measured_ms=stack, split_estimate_ms=split,
                construct_cpu_x4_ms=control["stages"]["elim_construct"]["cand_ms"],
                construct_price_ns=control["stages"]["elim_construct"]["cand_ns"],
                construct_free_gain_ms=room, split_less_construct_ms=split-room,
                fraction_for_1ms=1/room, free_gb_s=NBYTES*1e-6/(split-room))


if __name__ == "__main__":
    print(json.dumps({build: oracle(build) for build in ANCHORS}, indent=2))
