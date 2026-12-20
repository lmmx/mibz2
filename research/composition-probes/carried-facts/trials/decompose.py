"""Explain the W1 prediction error for the actual median combined pair."""

from score import OUT, pairs
import json


def explain(build):
    """Attribute the exact miss to mix, producer and consumer in that order."""
    prices = json.loads((OUT / "priced.json").read_text())[build + "_base"]
    offer = prices["rows"]["W1"]
    seal = prices["control_x1_ns"]["elim_seal"]
    wire = prices["control_x1_ns"]["wiring"]
    issue = sum(offer["charged_ns"][k] for k in ("three-way issue", "epoch and packing"))
    ps, pw = 1 + issue / seal, 1 + (offer["net_core_ms"] * 1e6 - issue) / wire
    mix = seal / (seal + wire)
    forecast = mix * ps + (1 - mix) * pw
    visits = []
    for i, pair in enumerate(pairs(OUT / f"W1-kernel-{build}.tsv")):
        (s, w), (y, z) = [
            tuple(sum(a[g][j] for g in ["training", "held"]) for j in [0, 1]) for a in pair
        ]
        weight = s / (s + w)
        observed = (y + z) / (s + w)
        effect = [(weight - mix) * (ps - pw), weight * (y / s - ps), (1 - weight) * (z / w - pw)]
        assert abs(observed - forecast - sum(effect)) < 1e-10
        visits.append((observed, i, weight, effect))
    ratio, median, weight, effect = sorted(visits)[7]
    return [
        build,
        median,
        *[f"{x:.6f}" for x in [forecast, ratio, mix, weight]],
        *[f"{100 * x:+.3f}" for x in effect],
    ]


if __name__ == "__main__":
    print(
        "build",
        "pair",
        "paper",
        "seen",
        "model_share",
        "local_share",
        "mix_pp",
        "seal_pp",
        "wire_pp",
        sep="\t",
    )
    for b in ("default", "jcc32"):
        print(*explain(b), sep="\t")
