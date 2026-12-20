"""Price each proposal as a replacement of work on the split worker."""

import csv
import json
from pathlib import Path
import sys

HERE = Path(__file__).resolve().parent
sys.path[:0] = [str(HERE / "units"), str(HERE.parents[1] / "cost-map")]
from exits import extra  # noqa: E402
from fit import fit, records  # noqa: E402
from plan import CostPlanner, IdeaSpec  # noqa: E402

MODE = "10t_par_fused"
BASE = {"default": (101.13, 95.79), "jcc32": (102.13, 96.79)}
IMPL = {"elimination": "V6_in_ctx", "elim_construct": "V6b", "spelling": "P6"}
ROWS = [r for r in records("counts.tsv") if r["m"]]
assert len(ROWS) == 233
C = {k: sum(r[k] for r in ROWS) for k in ROWS[0]}
PATH = HERE / "results"


class Screen:
    """Keep the same control and planner for every proposal in one scenario."""

    def __init__(self, build, wire_factor=0.65, fixed_row=False):
        self.build = build
        self.stack, self.anchor = BASE[build]
        self.p = CostPlanner(build)
        self.fit = fit(build)
        self.q = self.fit["ns"]
        self.q.update(
            {f"exit_{k}": extra(build, k) * self.fit["scales"][0] for k in ("large", "all")}
        )
        self.data = {}

        def nominal(factors):
            return self.p.predict(IdeaSpec(impls=IMPL, price_deltas=factors), MODE)

        factors = {"chase_or_walk": "0.8x", "wiring": f"{wire_factor}x"}
        orig = nominal(factors)["stages"]
        for k, delta in (("mtf_rle2", 18.88), ("pass1", -72.28)):
            factors[k] = str(1 + delta / orig[k]["cand_ms"]) + "x"
        self.control = nominal(factors)
        self.rates = {s: x["cand_ns"] for s, x in self.control["stages"].items()}
        self.cpu = {s: x["cand_ms"] * 250000 for s, x in self.control["stages"].items()}
        self.params = factors
        w = self.cpu["wiring"]
        lost = (
            (w - self.op("wire_row", C["m"])) if fixed_row else w * self.fit["wire"]["clip_share"]
        )
        assert 0 < lost < w
        self.clip, self.row = lost / C["clips"], (w - lost) / C["m"]

    def op(self, name, count=1):
        """Use the planner to convert atlas counts to core-ns, not wall time."""
        ms, _ = self.p.price_ops_ms_x1({name: count}, MODE)
        return ms * 1e6

    def evaluate(self, credit, charge):
        """Apply explicit removal and addition to the named control stages."""
        factors = self.params.copy()
        for stage, ns in credit.items():
            assert -1e-6 <= ns <= self.cpu[stage] + 1e-6, (stage, ns, self.cpu[stage])
            f = float(factors.get(stage, "1x").removesuffix("x"))
            factors[stage] = str(max(0.0, f * (1.0 - ns / self.cpu[stage]))) + "x"
        reuse = sum(charge.values())
        assert reuse >= 0
        idea = IdeaSpec(impls=IMPL, price_deltas=factors, extra_ms_x1=reuse / 1e6)
        wall = self.p.predict(idea, MODE)["predicted"]["wall_ms"]
        change = wall - self.control["predicted"]["wall_ms"]
        # Unit sanity check on the 4x/10-core bridge. Fail if the planner changes.
        assert abs(change - (reuse - sum(credit.values())) * 0.416e-6) < 1e-6
        return self.anchor + change

    def offer(self, name, count, bound, debit, credit=None):
        """Record the free ceiling separately from the paid forecast."""
        if credit is None:
            credit = bound
        assert all(0 <= v <= bound[k] + 1e-6 for k, v in credit.items())
        assert all(v >= 0 for v in debit.values()) and name not in self.data
        free = self.evaluate(bound, {})
        paid = self.evaluate(credit, debit)
        assert paid + 1e-8 >= free
        self.data[name] = dict(
            opportunities=count,
            removed_ns=credit,
            charged_ns=debit,
            free_ns=bound,
            ceiling_ms=self.anchor - free,
            free_wall_ms=free,
            removed_ms=sum(credit.values()) / 1e6,
            added_ms=sum(debit.values()) / 1e6,
            net_core_ms=(sum(debit.values()) - sum(credit.values())) / 1e6,
            wall_ms=paid,
            saving_ms=self.anchor - paid,
            gb_s=838.800784 / paid,
            pct=100 * (paid / self.anchor - 1),
        )

    def run(self):
        """Price all 24 mechanisms using the full-corpus event counts."""
        x, q, p, offer = C, self.q, self.op, self.offer
        h, mt, a, b, e, w, c, s = (
            "huffman_scan",
            "mtf_rle2",
            "pass1",
            "elim_construct",
            "elimination",
            "wiring",
            "chase_or_walk",
            "spell_settle",
        )
        seal = "elim_seal"
        # 4.89 GHz, 4-wide retirement. Simple operation allowances are scenarios.
        tick = 1 / 4.89
        u = tick / 4
        hot = p("seq_read_l1l2_byte")
        branch = p("branch_miss")
        guard = len(ROWS) * tick
        mtf = self.cpu[mt] / (x["literals"] + len(ROWS))
        thin = self.cpu[a] / x["thin"]
        head = self.rates[h]
        long = x["longs"]
        # H1 keeps the handler and the group change, but can consume up to two more symbols.
        offer(
            "H1",
            x["seams"],
            {h: 3 * x["seams"] * head},
            {
                "two lookups and write": x["transitions"] * 1024 * (2 * q["width_sum"] + tick),
                "seam guard": x["seams"] * tick,
            },
            {h: 2 * x["seams"] * head},
        )
        offer(
            "H2",
            x["near_pairs"],
            {mt: 2 * x["near_pairs"] * mtf},
            {
                "test": x["literals"] * u,
                "unpredictable tags": x["near_pairs"] * branch,
                "pair index": x["near_pairs"] * 3 * u,
                "alphabet and bank": guard + hot * 1024 * len(ROWS),
            },
            {mt: x["near_pairs"] * mtf},
        )
        offer(
            "H3",
            x["sign_words"],
            {mt: 4 * tick * x["sign_words"]},
            {"rebased literals": u * x["literals"], "alphabet": guard},
            {mt: 4 * u * x["sign_words"]},
        )
        equal = max(x["same1"], x["same10"])
        offer(
            "H4",
            equal,
            {h: equal * 1024 * head},
            {"compare": 2 * hot * x["signature"], "check": guard},
        )
        offer(
            "M1",
            x["certified_moves"],
            {mt: x["certified_moves"] * tick},
            {
                "certificate": x["words64"] * q["classify"],
                "word switch": x["certified_words"] * branch,
            },
            {mt: x["certified_moves"] * u},
        )
        offer(
            "M2",
            x["packets"],
            {mt: 4 * x["packets"] * mtf},
            {
                "identity detection": q["classify"] * x["words64"],
                "packet entry": branch * x["packets"],
            },
            {mt: (3 * x["packets"] + x["unit_packets"]) * mtf},
        )
        # Capturing the extra width is unconditional. A split primary keeps the old path.
        eligible = sum(r["thin"] for r in ROWS if not r["inserted"])
        old = min(q["cursor"], thin)
        offer(
            "P1",
            eligible,
            {a: eligible * old},
            {
                "capture": max(0.0, q["wide-narrow"]) * x["thin"],
                "indexed addresses": eligible * max(0.0, old + q["indexed-cursor"]),
                "snapshot test": x["thin"] * u,
                "epoch splits": x["bisected"] * p("wire_band"),
                "refusal read": 2 * hot * (x["thin"] - eligible),
                "primary guard": guard,
            },
        )
        offer(
            "P2",
            x["units"],
            {a: thin * x["units"]},
            {
                "unit address and scalar store": (q["cursor"] + tick) * x["units"],
                "exception compaction": q["compact"] * x["thin"],
                "exception read": 4 * hot * x["exceptions"],
                "streak entry": tick * x["streaks"],
            },
        )
        # Generous capacity ceiling. Credit only avoided byte traffic in the paid case.
        offer(
            "P3",
            x["carry8"],
            {a: self.cpu[a] / 2, w: self.cpu[w] / 2},
            {
                "carry comparisons": x["thin"] * 2 * u,
                "change tickets": x["carry8"] * (q["ticket"] + 4 * hot),
                "extra clips": (x["clips8"] - x["clips"]) * self.clip,
            },
            {a: x["m"] * hot, w: x["m"] * hot},
        )
        walk = q["walk2"] * x["contacts"]
        offer(
            "I1",
            x["tag_b"],
            {seal: walk, e: x["tag_b"] * p("elim_step_l2_v6")},
            {
                "tag at birth": x["bottom"] * 2 * u,
                "strict test": x["strict_b"] * tick,
                "propagation": x["tag_b"] * 3 * u,
                "guard": guard,
            },
            {seal: walk, e: x["tag_b"] * 3 * tick},
        )
        joins = x["tail_hits"] + x["adjacent"]
        offer(
            "I2",
            joins,
            {e: joins * p("put_cold_gt16")},
            {"extent and escape": x["puts"] * 3 * u},
            {e: p("put_byte", x["tail_bytes"] + x["adjacent_bytes"])},
        )
        offer(
            "I3",
            x["contacts"],
            {seal: walk + x["contacts"] * p("elim_seal_band")},
            {
                "two prefix coordinates": (x["top"] + x["bottom"]) * 2 * u,
                "tests": x["steps"] * 2 * u,
                "propagation": (x["tag_a"] + x["tag_b"]) * 3 * u,
                "cut search": x["contacts"] * p("rank_wavefront_op"),
                "restore order": p("radix_pass_8b", x["bands"]),
            },
            {seal: walk + p("rand_hop_l2_128k", x["contacts"])},
        )
        # Per-row traffic is retained. Charge all clipped tickets, including epoch cuts.
        clips = x["clips"]
        shared = {
            "read 16-byte ticket": clips * 16 * hot,
            "epoch and packing": clips * 6 * u,
            "guard": guard,
        }
        offer(
            "W1",
            clips,
            {w: clips * self.clip},
            {
                **shared,
                "three-way issue": q["bin"] * clips,
                "variable exits": q["exit_large"] * x["large"],
                "short duplicate allowance": x["small"] * 2 * tick,
            },
        )
        offer(
            "W2",
            clips,
            {w: clips * self.clip},
            {
                **shared,
                "ordinal writes": tick * x["contacts"],
                "ticket scatter": q["scatter"] * clips,
                "extra cut ordinals": q["ticket"] * (clips - x["contacts"]),
                "padded rows": self.row * x["pad_rows"],
                "variable exits": q["exit_all"] * clips,
            },
        )
        # A mailbox does not shorten the tour. Only its access price changes.
        hi = x["m"] - x["low"]
        l1 = p("rand_hop_mlp_open_l1")
        gap = p("rand_hop_mlp_open_l3") - l1
        offer(
            "V1",
            x["cross"],
            {c: min(self.cpu[c], gap * x["cross"])},
            {
                "zero mail": 4 * hi * p("pass1_out_zero_byte"),
                "high probes": q["width_sum"] * hi,
                "mail stores": q["scatter"] * x["cross"],
                "low rebase": 2 * u * x["low"],
                "cut": self.clip * x["half_cuts"],
                "guard": guard,
            },
            {c: x["cross"] * max(0, self.rates[c] - l1)},
        )
        better = x["misses"] - x["coloured"]
        miss = p("rand_hop_mlp_open_l3") - p("rand_hop_mlp_open_l2")
        offer(
            "V2",
            better,
            {c: max(0, better) * miss},
            {
                "additional misses": max(0, -better) * miss,
                "change ramp": x["thin"] * 3 * u,
                "destination": clips * 3 * u,
                "cuts": self.clip * x["cuts4096"],
                "anchors": len(ROWS) * 96 * 3 * u,
            },
        )
        pairs = x["translations"]
        offer(
            "V3",
            pairs,
            {c: pairs * self.rates[c], w: pairs * self.row, s: pairs * p("word_copy_le16")},
            {"translation predicate": x["bands"] * 2 * u, "anchor guard": guard},
        )
        first = x["ascii_pairs"]
        aligned = sum(r["m"] // 2 for r in ROWS)
        # This rounds up the pair count at page tails in the charge only.
        offer(
            "V4",
            first,
            {s: 2 * first * p("word_copy_le16")},
            {
                "pair issue premium": max(0, q["packet-flat"]) * aligned,
                "packet tag check": u * (x["m"] - first),
                "emit pair": first * tick,
                "length on page": x["pages"] * tick,
            },
        )
        typed = p("rand_hop_l1_32k", x["tagged_long"])
        delta = q["flag-lookup"] * x["taggable"]
        offer(
            "S1",
            x["tagged_long"],
            {s: typed},
            {"type dispatch": max(0, delta), "seal tag": u * x["bands"], "capacity guard": guard},
            {s: min(typed, max(0, -delta))},
        )
        pb = x["pb6"] - x["conflicts"]
        copy = q["overlap"] * pb
        offer(
            "S2",
            x["valid_old"] - x["valid_new"],
            {s: copy},
            {
                "rounded move": max(0, copy + q["rounded-overlap"] * pb),
                "extra guard": 2 * u * x["pb6"],
                "tape end": 31 * len(ROWS) * p("pass1_out_zero_byte"),
            },
        )
        offer(
            "S3",
            x["pages"],
            {s: 2 * tick * x["pb6"]},
            {
                "width reduction": q["width_sum"] * x["codes"],
                "preflight": tick * x["pages"],
                "shadow fill": tick * x["bands"],
            },
        )
        scan = p("settle_l1_byte")
        compare = max(0, scan - p("crc_unfused_byte"))
        offer(
            "R1",
            x["interior64"],
            {s: 64 * scan * x["interior64"]},
            {
                "seal scan": x["dictionary_bytes"] * compare,
                "visit tickets": x["tickets"] * (q["ticket"] + 8 * hot),
                "two seam controls": x["tickets"] * 2 * tick,
            },
            {s: 64 * compare * x["interior64"]},
        )
        # One hot 64-byte equivalent per partial reduction, two per state transfer.
        reduce = 64 * p("crc_unfused_byte")
        offer(
            "R2",
            x["reuse"],
            {s: x["reuse"] * scan},
            {
                "partial fold": reduce * x["prefix_hits"],
                "handoff": q["ticket"] * x["prefix_hits"],
                "hit test": tick * x["tiles"],
            },
        )
        offer(
            "R3",
            x["adjacent_clean"],
            {s: x["adjacent_clean"] * reduce},
            {
                "state stores and loads": 2 * p("word_copy_le64_avx2") * x["tiles"],
                "seam": tick * x["tiles"],
            },
        )
        assert len(self.data) == 24
        return self.data


def rank():
    """Rank the paid forecasts and retain the alternative wiring assumptions."""
    scenarios = {}
    for build in BASE:
        for tag, f, fixed in (
            ("base", 0.65, False),
            ("old_row", 0.65, True),
            ("full_wire", 1, False),
        ):
            screen = Screen(build, f, fixed)
            rows = screen.run()
            scenarios[f"{build}_{tag}"] = dict(
                clip_ns=screen.clip,
                row_ns=screen.row,
                control_x1_ns=screen.cpu,
                units=screen.q,
                rows=rows,
            )
    default = scenarios["default_base"]["rows"]
    aligned = scenarios["jcc32_base"]["rows"]
    eligible = []
    table = []
    for i, (k, r) in enumerate(sorted(default.items(), key=lambda p: (p[1]["wall_ms"], p[0])), 1):
        a = aligned[k]
        clears = r["ceiling_ms"] >= 1 and r["pct"] <= -1 and a["pct"] < 0 and k != "I1"
        if clears and len(eligible) < 2:
            eligible.append(k)
        table.append(
            dict(
                rank=i,
                id=k,
                opportunities=r["opportunities"],
                ceiling_ms=r["ceiling_ms"],
                removed_core_ms=r["removed_ms"],
                added_core_ms=r["added_ms"],
                wall_ms=r["wall_ms"],
                jcc32_ms=a["wall_ms"],
                pct=r["pct"],
                verdict="KEEP" if k in eligible else "STOP",
            )
        )
    (PATH / "priced.json").write_text(json.dumps(scenarios, sort_keys=True, indent=2) + "\n")
    with (PATH / "ranking.tsv").open("w") as f:
        w = csv.DictWriter(f, list(table[0]), delimiter="\t", lineterminator="\n")
        w.writeheader()
        w.writerows(
            [{k: f"{v:.6f}" if isinstance(v, float) else v for k, v in r.items()} for r in table]
        )
    print("Eligible", eligible)
    for t in table:
        print(t["id"], *(round(t[k], 3) for k in ("ceiling_ms", "wall_ms", "jcc32_ms", "pct")))


if __name__ == "__main__":
    rank()
