"""Paper model in core ns for a subset, normalized using only output bytes."""
import json
import sys
from dataclasses import dataclass

from lab import HERE, REPO

sys.path.insert(0, str(REPO / "research/cost-map"))
from plan import COMPOSITION_OVERLAP_ALPHA, CostPlanner, apply_composition_overlap  # noqa: E402

RP = CostPlanner(release="0.5.35")
DUMMY = {"huffman_scan": {"ms": 10.0, "ms_lo": 10.0, "ms_hi": 10.0}}
EFF = RP._combine_wall("10t_direct", DUMMY, 0.0)["parallel_overhead_factor"]
ANCHOR = 838800784 / 6.67e6
X1 = 209691304
R = HERE / "results"
PRIOR = json.loads((HERE.parent / "carried-facts/results/units.json").read_text())
SHAPES = {"D": "default", "J": "jcc32"}


def op(primitive):
    return RP.price_ops_ms_x1({primitive: 1.0}, "10t_direct")[0] * 1e6


def prices(layout):
    key = SHAPES[layout]
    q = PRIOR[key]["ns"]
    sc = RP.prices_doc["stage_counters_i9"][key]["10t_direct"]["stages"]
    clk = 1.0 / RP.ghz_10t
    return {
        "clk": clk,
        "issue": clk / 3.0,
        "short": 2.98 * clk,
        "long": (RP.rp["long_visit"]["ns_1t"] * RP.rp["long_visit"]["ghz"] * clk
                 if layout == "D" else 8.897 * 5.289 * clk),
        "ordering": (20.49 if layout == "D" else 21.36) * clk,
        "length": (6.88 if layout == "D" else 6.94) * clk,
        "crc": sc["crc"]["ns_per_unit"]["median"],
        "inline": op("word_copy_le16"), "copy": op("word_copy_chunk32_byte"),
        "miss": op("branch_miss"), "l1": op("rand_hop_l1_32k"),
        "hot": op("seq_read_l1l2_byte"), "zero": op("pass1_out_zero_byte"),
        "copy64": op("word_copy_le64_avx2"),
        "flag": q["flag-lookup"], "ticket": q["ticket"], "cursor": q["cursor"],
        "overlap": q["overlap"], "rounded": q["rounded-overlap"],
        "width_sum": q["width_sum"], "scatter": q["scatter"], "compact": q["compact"],
        "packet": q["packet-flat"],
        "hop2": q["hop2"],
    }


def wall(removed_x1, added_x1, anchor=ANCHOR):
    """Positive x1 CPU improvement is attenuated. Never soften a loss."""
    naive = anchor + 4 * EFF * (added_x1 - removed_x1) / 10
    return apply_composition_overlap(anchor, naive)[0]


@dataclass
class Ledger:
    output: int
    layout: str

    def __post_init__(self):
        self.entries = {}
        self.rates = prices(self.layout)

    def price(self, tag, name, free, remove, add, risk, note):
        """Charge all visible work and give each marginal assumption a name."""
        assert tag not in self.entries
        scale = X1 / self.output / 1e6
        paid = {}
        for key, terms in (("ceiling", free), ("removed", remove), ("added", add)):
            assert all(v >= 0 for v in terms.values()), (tag, key, terms)
            self.entries.setdefault(tag, {})[key] = {k: v * scale for k, v in terms.items()}
            paid[key] = sum(terms.values()) * scale
        assert paid["removed"] <= paid["ceiling"] + 1e-9, (tag, paid)
        saved = ANCHOR - wall(paid["removed"], paid["added"])
        self.entries[tag].update(
            name=name, risk=risk, note=note, cost=paid,
            free_ms=4 * EFF * paid["ceiling"] / 10, saved_ms=saved,
            wall_ms=ANCHOR-saved,
            stress_ms=ANCHOR-wall(0.90 * paid["removed"], 1.25 * paid["added"]),
        )


def calibration():
    return dict(direct_eff=EFF, alpha=COMPOSITION_OVERLAP_ALPHA, anchor=ANCHOR,
                reference_bytes=X1, rates={k: prices(k) for k in SHAPES})
