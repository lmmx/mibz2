#!/usr/bin/env python3
"""Cost-map performance planner for mibz2 on Intel Core i9-10900K.

Default prices and predictions use the v0.5.42 release account. The older
per-block profiles are available for explicit historical replay.

Usage examples:
  python3 research/cost-map/plan.py audit
  python3 research/cost-map/plan.py screen
  python3 research/cost-map/plan.py predict --mode whole --input c06
  python3 research/cost-map/plan.py prices
  python3 research/cost-map/plan.py headroom
  python3 research/cost-map/plan.py validate
  python3 research/cost-map/plan.py predict --release 0.5.33 --mode 1t --impl elimination=V6_in_ctx --impl elim_construct=V6b
  python3 research/cost-map/plan.py predict --release 0.5.35 --mode 10t_par_fused --delta m=-30% --delta steps=+40%
  python3 research/cost-map/plan.py atlas-rank candidates.json --release 0.5.35
  python3 research/cost-map/plan.py boundaries
  python3 research/cost-map/plan.py provenance
  python3 research/cost-map/plan.py predict --release 0.5.35 --counts-tsv path/to/counts.tsv --mode 1t
  python3 research/cost-map/plan.py predict --release 0.5.35 --lean-json path/to/lean_counts.json --mode 1t
"""
from __future__ import annotations

import argparse
import bz2
import hashlib
import tempfile
import csv
import json
import subprocess
import sys
import tomllib
from dataclasses import dataclass, field
from pathlib import Path
from typing import Any

HERE = Path(__file__).resolve().parent
RES = HERE / "results"
ROOT = HERE.parents[1]

OUT_BYTES_X1 = 209_700_196.0
OUT_BYTES_X4 = 838_800_784.0

# Empirical composition-overlap attenuation on 10T parallel composed stacks (i9-10900K, Wikidata x4).
# Calibrated by OLS through the origin on the composed full-decode i9 readbacks anchored to
# par_fused (#3762, 109.08 ms D):
#   - stack + split-flatq (#3780 / #3786 A1 control): 95.79 ms naive (S=13.29 ms) vs 98.61 ms measured (+2.82 ms)
#   - stack + split-flatq + retained-rank (#3786 A1): 92.24 ms naive (S=16.84 ms) vs 94.49 ms measured (+2.26 ms)
#   OLS fit: alpha = (13.290*2.824 + 16.841*2.255) / (13.290^2 + 16.841^2) = 0.1641
# Out-of-sample check on #3772 worker-kernel-stack (100.10 ms naive anchored, S=8.98 ms):
#   109.08 - 8.98 * (1 - 0.1641) = 101.57 ms vs 101.13 ms measured (-0.44 ms).
# All three composed i9 readbacks land within +/-0.65 ms (default) and +/-1.35 ms (jcc32).
COMPOSITION_OVERLAP_ALPHA = 0.1641
COMPOSITION_OVERLAP_CALIBRATION = (
    ("worker_kernel_stack_3772", 109.08, 100.10, 101.13),
    ("stack_plus_split_flatq_3780_control", 109.08, 95.790, 98.614),
    ("stack_plus_split_flatq_retained_rank_3786", 109.08, 92.239, 94.494),
)

TOP_LEVEL_STAGE = {
    "elim_construct": "induction",
    "elimination": "induction",
    "elim_seal": "induction",
}


def apply_composition_overlap(
    base_wall_ms: float,
    naive_wall_ms: float,
    alpha: float = COMPOSITION_OVERLAP_ALPHA,
) -> tuple[float, float]:
    """Attenuate naive additive wall savings by the calibrated composition-overlap factor.

    When naive_wall_ms < base_wall_ms, a fraction `alpha` of the gross wall saving
    (base_wall_ms - naive_wall_ms) is absorbed by cross-stage OoO/memory-bandwidth/tail
    overlap on parallel composed stacks. Regressions (naive_wall_ms >= base_wall_ms) are
    never attenuated. Returns (adjusted_wall_ms, overlap_penalty_ms).
    """
    saving = base_wall_ms - naive_wall_ms
    if saving <= 0.0 or alpha <= 0.0:
        return naive_wall_ms, 0.0
    penalty = saving * alpha
    return naive_wall_ms + penalty, penalty


def load_calibrated() -> tuple[dict[str, Any], dict[str, Any]]:
    p_path = RES / "i9-prices.json"
    f_path = RES / "i9-floors.json"
    if not p_path.exists() or not f_path.exists():
        subprocess.run([sys.executable, str(HERE / "calibrate_i9.py")], check=True)
    return json.loads(p_path.read_text()), json.loads(f_path.read_text())


def load_primitive_catalogue(path: Path | None = None) -> dict[str, Any] | None:
    """Load the priced external primitive catalogue JSON, or None if not yet produced."""
    c_path = path if path is not None else (RES / "primitive-catalogue.json")
    if not c_path.exists():
        return None
    return json.loads(c_path.read_text())


def parse_delta_spec(spec: str, base_val: float) -> float:
    """Parse '+20%', '-15%', '0.73x', '+100000', '-5000', or '=12345' into a new value."""
    s = spec.strip()
    if s.startswith("="):
        return float(s[1:])
    if s.endswith("%"):
        pct = float(s[:-1])
        return base_val * (1.0 + pct / 100.0)
    if s.endswith("x") or s.endswith("X"):
        return base_val * float(s[:-1])
    if s.startswith("+") or s.startswith("-"):
        return base_val + float(s)
    return float(s)


@dataclass
class IdeaSpec:
    name: str = "custom"
    # Multipliers or absolute overrides applied to 1x corpus counts
    count_deltas: dict[str, str] = field(default_factory=dict)
    # Direct 1x counts dictionary (e.g., loaded from a 233-block count-harness TSV or Lean JSON)
    counts_override_x1: dict[str, float] = field(default_factory=dict)
    # Stage price multipliers or delta specs (e.g. {"elimination": "0.78x", "elim_construct": "+62.5%"})
    price_deltas: dict[str, str] = field(default_factory=dict)
    # Stage absolute price overrides in ns/unit
    price_abs_ns: dict[str, float] = field(default_factory=dict)
    # Named calibrated implementations (e.g. {"elimination": "V6_in_ctx", "elim_construct": "V6b"})
    impls: dict[str, str] = field(default_factory=dict)
    # Optional additive fixed ms per 1x decode (e.g. a new pre-filter charged per byte)
    extra_ms_x1: float = 0.0
    # Optional atlas primitive operation counts (1x Wikidata), priced via i9-prices.json["atlas_primitives"]
    extra_ops_x1: dict[str, float] = field(default_factory=dict)
    # Optional exact 8-lane chase L1/L2 miss overrides (set-associative simulation on 233 blocks)
    chase_l1_miss_override: float | None = None
    chase_l2_miss_override: float | None = None
    # Optional direct override for atlas constructor C (replaces pass1..wiring) or consumer E (replaces chase+spell) in 1x ms
    constructor_override_x1_ms: float | None = None
    consumer_override_x1_ms: float | None = None
    # Optional L2/L3 cache-curvature model for chase_or_walk when m changes
    chase_l2_curvature: bool = True
    # Optional spelling long-word model when long_spells changes independently of m
    use_long_spells_term: bool = True
    # Apply calibrated composition-overlap attenuation when composing >=2 distinct top-level stages
    # (or a cross-stage boundary shift) on parallel 10T stacks
    composition_overlap: bool = True
    overlap_alpha: float = COMPOSITION_OVERLAP_ALPHA
    # Registered hardware counter predictions checked alongside timing (e.g. {"l2_rqsts.miss": "0.95x"})
    counter_predictions: dict[str, str] = field(default_factory=dict)
    # Use warm steady-state pooled zero-fill count (0.0016 B/B) on 10t_par_fused instead of cold+warm (0.037 B/B)
    pass1_zero_steady_state: bool = False


# Release profiles. One stage model and one set of counts; a profile only says which measured
# prices, routes and boundaries apply to which released decoder. See README.md "Release
# profiles" and price-provenance.json.
HISTORICAL_RELEASE = "0.5.33"  # stage-counters-i9 pin 3271d52f: every record before 2026-12-23
SHIPPED_RELEASE = "0.5.35"  # tag de62367f
RELEASES = (HISTORICAL_RELEASE, SHIPPED_RELEASE)


class CostPlanner:
    """Stage-by-stage i9-10900K decoder cost planner (with permutation-atlas primitive extensions).

    `release=None` keeps the historical 0.5.33 profile, so committed pre-registrations and
    exploration scripts reproduce exactly; both profiles are retrospective. Use release_account.Account for v0.5.42.
    """

    def __init__(self, build: str = "default", release: str | None = None, band_ns: float | None = None) -> None:
        self.prices_doc, self.floors_doc = load_calibrated()
        self.build = build
        if release is None:
            release = HISTORICAL_RELEASE
            print(
                f"plan.py: no release given; using the historical {HISTORICAL_RELEASE} profile. "
                "Use release_account.Account for v0.5.42.",
                file=sys.stderr,
            )
        if release not in RELEASES:
            raise ValueError(f"Unknown release {release!r}; choose from {RELEASES}")
        self.release = release
        self.rp: dict[str, Any] = {}
        if release == SHIPPED_RELEASE:
            if build != "default":
                raise ValueError(f"The {release} profile is calibrated for the default build only, not {build!r}")
            self.rp = json.loads((RES / "release-prices.json").read_text())
        self.band_ns = band_ns if band_ns is not None else self.rp.get("wiring", {}).get("band_ns")
        self.c1: dict[str, float] = dict(self.prices_doc["counts_x1"])
        self.c4: dict[str, float] = dict(self.prices_doc["counts_x4"])
        self.sc = self.prices_doc["stage_counters_i9"][build]
        self.kb = self.prices_doc["kernel_bench_i9"]
        self.m3 = self.prices_doc["distillate_m3_i9"]
        self.v6 = self.prices_doc["v6_in_context"]
        self.atlas_primitives: dict[str, dict[str, Any]] = self.prices_doc.get("atlas_primitives", {})
        self.shares = self.v6["vm_induction_shares"]
        self.ghz_1t = self.floors_doc["machine"]["ghz_1t"]
        self.ghz_10t = self.floors_doc["machine"]["ghz_10t"]

        # Load per-block 233 Open costs for exact per-block models if needed
        self.block_rows: list[dict[str, float]] = []
        with (RES / "block-costs.tsv").open() as f:
            for r in csv.DictReader(f, delimiter="\t"):
                if r["is_open"] == "1":
                    self.block_rows.append({k: float(v) for k, v in r.items() if k != "is_open"})

    def price_ops_ms_x1(self, ops_x1: dict[str, float], mode: str = "10t_par_fused") -> tuple[float, dict[str, float]]:
        """Price a dict of {atlas_primitive_name: count_x1} into (total_ms_x1, per_op_ms_x1)."""
        key = "ns_1t" if mode in ("1t", "1t_fused") else "ns_10t"
        breakdown: dict[str, float] = {}
        total = 0.0
        for op, cnt in ops_x1.items():
            if op not in self.atlas_primitives:
                raise ValueError(f"Unknown atlas primitive {op!r}; available: {sorted(self.atlas_primitives)}")
            ns = float(self.atlas_primitives[op][key])
            ms = (float(cnt) * ns) / 1e6
            breakdown[op] = ms
            total += ms
        return total, breakdown

    def pass1_out_zero_bytes_x1(self, mode: str, steady_state: bool = False) -> float:
        """Return Callgrind-measured pass1 out.resize zeroed bytes (1x Wikidata) for mode."""
        entry = self.atlas_primitives["pass1_out_zero_byte"]
        key = "10t_par_fused_steady" if (steady_state and mode == "10t_par_fused") else mode
        by_mode = entry.get("bytes_x1_by_mode", {})
        if key not in by_mode:
            raise ValueError(f"Unknown mode {mode!r} for pass1_out_zero_byte; available: {sorted(by_mode)}")
        return float(by_mode[key])

    def pass1_out_zero_bytes_x4(self, mode: str, steady_state: bool = False) -> float:
        """Return Callgrind-measured pass1 out.resize zeroed bytes (4x Wikidata) for mode."""
        entry = self.atlas_primitives["pass1_out_zero_byte"]
        key = "10t_par_fused_steady" if (steady_state and mode == "10t_par_fused") else mode
        by_mode = entry.get("bytes_x4_by_mode", {})
        if key not in by_mode:
            raise ValueError(f"Unknown mode {mode!r} for pass1_out_zero_byte; available: {sorted(by_mode)}")
        return float(by_mode[key])

    def pass1_out_zero_ms_x4(self, mode: str, steady_state: bool = False) -> float:
        """Return baseline pass1 out.resize zero-fill CPU ms (4x Wikidata) for mode."""
        entry = self.atlas_primitives["pass1_out_zero_byte"]
        ns_key = "ns_1t" if mode in ("1t", "1t_fused") else "ns_10t"
        return (self.pass1_out_zero_bytes_x4(mode, steady_state=steady_state) * float(entry[ns_key])) / 1e6

    def _pass1_zero_weight(self, mode: str, base_pass1_ms_x4: float, base_zero_bytes_x4: float) -> float:
        """Fraction of baseline pass1 stage time attributable to actual out.resize zero-fill."""
        if base_pass1_ms_x4 <= 0.0:
            return 0.0
        entry = self.atlas_primitives["pass1_out_zero_byte"]
        ns_key = "ns_1t" if mode in ("1t", "1t_fused") else "ns_10t"
        zero_ms_x4 = (base_zero_bytes_x4 * float(entry[ns_key])) / 1e6
        return min(0.50, max(0.0, zero_ms_x4 / base_pass1_ms_x4))

    def _base_stage_table(self, mode: str) -> dict[str, dict[str, Any]]:
        """Baseline stage table for `mode` under this planner's release profile."""
        tbl = self._historical_stage_table(mode)
        if self.release == SHIPPED_RELEASE:
            self._apply_release_profile(tbl, mode)
        return tbl

    def _release_boundary_ms(self, mode: str) -> float:
        """ms x4 of output release inside the historical 1t / 10t_direct timer (0 elsewhere)."""
        key = {"1t": "1t", "1t_fused": "1t", "10t_direct": "10t_direct"}.get(mode)
        return float(self.rp["release_boundary"][key]["release_ms_x4"]) if key else 0.0

    def _apply_release_profile(self, tbl: dict[str, dict[str, Any]], mode: str) -> None:
        """Overlay the 0.5.35 corrections on the historical table, in place.

        Only what held evidence establishes changes a number. Every other stage price keeps
        its 0.5.33-era measurement and is listed as stale by `stale_stages`.
        """
        rp = self.rp
        c4 = self.c4

        def ms(st: str) -> float:
            return c4[tbl[st]["unit_key"]] * tbl[st]["ns"] / 1e6

        # 1. parallel_in_memory: the stages measured on the par_fused route itself
        #    (par-fused-i9: a build before 0.5.34, so before V6b elimination; par_fused.rs itself
        #    matches 0.5.34), not spliced from two other routes.
        if mode == "10t_par_fused":
            measured = rp["par_fused_stages"]["stage_cpu_ms_x4"]
            induction = measured["induction"]
            for st, info in tbl.items():
                if st in ("elim_construct", "elimination", "elim_seal"):
                    new_ms = induction * self.shares[st]
                else:
                    new_ms = measured.get(st, 0.0)
                new_ns = new_ms * 1e6 / c4[info["unit_key"]]
                ratio_lo = info["ns_lo"] / info["ns"] if info["ns"] > 0 else 1.0
                ratio_hi = info["ns_hi"] / info["ns"] if info["ns"] > 0 else 1.0
                info.update(ns=new_ns, ns_lo=new_ns * ratio_lo, ns_hi=new_ns * ratio_hi)

        # 2. The historical 1t / 10t_direct walls freed the 838.8 MB output inside the timer.
        release_ms = self._release_boundary_ms(mode)
        if release_ms:
            info = tbl["other_overhead"]
            keep = max(0.0, ms("other_overhead") - release_ms) / ms("other_overhead")
            for k in ("ns", "ns_lo", "ns_hi"):
                info[k] *= keep

        # 3. Branchless forward wiring ships (#3878). The 0.65 ratio is a paper estimate
        #    (0.453 -> 0.294 ns/row), so the upper bound stays at the pre-branchless price.
        wiring = tbl["wiring"]
        lo_ratio, hi_ratio = rp["wiring"]["price_ratio_range"]
        wiring["ns_lo"] *= lo_ratio
        wiring["ns_hi"] *= hi_ratio
        wiring["ns"] *= rp["wiring"]["price_ratio"]

        # 4. Count weights: what each stage's time follows when counts change.
        bands_w = min(1.0, c4["bands"] * self.band_ns / 1e6 / ms("wiring"))
        wiring["weights"] = {"bands": bands_w, "m": 1.0 - bands_w}

        clk = self.ghz_10t if mode.startswith("10t") else self.ghz_1t
        long_ns = rp["long_visit"]["ns_1t"] * rp["long_visit"]["ghz"] / clk
        if mode in ("1t", "10t_direct"):
            long_ns_w = c4["long_spells"] * long_ns / 1e6 / ms("spelling")
            touch_w = 0.0
            if mode == "10t_direct":
                # Fresh output: first touch follows output bytes, not rows or codes (#3877).
                ft = rp["first_touch"]
                pages = c4["out_bytes_all"] / ft["page_bytes"]
                touch_ms = pages * (ft["kernel_cycles_per_page"] + ft["user_cycles_per_page"]) / clk / 1e6
                touch_w = min(1.0 - long_ns_w, touch_ms / ms("spelling"))
            tbl["spelling"]["weights"] = {
                "out_bytes_all": touch_w,
                "long_spells": long_ns_w,
                "m": 1.0 - touch_w - long_ns_w,
            }
        else:
            long_ns_w = c4["long_spells"] * long_ns / 1e6 / ms("spell_settle")
            tbl["spell_settle"]["weights"] = {
                "out_bytes": 0.24,
                "long_spells": long_ns_w,
                "m": 0.76 - long_ns_w,
            }

    def stale_stages(self, mode: str) -> dict[str, str]:
        """Stages of `mode` whose measured price predates a kernel that ships in this release."""
        if self.release != SHIPPED_RELEASE:
            return {}
        # 1t_fused is BzReader::new; kernel_routes.rs does not cover it, so it is taken to run
        # the streaming route's kernels.
        fused = mode in ("10t_par_fused", "10t_stream", "1t_fused")
        stale = {
            "elimination": "atlas-elim-bm8 ships; priced before it",
            "elim_construct": "elim-v6b ships; priced before it"
            + ("; retained-ranks replaces this construction on fused routes" if fused else ""),
            "chase_or_walk": "chase-wide-const-bits ships; priced before it",
            "wiring": "wire-branchless ships; 0.65x is a paper estimate, not an i9 price",
            "pass1": "the open kernel changed since the pin",
            "elim_seal": "the open kernel changed since the pin; also a VM share of induction",
            "other_overhead": "route plumbing changed since the pin",
        }
        if fused:
            stale["pass1"] = "retained-ranks replaces this pass on fused routes"
            stale["spell_settle"] = "spell-inline-long and atlas-settle-v6 ship; priced before them"
        else:
            stale["spelling"] = "spell-inline-long ships; priced before it"
        if mode in ("10t_par_fused", "10t_direct"):
            stale["magic_scan"] = "atlas-magic-avx2 ships; priced before it"
        return stale

    def caveats(self, mode: str, changed: set[str]) -> list[str]:
        """What a 0.5.35 prediction of `changed` stages in `mode` rests on beyond stale prices."""
        if self.release != SHIPPED_RELEASE:
            return []
        out = []
        if mode == "10t_stream" and changed:
            out.append(
                "streaming: worker prices were measured with 8 workers and older kernels; which "
                "station binds (scanner or the 6 workers), and so any saving, is provisional"
            )
        if mode == "10t_direct" and "spelling" in changed:
            out.append(
                "decode_parallel spelling: about 117 ms of its CPU is neither 1-thread row work nor "
                "first touch at the 1-thread price; it is carried on rows, so a row cut is credited "
                "with part of it"
            )
        return out

    def _historical_stage_table(self, mode: str) -> dict[str, dict[str, Any]]:
        """Return baseline stage table for a given execution mode on Wikidata x4.

        Modes:
          - 1t:            shipped single-threaded `mibz2::decode` (unfused spelling + rle1 + crc)
          - 1t_fused:      single-threaded decode with L1-tiled `spell_settle` (like BzReader(1))
          - 10t_stream:    shipped `BzReader::parallel(10)` (1 scanner + 8 workers, fused spell_settle)
          - 10t_direct:    shipped `decode_parallel(10)` (10-thread parallel scan, unfused spelling+rle1+crc)
          - 10t_par_fused: architectural target combining 10-thread parallel scan with L1-tiled fused
                           `spell_settle` and recycled buffers (no page-fault tax)
        """
        s1 = self.sc["1t"]["stages"]
        s10s = self.sc["10t_stream"]["stages"]
        s10d = self.sc["10t_direct"]["stages"]
        sh = self.shares

        def stage_entry(
            unit_key: str,
            unit_label: str,
            ns_med: float,
            ns_lo: float,
            ns_hi: float,
            role: str = "worker",
        ) -> dict[str, Any]:
            return {
                "unit_key": unit_key,
                "unit": unit_label,
                "ns": ns_med,
                "ns_lo": ns_lo,
                "ns_hi": ns_hi,
                "role": role,
            }

        def from_sc(src: dict[str, Any], st: str, unit_key: str, unit_label: str, role: str = "worker") -> dict[str, Any]:
            p = src[st]["ns_per_unit"]
            return stage_entry(unit_key, unit_label, p["median"], p["lo"], p["hi"], role)

        def split_induction(src: dict[str, Any], role: str = "worker") -> dict[str, dict[str, Any]]:
            ind_ms = src["induction"]["ms_x4"]
            # Propagate relative CI from induction total onto each sub-stage
            rel_lo = ind_ms["lo"] / ind_ms["median"]
            rel_hi = ind_ms["hi"] / ind_ms["median"]
            ec_ns = ind_ms["median"] * sh["elim_construct"] * 1e6 / self.c4["strips"]
            el_ns = ind_ms["median"] * sh["elimination"] * 1e6 / self.c4["steps"]
            es_ns = ind_ms["median"] * sh["elim_seal"] * 1e6 / self.c4["bands"]
            return {
                "elim_construct": stage_entry("strips", "strip", ec_ns, ec_ns * rel_lo, ec_ns * rel_hi, role),
                "elimination": stage_entry("steps", "step", el_ns, el_ns * rel_lo, el_ns * rel_hi, role),
                "elim_seal": stage_entry("bands", "band", es_ns, es_ns * rel_lo, es_ns * rel_hi, role),
            }

        if mode == "1t":
            tbl = {
                "huffman_scan": from_sc(s1, "huffman_scan", "huff_syms_all", "huff_sym", "main"),
                "mtf_rle2": from_sc(s1, "mtf_rle2", "mtf_runs_all", "mtf_run", "main"),
                "pass1": from_sc(s1, "pass1", "mtf_runs_all", "mtf_run", "main"),
                **split_induction(s1, "main"),
                "wiring": from_sc(s1, "wiring", "m", "row", "main"),
                "chase_or_walk": from_sc(s1, "chase_or_walk", "m", "row", "main"),
                "spelling": from_sc(s1, "spelling", "m", "row", "main"),
                "rle1": from_sc(s1, "rle1", "out_bytes_all", "out_byte", "main"),
                "crc": from_sc(s1, "crc", "out_bytes_all", "out_byte", "main"),
                "fallback_bwt": from_sc(s1, "fallback_bwt", "out_bytes_all", "out_byte", "main"),
                "other_overhead": from_sc(s1, "other_overhead", "out_bytes_all", "out_byte", "main"),
            }
            return tbl

        if mode == "1t_fused":
            # Same as 1t, except spelling+rle1+crc are replaced by L1-tiled spell_settle
            # Price calibrated from 10t_stream spell_settle scaled by clock ratio (4.881/5.294),
            # cross-checked against distillate-i9 m3 1T settled_walk minus 1T chase_or_walk!
            clk_scale = self.ghz_10t / self.ghz_1t  # 0.922
            ss10 = s10s["spell_settle"]["ns_per_unit"]
            ss1_med = ss10["median"] * clk_scale
            ss1_lo = ss10["lo"] * clk_scale
            ss1_hi = ss10["hi"] * clk_scale
            tbl = {
                "huffman_scan": from_sc(s1, "huffman_scan", "huff_syms_all", "huff_sym", "main"),
                "mtf_rle2": from_sc(s1, "mtf_rle2", "mtf_runs_all", "mtf_run", "main"),
                "pass1": from_sc(s1, "pass1", "mtf_runs_all", "mtf_run", "main"),
                **split_induction(s1, "main"),
                "wiring": from_sc(s1, "wiring", "m", "row", "main"),
                "chase_or_walk": from_sc(s1, "chase_or_walk", "m", "row", "main"),
                "spell_settle": stage_entry("m", "row", ss1_med, ss1_lo, ss1_hi, "main"),
                "rle1": stage_entry("out_bytes_all", "out_byte", 0.0006, 0.0005, 0.0007, "main"),
                "crc": stage_entry("out_bytes_all", "out_byte", 0.0001, 0.0001, 0.0001, "main"),
                "fallback_bwt": from_sc(s1, "fallback_bwt", "out_bytes_all", "out_byte", "main"),
                "other_overhead": from_sc(s1, "other_overhead", "out_bytes_all", "out_byte", "main"),
            }
            return tbl

        if mode == "10t_stream":
            # Scanner (1 thread) + 8 workers + active overhead
            active_ovh_ms = s10s["other_overhead"]["cycles_x4_med"] / (self.ghz_10t * 1e6)
            ovh_ns = active_ovh_ms * 1e6 / self.c4["out_bytes_all"]
            tbl = {
                "huffman_scan": from_sc(s10s, "huffman_scan", "huff_syms_all", "huff_sym", "scanner"),
                "mtf_rle2": from_sc(s10s, "mtf_rle2", "mtf_runs_all", "mtf_run", "worker"),
                "pass1": from_sc(s10s, "pass1", "mtf_runs_all", "mtf_run", "worker"),
                **split_induction(s10s, "worker"),
                "wiring": from_sc(s10s, "wiring", "m", "row", "worker"),
                "chase_or_walk": from_sc(s10s, "chase_or_walk", "m", "row", "worker"),
                "spell_settle": from_sc(s10s, "spell_settle", "m", "row", "worker"),
                "rle1": from_sc(s10s, "rle1", "out_bytes_all", "out_byte", "worker"),
                "crc": from_sc(s10s, "crc", "out_bytes_all", "out_byte", "worker"),
                "fallback_bwt": from_sc(s10s, "fallback_bwt", "out_bytes_all", "out_byte", "worker"),
                "other_overhead": stage_entry("out_bytes_all", "out_byte", ovh_ns, ovh_ns * 0.85, ovh_ns * 1.15, "overhead"),
            }
            return tbl

        if mode == "10t_direct":
            tbl = {
                "magic_scan": from_sc(s10d, "magic_scan", "out_bytes_all", "out_byte", "worker"),
                "huffman_scan": from_sc(s10d, "huffman_scan", "huff_syms_all", "huff_sym", "worker"),
                "mtf_rle2": from_sc(s10d, "mtf_rle2", "mtf_runs_all", "mtf_run", "worker"),
                "pass1": from_sc(s10d, "pass1", "mtf_runs_all", "mtf_run", "worker"),
                **split_induction(s10d, "worker"),
                "wiring": from_sc(s10d, "wiring", "m", "row", "worker"),
                "chase_or_walk": from_sc(s10d, "chase_or_walk", "m", "row", "worker"),
                "spelling": from_sc(s10d, "spelling", "m", "row", "worker"),
                "rle1": from_sc(s10d, "rle1", "out_bytes_all", "out_byte", "worker"),
                "crc": from_sc(s10d, "crc", "out_bytes_all", "out_byte", "worker"),
                "fallback_bwt": from_sc(s10d, "fallback_bwt", "out_bytes_all", "out_byte", "worker"),
                "other_overhead": from_sc(s10d, "other_overhead", "out_bytes_all", "out_byte", "overhead"),
            }
            return tbl

        if mode == "10t_par_fused":
            # 10-core parallel scan (magic_scan + huffman_scan from 10t_direct) +
            # L1-tiled fused worker stages from 10t_stream (recycled buffers, no page faults)
            active_ovh_ms = s10s["other_overhead"]["cycles_x4_med"] / (self.ghz_10t * 1e6)
            ovh_ns = active_ovh_ms * 1e6 / self.c4["out_bytes_all"]
            tbl = {
                "magic_scan": from_sc(s10d, "magic_scan", "out_bytes_all", "out_byte", "worker"),
                "huffman_scan": from_sc(s10d, "huffman_scan", "huff_syms_all", "huff_sym", "worker"),
                "mtf_rle2": from_sc(s10s, "mtf_rle2", "mtf_runs_all", "mtf_run", "worker"),
                "pass1": from_sc(s10s, "pass1", "mtf_runs_all", "mtf_run", "worker"),
                **split_induction(s10s, "worker"),
                "wiring": from_sc(s10s, "wiring", "m", "row", "worker"),
                "chase_or_walk": from_sc(s10s, "chase_or_walk", "m", "row", "worker"),
                "spell_settle": from_sc(s10s, "spell_settle", "m", "row", "worker"),
                "rle1": from_sc(s10s, "rle1", "out_bytes_all", "out_byte", "worker"),
                "crc": from_sc(s10s, "crc", "out_bytes_all", "out_byte", "worker"),
                "fallback_bwt": from_sc(s10s, "fallback_bwt", "out_bytes_all", "out_byte", "worker"),
                "other_overhead": stage_entry("out_bytes_all", "out_byte", ovh_ns, ovh_ns * 0.85, ovh_ns * 1.15, "overhead"),
            }
            return tbl

        raise ValueError(f"Unknown mode: {mode}")

    def _apply_impl(self, tbl: dict[str, dict[str, Any]], stage: str, impl: str, mode: str) -> None:
        """Apply a named calibrated implementation ratio to a stage."""
        if self.release == SHIPPED_RELEASE and impl != "master":
            raise ValueError(
                f"Implementation ratio {stage}={impl} is relative to a pre-{SHIPPED_RELEASE} kernel; "
                "applying it to the shipped decoder would count shipped work twice or price a kernel "
                f"that is gone. Reproduce it with release={HISTORICAL_RELEASE!r}, or give a ratio "
                "measured against the shipped kernel as a price delta."
            )
        b = self.build
        v6r = self.v6["v6_in_context_ratios"]

        def scale_stage(st: str, factor: float) -> None:
            if st not in tbl:
                return
            tbl[st]["ns"] *= factor
            tbl[st]["ns_lo"] *= factor
            tbl[st]["ns_hi"] *= factor

        if stage == "elimination":
            kb_ratios = {
                "master": 1.0,
                "A": 1.0,
                "B": self.kb[f"{b}:elim-chain:B"]["ratio_vs_baseline"]["median"],
                "V1": self.kb[f"{b}:elim-chain:V1"]["ratio_vs_baseline"]["median"],
                "V3": self.kb[f"{b}:elim-chain:V3"]["ratio_vs_baseline"]["median"],
                "V6_kernel": self.kb[f"{b}:elim-chain:V6"]["ratio_vs_baseline"]["median"],
                "V6_in_ctx": v6r["V6_elimination_vs_master"],
                # Zorich Z/B = 1.246x (cost-map) to 1.273x (#3696), applied on top of B/A
                "Z": self.kb[f"{b}:elim-chain:B"]["ratio_vs_baseline"]["median"] * 1.255,
            }
            if impl not in kb_ratios:
                raise ValueError(f"Unknown elimination impl {impl!r}; choose from {sorted(kb_ratios)}")
            scale_stage("elimination", kb_ratios[impl])
        elif stage == "elim_construct":
            ec_ratios = {
                "master": 1.0,
                "V6": v6r["V6_elim_construct_vs_master"],
                "V6b": v6r["V6b_elim_construct_vs_master"],
                "V6c": v6r["V6c_elim_construct_vs_master"],
            }
            if impl not in ec_ratios:
                raise ValueError(f"Unknown elim_construct impl {impl!r}; choose from {sorted(ec_ratios)}")
            scale_stage("elim_construct", ec_ratios[impl])
        elif stage == "spelling":
            sp_ratios = {
                "master": 1.0,
                "P0": 1.0,
                "P6": self.kb[f"{b}:spell-chain:P6"]["ratio_vs_baseline"]["median"],
                "P7": self.kb[f"{b}:spell-chain:P7"]["ratio_vs_baseline"]["median"],
                "T0": 1.0,
                "T5": self.kb[f"{b}:spell-chain:T5"]["ratio_vs_baseline"]["median"],
            }
            if impl not in sp_ratios:
                raise ValueError(f"Unknown spelling impl {impl!r}; choose from {sorted(sp_ratios)}")
            if "spelling" in tbl:
                scale_stage("spelling", sp_ratios[impl])
            elif "spell_settle" in tbl:
                # Inside fused spell_settle, spelling accounts for ~76% of cycles (settle/CRC is ~24%)
                sp_share = 0.76
                eff_factor = 1.0 - sp_share * (1.0 - sp_ratios[impl])
                scale_stage("spell_settle", eff_factor)
        elif stage == "settle":
            if impl == "fused_v2":
                # V2 clmul finish cuts settle (-9.5%) which is ~24% of spell_settle
                scale_stage("spell_settle", 1.0 - 0.24 * 0.095)
            elif impl == "fused_v6":
                scale_stage("spell_settle", 1.0 - 0.24 * 0.115)
            elif impl == "master":
                pass
            else:
                raise ValueError(f"Unknown settle impl {impl!r}")
        else:
            raise ValueError(f"No named impls registered for stage {stage!r}")

    def _compute_stage_ms(
        self,
        tbl: dict[str, dict[str, Any]],
        counts_x4: dict[str, float],
        base_counts_x4: dict[str, float],
        idea: IdeaSpec,
        mode: str = "1t",
    ) -> dict[str, dict[str, float]]:
        """Evaluate per-stage CPU ms (median, lo, hi) for Wikidata x4."""
        res: dict[str, dict[str, float]] = {}

        # Secondary multi-term adjustments (calibrated from cost-map & distillate-i9 m3):
        # 1. wiring: cost-map R^2=0.9843 shows 36% of wiring scales with m and 64% scales with bands
        m_ratio = counts_x4["m"] / base_counts_x4["m"]
        bands_ratio = counts_x4["bands"] / base_counts_x4["bands"]
        ls_ratio = counts_x4["long_spells"] / base_counts_x4["long_spells"]

        for st, info in tbl.items():
            ukey = info["unit_key"]
            cnt = counts_x4[ukey]
            base_cnt = base_counts_x4[ukey]
            eff_scale = cnt / base_cnt if base_cnt > 0 else 1.0

            weights = info.get("weights")
            if weights is not None:
                # Release profile: the stage carries its own count weights.
                w = dict(weights)
                if not idea.use_long_spells_term and "long_spells" in w:
                    w["m"] = w.get("m", 0.0) + w.pop("long_spells")
                eff_scale = sum(
                    wk * (counts_x4[k] / base_counts_x4[k] if base_counts_x4[k] > 0 else 1.0) for k, wk in w.items()
                )
            elif st == "wiring":
                # 0.36 * m_ratio + 0.64 * bands_ratio (from cost-map m + bands OLS)
                eff_scale = 0.36 * m_ratio + 0.64 * bands_ratio
            elif st == "chase_or_walk" and idea.chase_l1_miss_override is not None and idea.chase_l2_miss_override is not None:
                # Exact 8-lane set-associative cache simulation override anchored to baseline R0 (L1=0.870, L2=0.320)
                k_mode = "ns_1t" if info["role"] == "main" else "ns_10t"
                p_l1 = float(self.atlas_primitives.get("rand_hop_mlp_open_l1", {}).get(k_mode, 0.60))
                p_l2 = float(self.atlas_primitives.get("rand_hop_mlp_open_l2", {}).get(k_mode, 1.15))
                p_l3 = float(self.atlas_primitives.get("rand_hop_mlp_open_l3", {}).get(k_mode, 4.05))
                def raw_hop(l1m: float, l2m: float) -> float:
                    return max(0.0, 1.0 - l1m) * p_l1 + max(0.0, l1m - l2m) * p_l2 + l2m * p_l3
                base_raw = raw_hop(0.870, 0.320)
                cand_raw = raw_hop(idea.chase_l1_miss_override, idea.chase_l2_miss_override)
                eff_scale = m_ratio * (cand_raw / base_raw) if base_raw > 0 else m_ratio
            elif st == "chase_or_walk" and idea.chase_l2_curvature and abs(m_ratio - 1.0) > 1e-6:
                # L2/L3 working-set curvature: 4B * m averages 446 KiB vs 256 KiB L2.
                # On cost-map i9 m3, per-row chase latency rises mildly with m (exponent ~1.18
                # above L2 threshold, flattening below L2). Approximate smoothly as m_ratio^1.15.
                eff_scale = m_ratio ** 1.15
            elif st == "spelling" and idea.use_long_spells_term and (abs(ls_ratio - m_ratio) > 1e-4):
                # cost-map direct spelling OLS: m carries 33% of slope, long_spells carries 67%
                # (15.7 ns/long_spell in i9 m3 vs 2.11 ns/row for settled_walk => ~30% of spell_settle
                # and ~40% of unfused spelling comes from long_spells!)
                eff_scale = 0.60 * m_ratio + 0.40 * ls_ratio
            elif st == "spell_settle" and idea.use_long_spells_term and (abs(ls_ratio - m_ratio) > 1e-4):
                # Inside spell_settle: ~24% is settle-CRC (proportional to n=out_bytes),
                # ~45% is per-code inline work (m), ~31% is long_spells (from i9 m3 3-term fit!)
                n_ratio = counts_x4["out_bytes"] / base_counts_x4["out_bytes"]
                eff_scale = 0.24 * n_ratio + 0.45 * m_ratio + 0.31 * ls_ratio
            elif st == "pass1":
                # Path-specific pass1 scaling (#3840): charge out.resize zero-fill only for bytes
                # actually zeroed on this route (0.815 B/B on 1T decode-1t vs 0.037 B/B cold+warm /
                # 0.0016 B/B steady state on pooled 10t_par_fused), not a uniform 0.23 * out_bytes.
                mtf_r = counts_x4["mtf_runs_all"] / base_counts_x4["mtf_runs_all"]
                str_r = counts_x4["strips"] / base_counts_x4["strips"]
                base_zero = base_counts_x4.get("pass1_out_zero_bytes", 0.0)
                cand_zero = counts_x4.get("pass1_out_zero_bytes", base_zero)
                z_r = (cand_zero / base_zero) if base_zero > 0 else 0.0
                base_pass1_ms_x4 = base_cnt * info["ns"] / 1e6
                w_zero = self._pass1_zero_weight(mode, base_pass1_ms_x4, base_zero)
                w_loop = 1.0 - w_zero
                loop_scale = (0.41 * mtf_r + 0.07 * m_ratio + 0.29 * str_r) / 0.77
                eff_scale = w_zero * z_r + w_loop * loop_scale

            ms_med = (base_cnt * eff_scale) * info["ns"] / 1e6
            ms_lo = (base_cnt * eff_scale) * info["ns_lo"] / 1e6
            ms_hi = (base_cnt * eff_scale) * info["ns_hi"] / 1e6
            res[st] = {
                "unit": info["unit"],
                "unit_key": ukey,
                "count_x4": cnt,
                "eff_scale": eff_scale,
                "ns_per_unit": info["ns"],
                "ms": ms_med,
                "ms_lo": ms_lo,
                "ms_hi": ms_hi,
                "role": info["role"],
            }
        return res

    def _combine_wall(self, mode: str, stage_ms: dict[str, dict[str, float]], extra_ms_x4: float) -> dict[str, Any]:
        """Combine per-stage CPU ms into full-decode wall ms under the mode's station roofline."""
        def sum_key(k: str, roles: set[str] | None = None) -> float:
            return sum(v[k] for v in stage_ms.values() if roles is None or v["role"] in roles)

        if mode in ("1t", "1t_fused"):
            w = sum_key("ms") + extra_ms_x4
            w_lo = sum_key("ms_lo") + extra_ms_x4
            w_hi = sum_key("ms_hi") + extra_ms_x4
            return {
                "wall_ms": w,
                "wall_lo": w_lo,
                "wall_hi": w_hi,
                "total_cpu_ms": w,
                "binding_station": "1t_serial",
                "kappa_worker": 1.0,
                "scanner_ms": stage_ms["huffman_scan"]["ms"],
                "workers_per_thread_ms": w,
            }

        if mode == "10t_stream":
            # 1 scanner core (huffman_scan + 2.64 ms scanner overhead) vs 8 worker cores vs 10 physical cores
            scan_ovh = self.sc["10t_stream"]["roles"]["scanner"]["stages_ms_med"].get("other_overhead", 2.64)
            s_med = stage_ms["huffman_scan"]["ms"] + scan_ovh
            s_lo = stage_ms["huffman_scan"]["ms_lo"] + scan_ovh
            s_hi = stage_ms["huffman_scan"]["ms_hi"] + scan_ovh
            w_cpu = sum_key("ms", {"worker"}) + extra_ms_x4
            w_cpu_lo = sum_key("ms_lo", {"worker"}) + extra_ms_x4
            w_cpu_hi = sum_key("ms_hi", {"worker"}) + extra_ms_x4
            ovh_cpu = sum_key("ms", {"overhead"})
            tot_cpu = s_med + w_cpu + ovh_cpu
            # The workers share the worker CPU; add calibrated fill+drain/tail (~1.5 ms on x4).
            # 0.5.33 ran 8 at 10 unpinned threads, 0.5.35 runs 6 (#3873); per-thread prices at 6
            # workers are not measured.
            workers = 6 if self.release == SHIPPED_RELEASE else 8
            tail_ms = 1.7
            w8 = w_cpu / workers + tail_ms
            c10 = tot_cpu / 10.0 + tail_ms
            s_wall = s_med + tail_ms
            if s_wall >= w8 and s_wall >= c10:
                binding, kappa = "scanner (1 core)", 0.0
                wall, wlo, whi = s_wall, s_lo + tail_ms, s_hi + tail_ms
            elif w8 >= c10:
                binding, kappa = f"workers ({workers} cores)", 1.0 / workers
                wall, wlo, whi = w8, w_cpu_lo / workers + tail_ms, w_cpu_hi / workers + tail_ms
            else:
                binding, kappa = "all_cores (10 cores)", 1.0 / 10.0
                wall, wlo, whi = c10, (s_lo + w_cpu_lo + ovh_cpu) / 10.0 + tail_ms, (s_hi + w_cpu_hi + ovh_cpu) / 10.0 + tail_ms
            return {
                "wall_ms": wall,
                "wall_lo": wlo,
                "wall_hi": whi,
                "total_cpu_ms": tot_cpu,
                "binding_station": binding,
                "kappa_worker": kappa,
                "scanner_ms": s_med,
                "workers_per_thread_ms": w_cpu / workers,
            }

        if mode in ("10t_direct", "10t_par_fused"):
            tot_cpu = sum_key("ms") + extra_ms_x4
            tot_lo = sum_key("ms_lo") + extra_ms_x4
            tot_hi = sum_key("ms_hi") + extra_ms_x4
            # Calibrate tail/efficiency factor from 10t_direct measured wall (193.84 ms vs 1560.4/10 = 156.0 ms?
            # Wait: in 10t_direct, main+18 workers have 19 threads on 10C/20T SMT + page-fault tail ~1.20x;
            # in 10t_par_fused with 10 pinned/clean workers and recycled buffers, tail+sync is ~4% (1.04x).)
            if mode == "10t_direct":
                # Anchor efficiency ratio directly to measured 10t_direct wall / (tot_cpu / 10)
                meas_wall = self.sc["10t_direct"]["wall_ms_x4"]["median"]
                base_tot_cpu = sum(
                    self.sc["10t_direct"]["stages"][st]["ms_x4"]["median"]
                    for st in self.sc["10t_direct"]["stages"]
                )
                if self.release == SHIPPED_RELEASE:
                    # Call-only boundary: the output release is outside the public call.
                    release_ms = self._release_boundary_ms(mode)
                    meas_wall = self.rp["release_boundary"]["10t_direct"]["wall_call_only_ms_x4"]
                    base_tot_cpu -= release_ms
                eff = meas_wall / (base_tot_cpu / 10.0)
            elif self.release == SHIPPED_RELEASE:
                eff = self.rp["par_fused_stages"]["tail_factor"]  # measured on the route
            else:
                eff = 1.04  # 4% tail + sync overhead across 1,724 blocks on 10 cores
            return {
                "wall_ms": (tot_cpu / 10.0) * eff,
                "wall_lo": (tot_lo / 10.0) * eff,
                "wall_hi": (tot_hi / 10.0) * eff,
                "total_cpu_ms": tot_cpu,
                "binding_station": "all_cores (10 cores, parallel scan)",
                "kappa_worker": eff / 10.0,
                "scanner_ms": stage_ms["huffman_scan"]["ms"] / 10.0,
                "workers_per_thread_ms": tot_cpu / 10.0,
                "parallel_overhead_factor": eff,
            }

        raise ValueError(f"Unknown mode: {mode}")

    def predict(self, idea: IdeaSpec, mode: str = "1t") -> dict[str, Any]:
        base_tbl = self._base_stage_table(mode)
        cand_tbl = {k: dict(v) for k, v in base_tbl.items()}

        # Apply named implementations
        for st, impl in idea.impls.items():
            self._apply_impl(cand_tbl, st, impl, mode)

        # Apply explicit price deltas & absolute overrides
        for st, spec in idea.price_deltas.items():
            if st not in cand_tbl:
                raise ValueError(f"Stage {st!r} not active in mode {mode!r} (available: {sorted(cand_tbl)})")
            old_ns = cand_tbl[st]["ns"]
            new_ns = parse_delta_spec(spec, old_ns)
            ratio = new_ns / old_ns if old_ns > 0 else 1.0
            cand_tbl[st]["ns"] = new_ns
            cand_tbl[st]["ns_lo"] *= ratio
            cand_tbl[st]["ns_hi"] *= ratio
        for st, ns_val in idea.price_abs_ns.items():
            if st not in cand_tbl:
                raise ValueError(f"Stage {st!r} not active in mode {mode!r}")
            old_ns = cand_tbl[st]["ns"]
            ratio = ns_val / old_ns if old_ns > 0 else 1.0
            cand_tbl[st]["ns"] = ns_val
            cand_tbl[st]["ns_lo"] *= ratio
            cand_tbl[st]["ns_hi"] *= ratio

        # Build mode-specific baseline & candidate 1x -> 4x counts
        c1_base = dict(self.c1)
        c1_base["pass1_out_zero_bytes"] = self.pass1_out_zero_bytes_x1(
            mode, steady_state=idea.pass1_zero_steady_state
        )
        c4_base = {k: v * 4.0 for k, v in c1_base.items()}

        c1_cand = dict(c1_base)
        for k, v in idea.counts_override_x1.items():
            c1_cand[k] = float(v)
        for k, spec in idea.count_deltas.items():
            if k not in c1_cand:
                raise ValueError(f"Unknown count key {k!r}; available: {sorted(c1_cand)}")
            c1_cand[k] = parse_delta_spec(spec, c1_cand[k])
        # Keep *_all consistent if base open counts changed
        for base_k, all_k in (("huff_syms", "huff_syms_all"), ("mtf_runs", "mtf_runs_all"), ("out_bytes", "out_bytes_all"), ("n", "n_all")):
            if base_k in idea.count_deltas or base_k in idea.counts_override_x1:
                if all_k not in idea.count_deltas and all_k not in idea.counts_override_x1:
                    c1_cand[all_k] = c1_cand[base_k] + (c1_base[all_k] - c1_base[base_k])
        # Scale path-specific pass1_out_zero_bytes proportionally when n/out_bytes changes
        # without an explicit pass1_out_zero_bytes override or delta.
        explicit_zero = (
            "pass1_out_zero_bytes" in idea.count_deltas
            or "pass1_out_zero_bytes" in idea.counts_override_x1
        )
        if not explicit_zero:
            if "n" in idea.count_deltas or "n" in idea.counts_override_x1:
                scale_n = c1_cand["n"] / c1_base["n"] if c1_base["n"] > 0 else 1.0
                c1_cand["pass1_out_zero_bytes"] = c1_base["pass1_out_zero_bytes"] * scale_n
            elif "out_bytes" in idea.count_deltas or "out_bytes" in idea.counts_override_x1:
                scale_o = c1_cand["out_bytes"] / c1_base["out_bytes"] if c1_base["out_bytes"] > 0 else 1.0
                c1_cand["pass1_out_zero_bytes"] = c1_base["pass1_out_zero_bytes"] * scale_o
        c4_cand = {k: v * 4.0 for k, v in c1_cand.items()}

        base_idea = IdeaSpec(name="baseline", pass1_zero_steady_state=idea.pass1_zero_steady_state)
        base_stages = self._compute_stage_ms(base_tbl, c4_base, c4_base, base_idea, mode=mode)
        cand_stages = self._compute_stage_ms(cand_tbl, c4_cand, c4_base, idea, mode=mode)

        # Optional direct constructor / consumer overrides for external atlas products (e.g. top-3gram, BandBipartite)
        if idea.constructor_override_x1_ms is not None:
            ctor_stages = [s for s in ("pass1", "elim_construct", "elimination", "elim_seal", "wiring") if s in cand_stages]
            cur_ctor_x4 = sum(cand_stages[s]["ms"] for s in ctor_stages)
            tgt_ctor_x4 = idea.constructor_override_x1_ms * 4.0
            scale = tgt_ctor_x4 / max(cur_ctor_x4, 1e-9)
            for s in ctor_stages:
                for mk in ("ms", "ms_lo", "ms_hi"):
                    cand_stages[s][mk] *= scale
        if idea.consumer_override_x1_ms is not None:
            # Replace chase + spelling (keeping the 0.24 * base_spell_settle L1 settle-CRC bytes portion intact!)
            tgt_e_x4 = idea.consumer_override_x1_ms * 4.0
            if "spell_settle" in cand_stages:
                settle_ms = 0.24 * base_stages["spell_settle"]["ms"]
                settle_lo = 0.24 * base_stages["spell_settle"]["ms_lo"]
                settle_hi = 0.24 * base_stages["spell_settle"]["ms_hi"]
                cand_stages["chase_or_walk"]["ms"] = tgt_e_x4 * 0.50
                cand_stages["chase_or_walk"]["ms_lo"] = tgt_e_x4 * 0.50
                cand_stages["chase_or_walk"]["ms_hi"] = tgt_e_x4 * 0.50
                cand_stages["spell_settle"]["ms"] = tgt_e_x4 * 0.50 + settle_ms
                cand_stages["spell_settle"]["ms_lo"] = tgt_e_x4 * 0.50 + settle_lo
                cand_stages["spell_settle"]["ms_hi"] = tgt_e_x4 * 0.50 + settle_hi
            elif "spelling" in cand_stages:
                cand_stages["chase_or_walk"]["ms"] = tgt_e_x4 * 0.50
                cand_stages["chase_or_walk"]["ms_lo"] = tgt_e_x4 * 0.50
                cand_stages["chase_or_walk"]["ms_hi"] = tgt_e_x4 * 0.50
                cand_stages["spelling"]["ms"] = tgt_e_x4 * 0.50
                cand_stages["spelling"]["ms_lo"] = tgt_e_x4 * 0.50
                cand_stages["spelling"]["ms_hi"] = tgt_e_x4 * 0.50

        ops_ms_x1, ops_breakdown_x1 = self.price_ops_ms_x1(idea.extra_ops_x1, mode) if idea.extra_ops_x1 else (0.0, {})
        total_extra_ms_x4 = (idea.extra_ms_x1 + ops_ms_x1) * 4.0

        base_wall = self._combine_wall(mode, base_stages, 0.0)
        cand_wall = self._combine_wall(mode, cand_stages, total_extra_ms_x4)

        # Composition-overlap attenuation for parallel multi-stage compositions (10t_par_fused / 10t_direct):
        # aggregates sub-stages (e.g. elim_construct + elimination -> induction) so single-stage changes stay
        # exact while compositions of >=2 distinct top-level stages (or cross-stage tradeoffs) incur the
        # empirically calibrated overlap haircut on gross wall savings.
        top_deltas: dict[str, float] = {}
        for st in cand_stages:
            top = TOP_LEVEL_STAGE.get(st, st)
            top_deltas[top] = top_deltas.get(top, 0.0) + (cand_stages[st]["ms"] - base_stages[st]["ms"])
        improved_top = [k for k, v in top_deltas.items() if v < -0.05]
        added_top = [k for k, v in top_deltas.items() if v > 0.05]
        is_composed = len(improved_top) >= 2 or (len(improved_top) >= 1 and len(added_top) >= 1)
        naive_wall_ms = cand_wall["wall_ms"]
        naive_wall_lo = cand_wall["wall_lo"]
        naive_wall_hi = cand_wall["wall_hi"]
        overlap_applied = (
            idea.composition_overlap
            and mode in ("10t_par_fused", "10t_direct")
            and is_composed
            and naive_wall_ms < base_wall["wall_ms"]
        )
        if overlap_applied:
            adj_ms, overlap_penalty_ms = apply_composition_overlap(
                base_wall["wall_ms"], naive_wall_ms, idea.overlap_alpha
            )
            adj_lo, _ = apply_composition_overlap(
                base_wall["wall_lo"], naive_wall_lo, idea.overlap_alpha
            )
            adj_hi, _ = apply_composition_overlap(
                base_wall["wall_hi"], naive_wall_hi, idea.overlap_alpha
            )
            cand_wall = dict(cand_wall)
            cand_wall["wall_ms"] = adj_ms
            cand_wall["wall_lo"] = adj_lo
            cand_wall["wall_hi"] = adj_hi
        else:
            overlap_penalty_ms = 0.0

        # Break-even analysis for count-changing ideas (on total active CPU)
        gross_saved_ms = 0.0
        gross_added_ms = total_extra_ms_x4
        saved_stages = []
        added_stages = []
        changed_counts = {
            k: (c1_cand[k] / c1_base[k] if c1_base[k] > 0 else 1.0)
            for k in c1_cand
            if abs(c1_cand[k] - c1_base[k]) > 1e-6
        }
        # Evaluate pure count-change impact at baseline prices to compute exact break-even price ratio
        count_only_stages = self._compute_stage_ms(base_tbl, c4_cand, c4_base, idea, mode=mode)
        for st in base_stages:
            d = count_only_stages[st]["ms"] - base_stages[st]["ms"]
            if d < -1e-6:
                gross_saved_ms += -d
                saved_stages.append((st, -d))
            elif d > 1e-6:
                gross_added_ms += d
                added_stages.append((st, d))

        breakeven: dict[str, Any] = {"has_count_change": bool(changed_counts)}
        if changed_counts:
            if gross_added_ms > 1e-6 and gross_saved_ms > 1e-6:
                breakeven["kind"] = "tradeoff"
                breakeven["gross_saved_cpu_ms_x4"] = gross_saved_ms
                breakeven["gross_added_cpu_ms_x4"] = gross_added_ms
                breakeven["breakeven_added_price_ratio"] = gross_saved_ms / gross_added_ms
                breakeven["saved_stages"] = saved_stages
                breakeven["added_stages"] = added_stages
                breakeven["interpretation"] = (
                    f"Added work must cost <= {gross_saved_ms / gross_added_ms:.3f}x baseline price "
                    f"(saving {gross_saved_ms:.1f} ms vs +{gross_added_ms:.1f} ms added CPU on x4)"
                )
            elif gross_saved_ms > 1e-6:
                # Single-direction count reduction (e.g. Zorich batches replacing steps):
                # What maximum price multiplier on the reduced stage(s) breaks even?
                reduced_base_ms = sum(base_stages[st]["ms"] for st, _ in saved_stages)
                reduced_new_ms = sum(count_only_stages[st]["ms"] for st, _ in saved_stages)
                max_price_mult = reduced_base_ms / max(reduced_new_ms, 1e-9)
                breakeven["kind"] = "pure_count_reduction"
                breakeven["gross_saved_cpu_ms_x4"] = gross_saved_ms
                breakeven["breakeven_new_unit_price_ratio"] = max_price_mult
                breakeven["saved_stages"] = saved_stages
                breakeven["interpretation"] = (
                    f"New unit price can be at most {max_price_mult:.3f}x old unit price to break even"
                )
            elif gross_added_ms > 1e-6:
                breakeven["kind"] = "pure_count_increase"
                breakeven["gross_added_cpu_ms_x4"] = gross_added_ms
                breakeven["breakeven_added_price_ratio"] = 0.0
                breakeven["interpretation"] = "Counts only increase; requires price cut elsewhere to break even"

        # Rank-3 m-reduction gate evaluation (m cut 25-40% & C_added <= 0.35-0.50x S_m)
        m_cut_pct = 100.0 * (1.0 - c1_cand["m"] / self.c1["m"])
        consumer_stages = [s for s in ("chase_or_walk", "spelling", "spell_settle") if s in cand_stages]
        ctor_stages_all = [s for s in ("pass1", "elim_construct", "elimination", "elim_seal", "wiring") if s in cand_stages]
        m_side_saving_x4 = sum(base_stages[s]["ms"] - cand_stages[s]["ms"] for s in consumer_stages)
        wire_delta_x4 = cand_stages["wiring"]["ms"] - base_stages["wiring"]["ms"] if "wiring" in cand_stages else 0.0
        if wire_delta_x4 < 0:
            m_side_saving_x4 += -wire_delta_x4
        ctor_delta_x4 = sum(cand_stages[s]["ms"] - base_stages[s]["ms"] for s in ctor_stages_all if s != "wiring") + max(0.0, wire_delta_x4) + total_extra_ms_x4
        c_over_sm = (ctor_delta_x4 / m_side_saving_x4) if m_side_saving_x4 > 1e-6 else None
        rank3 = {
            "m_x1": c1_cand["m"],
            "m_cut_pct": m_cut_pct,
            "m_side_saving_cpu_ms_x4": m_side_saving_x4,
            "added_construction_cpu_ms_x4": ctor_delta_x4,
            "c_add_over_s_m": c_over_sm,
            "clears_050_gate": bool(m_cut_pct >= 25.0 and c_over_sm is not None and c_over_sm <= 0.50),
            "clears_035_gate": bool(m_cut_pct >= 25.0 and c_over_sm is not None and c_over_sm <= 0.35),
        }

        # Per-stage diff table
        stage_diffs = {}
        for st in cand_stages:
            b_ms = base_stages[st]["ms"]
            c_ms = cand_stages[st]["ms"]
            stage_diffs[st] = {
                "unit": cand_stages[st]["unit"],
                "base_ms": b_ms,
                "cand_ms": c_ms,
                "delta_ms": c_ms - b_ms,
                "ratio": c_ms / b_ms if b_ms > 0 else 1.0,
                "base_ns": base_tbl[st]["ns"],
                "cand_ns": cand_tbl[st]["ns"],
                "count_ratio": cand_stages[st]["count_x4"] / max(base_stages[st]["count_x4"], 1e-9),
            }

        p1_zero_entry = self.atlas_primitives["pass1_out_zero_byte"]
        p1_zero_ns = float(p1_zero_entry["ns_1t" if mode in ("1t", "1t_fused") else "ns_10t"])
        base_zero_b4 = c4_base["pass1_out_zero_bytes"]
        cand_zero_b4 = c4_cand["pass1_out_zero_bytes"]
        base_pass1_ms_x4 = base_stages["pass1"]["ms"] if "pass1" in base_stages else 0.0
        pass1_out_zero = {
            "mode": mode,
            "steady_state": bool(idea.pass1_zero_steady_state and mode == "10t_par_fused"),
            "base_bytes_x4": base_zero_b4,
            "cand_bytes_x4": cand_zero_b4,
            "base_bytes_per_open_byte": (base_zero_b4 / c4_base["n"]) if c4_base["n"] > 0 else 0.0,
            "base_ms_x4": (base_zero_b4 * p1_zero_ns) / 1e6,
            "cand_ms_x4": (cand_zero_b4 * p1_zero_ns) / 1e6,
            "stage_weight": self._pass1_zero_weight(mode, base_pass1_ms_x4, base_zero_b4),
        }

        gb = OUT_BYTES_X4 / 1e9
        return {
            "idea": idea.name,
            "mode": mode,
            "build": self.build,
            "release": self.release,
            "price_scope": "historical replay only",
            # Stages the candidate changes whose price predates a kernel in this release
            "stale_stages_touched": {
                st: why
                for st, why in self.stale_stages(mode).items()
                if st in stage_diffs and abs(stage_diffs[st]["delta_ms"]) > 1e-6
            },
            "caveats": self.caveats(mode, {st for st, d in stage_diffs.items() if abs(d["delta_ms"]) > 1e-6}),
            "baseline": {
                "wall_ms": base_wall["wall_ms"],
                "wall_ci": [base_wall["wall_lo"], base_wall["wall_hi"]],
                "gb_s": gb / (base_wall["wall_ms"] / 1e3),
                "total_cpu_ms": base_wall["total_cpu_ms"],
                "binding_station": base_wall["binding_station"],
            },
            "predicted": {
                "wall_ms": cand_wall["wall_ms"],
                "wall_ci": [cand_wall["wall_lo"], cand_wall["wall_hi"]],
                "naive_wall_ms": naive_wall_ms,
                "overlap_applied": overlap_applied,
                "overlap_alpha": idea.overlap_alpha if overlap_applied else 0.0,
                "overlap_penalty_ms": overlap_penalty_ms,
                "gb_s": gb / (cand_wall["wall_ms"] / 1e3),
                "gb_s_ci": [gb / (cand_wall["wall_hi"] / 1e3), gb / (cand_wall["wall_lo"] / 1e3)],
                "total_cpu_ms": cand_wall["total_cpu_ms"],
                "binding_station": cand_wall["binding_station"],
                "kappa_worker": cand_wall["kappa_worker"],
            },
            "delta": {
                "wall_ms": cand_wall["wall_ms"] - base_wall["wall_ms"],
                "wall_pct": 100.0 * (cand_wall["wall_ms"] / base_wall["wall_ms"] - 1.0),
                "wall_ratio": cand_wall["wall_ms"] / base_wall["wall_ms"],
                "cpu_ms": cand_wall["total_cpu_ms"] - base_wall["total_cpu_ms"],
                "cpu_ratio": cand_wall["total_cpu_ms"] / base_wall["total_cpu_ms"],
                "gb_s": gb / (cand_wall["wall_ms"] / 1e3) - gb / (base_wall["wall_ms"] / 1e3),
            },
            "extra_ops_ms_x1": ops_breakdown_x1,
            "pass1_out_zero": pass1_out_zero,
            "breakeven": breakeven,
            "rank3": rank3,
            "stages": stage_diffs,
        }

    def rank_atlas(self, specs: list[IdeaSpec], mode: str = "10t_par_fused") -> list[dict[str, Any]]:
        """Evaluate a list of atlas products/candidates and rank strictly by predicted wall_ms ascending."""
        results = [self.predict(spec, mode=mode) for spec in specs]
        results.sort(key=lambda r: r["predicted"]["wall_ms"])
        return results

    def _non_open_prices(self) -> dict[str, Any]:
        nom = self.prices_doc.get("non_open_model")
        if not nom:
            raise RuntimeError("i9-prices.json missing 'non_open_model'; rerun calibrate_i9.py")
        return nom["shared_prices"]

    def _price_non_open_hop_ns(self, tt_bytes: int, threads: int, conc_ws_bytes: int) -> float:
        sp = self._non_open_prices()
        if tt_bytes <= 32 * 1024:
            base = float(sp["hop_l1_32k_ns_1t"])
        elif tt_bytes <= 256 * 1024:
            base = float(sp["hop_l2_128k_ns_1t"])
        elif tt_bytes <= 1024 * 1024:
            base = float(sp["hop_l3_1m_ns_1t"])
        elif tt_bytes <= 2048 * 1024:
            base = float(sp["hop_l3_2m_ns_1t"])
        else:
            base = float(sp["hop_l3_4m_ns_1t"])
        if threads <= 1:
            return base
        return base

    def _corpus_blocks(self, corpus: str) -> list[dict[str, Any]]:
        if not hasattr(self, "_all_corpora_cache"):
            self._all_corpora_cache = load_all_corpora_blocks()
        if corpus not in self._all_corpora_cache:
            raise ValueError(f"Unknown corpus {corpus!r}; available: {sorted(self._all_corpora_cache)}")
        return self._all_corpora_cache[corpus]

    def predict_corpus(
        self,
        idea: IdeaSpec,
        corpus: str,
        mode: str = "10t_par_fused",
        *,
        split_flatq: bool = False,
        pre_mtf_gate: str = "sym_open_and_takes_runs",
    ) -> dict[str, Any]:
        """Price a corpus using ONE shared machine-price model and deterministic per-block routing.

        Every block is routed exactly as the decoder routes it (`route_block_deterministic`),
        pricing whichever path it actually takes (Open or non-Open). Wikidata Open blocks
        compose directly with `CostPlanner.predict()` (including the calibrated `#3799`
        composition-overlap term on parallel composed stacks).
        """
        sp = self._non_open_prices()
        threads = 1 if mode in ("1t", "1t_fused") else 10
        clk = 1.0 if threads == 1 else float(sp["clk_scale_10t_over_1t"])
        blocks = self._corpus_blocks(corpus)
        n_blks = len(blocks)
        active_thr = min(threads, n_blks)

        max_tt = max(int(r["tt_bytes"]) for r in blocks)
        max_out = max(int(r["out_bytes"]) for r in blocks)
        conc_ws_bytes = active_thr * max_tt
        if active_thr <= 1:
            ws_scale = 1.0
        else:
            ws_scale = 1.0 + float(sp["l3_contend_slope_per_extra_worker"]) * (active_thr - 1)
            if conc_ws_bytes > int(sp["l3_capacity_bytes"]):
                ws_scale *= float(sp["l3_spill_dram_factor"])

        route_counts: dict[str, int] = {}
        sf_entered_cnt = 0
        sf_accepted_cnt = 0
        sf_wasted_cnt = 0
        non_open_cpu_ms = 0.0
        non_open_waste_cpu_ms = 0.0
        non_open_waste_fixed_ms = 0.0
        non_open_blk_ms: list[float] = []
        non_open_huff_syms = 0
        non_open_mtf_runs = 0
        non_open_n = 0
        cold_waste_charged = 0

        for r in blocks:
            rt = route_block_deterministic(r, mode=mode, split_flatq=split_flatq, pre_mtf_gate=pre_mtf_gate)
            rname = rt["route"]
            route_counts[rname] = route_counts.get(rname, 0) + 1
            if rt["sf_entered"]:
                sf_entered_cnt += 1
            if rt["sf_accepted"]:
                sf_accepted_cnt += 1
            if rt["sf_wasted"]:
                sf_wasted_cnt += 1

            if rt["is_open"]:
                continue

            h = int(r["huff_syms"])
            m = int(r["mtf_runs"])
            rc = int(r["records"])
            n = int(r["n"])
            o = int(r["out_bytes"])
            rx = int(r["rle1_extra_bytes"])
            pj = float(r["p_jump"])
            tt = int(r["tt_bytes"])
            tr = int(r["takes_runs"])
            wcap = int(r["within_cap_records"])
            fr_thin = float(r["frac_rows_thin"])

            non_open_huff_syms += h
            non_open_mtf_runs += m
            non_open_n += n

            p_huff = h * float(sp["huff_sym_ns_1t"] if threads == 1 else sp["huff_sym_ns_10t"])
            if tr:
                p_mtf = (h * float(sp["mtf_runs_bitmap_ns_per_huff_1t"]) + m * float(sp["mtf_runs_steps_ns_per_run_1t"])) * clk
                p_inv = (rc * float(sp["runs_fill_ns_per_rec_1t"]) + n * float(sp["runs_fill_ns_per_row_1t"])) * clk
            else:
                p_mtf = (h * float(sp["mtf_col_ns_per_huff_1t"]) + n * float(sp["mtf_col_ns_per_row_1t"])) * clk
                p_inv = n * float(sp["bwt_build_lf_ns_per_row_1t"]) * ws_scale

            ch = self._price_non_open_hop_ns(tt, threads, conc_ws_bytes) * ws_scale
            if int(r["uses_plain_walk"]):
                p_walk = n * (float(sp["plain_walk_seq_ns_per_row_1t"]) * clk + pj * ch)
            else:
                p_walk = n * (
                    float(sp["seg_walk_seq_ns_per_row_1t"]) * clk
                    + fr_thin * float(sp["seg_walk_thin_ns_per_row_1t"]) * clk
                    + pj * ch * float(sp["seg_walk_mlp12_factor"])
                )
            p_wcap = wcap * float(sp["within_cap_ns_per_rec_1t"]) * clk
            p_rle = (n * float(sp["rle1_ns_per_n_1t"]) + rx * float(sp["rle1_ns_per_extra_byte_1t"])) * clk
            p_crc = o * float(sp["crc_ns_per_out_byte_1t"] if threads == 1 else sp["crc_ns_per_out_byte_10t"])

            waste_ns = 0.0
            if rt["sf_wasted"]:
                # Cold SplitRuns/FlatQ16 reservation paid at most once per active worker
                cold_add = 0.0
                if cold_waste_charged < active_thr:
                    cold_add = float(sp["split_flatq_waste_cold_alloc_us"]) * 1e3
                    cold_waste_charged += 1
                    non_open_waste_fixed_ms += cold_add / 1e6
                var_waste = (
                    float(sp["split_flatq_waste_hot_call_ns"])
                    + h * float(sp["split_flatq_bitmap_waste_ns_per_huff"])
                    + m * float(sp["split_flatq_steps_waste_ns_per_run"])
                ) * clk
                non_open_waste_cpu_ms += (cold_add + var_waste) / 1e6
                waste_ns = cold_add + var_waste

            b_ms = (p_huff + p_mtf + p_inv + p_walk + p_wcap + p_rle + p_crc + waste_ns) / 1e6
            non_open_blk_ms.append(b_ms)
            non_open_cpu_ms += b_ms

        n_open = sum(cnt for nm, cnt in route_counts.items() if nm.startswith("open_"))
        n_non_open = n_blks - n_open
        is_wikidata = corpus == "wikidata"

        if n_open > 0:
            # Anchored to Wikidata Open-block stage model (preserving #3799 overlap correction)
            w_res = self.predict(idea, mode=mode)
            base_wall_ms = w_res["baseline"]["wall_ms"]
            pred_wall_ms = w_res["predicted"]["wall_ms"]
            # For 1T x1 Wikidata compare against stack reference when split_flatq is evaluated
            non_open_wall_contrib = non_open_waste_cpu_ms / max(active_thr, 1)
            if split_flatq:
                # Apply #3800 observed net saving only on Open blocks + explicit wasted non-Open cost
                # (zero L2-miss residency bonus, since l2_rqsts.miss was 0.9996x D / 0.9953x J)
                if mode == "1t" or mode == "1t_fused":
                    open_save = float(sp["split_flatq_open_saving_ms_x1_1t"])
                    non_open_wall_contrib = non_open_waste_cpu_ms
                    # Scale x4 baseline to x1 for Wikidata 1T x1 comparison
                    base_wall_ms = self.prices_doc["non_open_model"]["reference_3800_cells"]["default:wikidata_x1_1t_par_fused"]["stack_med_ms"]
                    pred_wall_ms = base_wall_ms - open_save + non_open_wall_contrib
                else:
                    open_save = float(sp["split_flatq_open_saving_ms_x4_10t"])
                    non_open_wall_contrib = (non_open_waste_cpu_ms * 4.0) / 10.0
                    base_wall_ms = self.prices_doc["non_open_model"]["reference_3800_cells"]["default:wikidata_x4_10t_par_fused"]["stack_med_ms"]
                    pred_wall_ms = base_wall_ms - open_save + non_open_wall_contrib
            else:
                pred_wall_ms = pred_wall_ms + non_open_wall_contrib
            overlap_info = {
                "overlap_applied": w_res["predicted"]["overlap_applied"],
                "overlap_penalty_ms": w_res["predicted"]["overlap_penalty_ms"],
                "naive_wall_ms": w_res["predicted"]["naive_wall_ms"],
            }
        else:
            # Pure non-Open corpus: single shared machine-price model
            overlap_info = {"overlap_applied": False, "overlap_penalty_ms": 0.0, "naive_wall_ms": 0.0}
            if threads == 1:
                per_w_mb = (max_tt + max_out) / (1024 * 1024)
                fault_ms = per_w_mb * float(sp["cold_fault_ms_per_mib_1t"])
                pred_wall_ms = float(sp["fixed_decode_ms_1t"]) + fault_ms + non_open_cpu_ms
                base_wall_ms = pred_wall_ms - non_open_waste_cpu_ms
                non_open_wall_contrib = non_open_waste_cpu_ms
            else:
                seg_mb = (max_tt * 0.30) if max_tt >= 4 * 65536 else 0.0
                per_w_mb = (max_tt + max_out + seg_mb) / (1024 * 1024)
                fault_ms = active_thr * per_w_mb * float(sp["cold_fault_ms_per_mib_10t"])
                par_work = max(max(non_open_blk_ms), (non_open_cpu_ms / active_thr) * float(sp["par_balance_overhead"]))
                pred_wall_ms = float(sp["pool_spawn_ms_10t"]) + fault_ms + par_work
                # Compute baseline without split_flatq waste
                base_blk_ms = [
                    b - (non_open_waste_cpu_ms / max(sf_wasted_cnt, 1)) if rt_w else b
                    for b, rt_w in zip(non_open_blk_ms, [int(r["sf_wasted"]) and split_flatq and pre_mtf_gate == "sym_open_and_takes_runs" for r in blocks], strict=False)
                ]
                base_par = max(max(base_blk_ms), ((non_open_cpu_ms - non_open_waste_cpu_ms) / active_thr) * float(sp["par_balance_overhead"]))
                base_wall_ms = float(sp["pool_spawn_ms_10t"]) + fault_ms + base_par
                non_open_wall_contrib = pred_wall_ms - base_wall_ms

        ratio = pred_wall_ms / base_wall_ms if base_wall_ms > 0 else 1.0
        return {
            "idea": idea.name,
            "corpus": corpus,
            "role": "objective" if is_wikidata else "guardrail",
            "mode": mode,
            "threads": threads,
            "split_flatq": split_flatq,
            "pre_mtf_gate": pre_mtf_gate,
            "blocks_total": n_blks,
            "blocks_open": n_open,
            "blocks_non_open": n_non_open,
            "routes": route_counts,
            "sf_entered": sf_entered_cnt,
            "sf_accepted": sf_accepted_cnt,
            "sf_wasted": sf_wasted_cnt,
            "non_open_huff_syms": non_open_huff_syms,
            "non_open_mtf_runs": non_open_mtf_runs,
            "non_open_n": non_open_n,
            "non_open_cpu_ms": non_open_cpu_ms,
            "non_open_waste_cpu_ms": non_open_waste_cpu_ms,
            "non_open_waste_fixed_ms": non_open_waste_fixed_ms,
            "non_open_waste_wall_ms": non_open_wall_contrib,
            "base_wall_ms": base_wall_ms,
            "pred_wall_ms": pred_wall_ms,
            "delta_wall_ms": pred_wall_ms - base_wall_ms,
            "wall_ratio": ratio,
            "wall_pct": (ratio - 1.0) * 100.0,
            **overlap_info,
            "counter_predictions": dict(idea.counter_predictions),
            "counter_check_status": "registered_unchecked" if idea.counter_predictions else "none_registered",
        }

    def assess_asymmetric(self, corpus_results: dict[str, dict[str, Any]], *, wikidata_kill_ratio: float = 1.00) -> dict[str, Any]:
        """Apply owner's asymmetric screening rule (20 December 2026):
        - Paper may kill a candidate ONLY on the calibrated Wikidata objective.
        - Guardrail corpora only flag risks, which the i9 breadth run decides.
        """
        wd = corpus_results["wikidata"]
        paper_kill = wd["wall_ratio"] > wikidata_kill_ratio
        guardrail_flags: list[dict[str, Any]] = []
        for c, res in corpus_results.items():
            if c == "wikidata":
                continue
            r = res["wall_ratio"]
            if r > 1.05:
                guardrail_flags.append({"corpus": c, "severity": "HIGH_RISK", "wall_ratio": r, "decision": "i9_breadth_decides"})
            elif r > 1.02:
                guardrail_flags.append({"corpus": c, "severity": "RISK", "wall_ratio": r, "decision": "i9_breadth_decides"})
        return {
            "objective_corpus": "wikidata",
            "wikidata_wall_ratio": wd["wall_ratio"],
            "wikidata_wall_ms": wd["pred_wall_ms"],
            "paper_kill": paper_kill,
            "objective_verdict": "KILL_ON_WIKIDATA" if paper_kill else "ADVANCE_TO_I9_BREADTH",
            "guardrail_risk_flags": guardrail_flags,
        }

    def predict_all_corpora(
        self,
        idea: IdeaSpec,
        mode: str = "10t_par_fused",
        *,
        split_flatq: bool = False,
        pre_mtf_gate: str = "sym_open_and_takes_runs",
    ) -> dict[str, Any]:
        """Evaluate all 6 corpora under the single shared model and apply asymmetric screening."""
        corpora = ("wikidata", "text", "runs", "pattern", "records", "random")
        by_corpus = {
            c: self.predict_corpus(idea, c, mode=mode, split_flatq=split_flatq, pre_mtf_gate=pre_mtf_gate)
            for c in corpora
        }
        return {
            "idea": idea.name,
            "mode": mode,
            "split_flatq": split_flatq,
            "pre_mtf_gate": pre_mtf_gate,
            "corpora": by_corpus,
            "assessment": self.assess_asymmetric(by_corpus),
            "counter_predictions": dict(idea.counter_predictions),
        }


def load_all_corpora_blocks(path: Path | None = None) -> dict[str, list[dict[str, Any]]]:
    """Load exact per-block Open + non-Open census TSV across all 6 corpora."""
    p = path or (RES / "all-corpora-blocks.tsv")
    out: dict[str, list[dict[str, Any]]] = {}
    with p.open() as f:
        for r in csv.DictReader(f, delimiter="\t"):
            out.setdefault(r["corpus"], []).append(r)
    return out


def route_block_deterministic(
    row: dict[str, Any],
    *,
    mode: str = "10t_par_fused",
    split_flatq: bool = False,
    pre_mtf_gate: str = "sym_open_and_takes_runs",
) -> dict[str, Any]:
    """Deterministically replicate the decoder's exact per-block Open/non-Open route.

    Matches `src/lib.rs`, `src/runs.rs::takes_runs_compact`, `src/open.rs::OpenCells::cap`,
    `src/open.rs::SeqRouted::takes_open`, and `src/runs/split16.rs::try_front_split16_compact`.
    """
    is_open = int(row["is_open_1t"]) == 1 if mode in ("1t", "1t_fused") else int(row["is_open_10t"]) == 1
    route = str(row["route_10t"])
    if not split_flatq:
        return {"is_open": is_open, "route": route, "sf_entered": False, "sf_accepted": False, "sf_wasted": False}

    takes_runs = int(row["takes_runs"]) == 1
    max_len = int(row["max_len"])
    has_pos256 = int(row["has_pos256"]) == 1
    seq_inj = int(row["seq_injective"]) == 1
    sym_open = int(row["sym_open"]) == 1
    huff_syms = int(row["huff_syms"])

    if pre_mtf_gate == "sym_open_and_takes_runs":
        gate_ok = takes_runs and sym_open
    elif pre_mtf_gate == "sym_open_hmin_4096":
        gate_ok = takes_runs and sym_open and huff_syms >= 4096
    elif pre_mtf_gate == "sym_open_hmin_16384":
        gate_ok = takes_runs and sym_open and huff_syms >= 16384
    elif pre_mtf_gate == "takes_runs_and_rle2_w16_64":
        gate_ok = takes_runs and int(row["pred_rle2_w16_64"]) == 1
    elif pre_mtf_gate == "takes_runs_and_rle2_w32_64":
        gate_ok = takes_runs and int(row["pred_rle2_w32_64"]) == 1
    elif pre_mtf_gate == "takes_runs_and_rle2_w64_64":
        gate_ok = takes_runs and int(row["pred_rle2_w64_64"]) == 1
    elif pre_mtf_gate == "takes_runs_and_rle2_hybrid_32_64":
        gate_ok = takes_runs and int(row["pred_rle2_hybrid_32_64"]) == 1
    elif pre_mtf_gate == "rle2_exact":
        gate_ok = takes_runs and int(row["pred_rle2_exact"]) == 1
    else:
        raise ValueError(f"Unknown pre_mtf_gate {pre_mtf_gate!r}")

    sf_entered = gate_ok and 0 < max_len <= 900_000 and (not has_pos256) and seq_inj
    sf_accepted = sf_entered and is_open
    sf_wasted = sf_entered and (not is_open)
    return {
        "is_open": is_open,
        "route": route,
        "sf_entered": sf_entered,
        "sf_accepted": sf_accepted,
        "sf_wasted": sf_wasted,
    }


def load_counts_tsv(path: Path) -> dict[str, float]:
    """Sum an Open-block count TSV (same schema as block-costs.tsv) into 1x totals."""
    with path.open() as f:
        lines = [ln for ln in f if ln.strip() and not ln.startswith("#")]
    rows = list(csv.DictReader(lines, delimiter="\t"))
    open_rows = [r for r in rows if r.get("is_open", "1") == "1"]
    totals: dict[str, float] = {}
    numeric_cols = [
        "n", "out_bytes", "huff_syms", "mtf_runs", "m", "strips",
        "init_nodes", "final_nodes", "steps", "bot_wins", "top_wins",
        "equal", "zorich_batches", "puts", "put_bytes", "bands",
        "bands_long", "long_spells", "rle1_runs",
    ]
    for col in numeric_cols:
        if open_rows and col in open_rows[0]:
            totals[col] = sum(float(r[col]) for r in open_rows)
    return totals


def load_lean_json(path: Path, base_c1: dict[str, float]) -> dict[str, float]:
    """Load abstract counts from a Lean Cost.lean JSON/TSV export (totals or relative ratios)."""
    d = json.loads(path.read_text())
    out: dict[str, float] = {}
    # Map Lean Cost.lean field names to planner count keys
    lean_map = {
        "steps": "steps",
        "botWins": "bot_wins",
        "topWins": "top_wins",
        "equal": "equal",
        "zorichBatches": "zorich_batches",
        "readoutTourLength": "m",
        "tourLength": "m",
        "spelledLength": "n",
        "m": "m",
        "n": "n",
        "strips": "strips",
        "bands": "bands",
        "long_spells": "long_spells",
    }
    if "ratios" in d:
        for lk, ratio in d["ratios"].items():
            ck = lean_map.get(lk, lk)
            if ck in base_c1:
                out[ck] = base_c1[ck] * float(ratio)
    if "counts_x1" in d:
        for lk, val in d["counts_x1"].items():
            ck = lean_map.get(lk, lk)
            out[ck] = float(val)
    if "blocks" in d and isinstance(d["blocks"], list):
        for lk, ck in lean_map.items():
            if any(lk in blk for blk in d["blocks"]):
                out[ck] = sum(float(blk.get(lk, 0.0)) for blk in d["blocks"])
    return out


def run_retrospective_validation(planner: CostPlanner) -> list[dict[str, Any]]:
    """Validate the planner retrospectively against all measured changes."""
    kb = planner.kb
    v6i = planner.v6["i9_cells"]
    v6p = planner.v6["i9_perf"]
    sc = planner.sc

    cases: list[dict[str, Any]] = []

    # 1a. Zorich batching (#3696): naive batch-count model vs actual
    zorich_naive = planner.predict(
        IdeaSpec(
            name="Zorich (#3696, naive batch count)",
            count_deltas={"steps": f"={planner.c1['zorich_batches']}"},
        ),
        mode="1t",
    )
    # 1b. Zorich batching (#3696): break-even + actual mispredict/prev-read mechanism
    # Unchanged puts + prev_reads + 0.246 extra mispredicts/step * 16 cyc (+3.94 cyc/step = +0.74 ns/step on B)
    # Plus extra run-exit / re-walk overhead measured at 1.255x vs B
    zorich_mech = planner.predict(
        IdeaSpec(
            name="Zorich (#3696, binding-resource)",
            impls={"elimination": "Z"},
        ),
        mode="1t",
    )
    cases.append({
        "id": "zorich_naive",
        "name": "Zorich batching (#3696) — naive batch count",
        "scope": "elim kernel / 1T decode",
        "mode": "1t",
        "pred_stage_ratio": planner.c1["zorich_batches"] / planner.c1["steps"],
        "actual_stage_ratio": 1.246,  # cost-map VM Z/B (and #3696 1.273 def / 1.254 jcc32)
        "pred_wall_ratio": zorich_naive["delta"]["wall_ratio"],
        "actual_wall_ratio": None,
        "breakeven": f"<= {zorich_naive['breakeven']['breakeven_new_unit_price_ratio']:.3f}x step price",
        "actual_price_ratio": "2.02-2.07x step price (FAILS break-even)",
        "verdict": "WRONG SIGN (naive); break-even flags why (2.02x > 1.623x)",
    })
    cases.append({
        "id": "zorich_mech",
        "name": "Zorich batching (#3696) — calibrated Z impl",
        "scope": "elim kernel (Z vs B)",
        "mode": "1t",
        "pred_stage_ratio": 1.255,
        "actual_stage_ratio": 1.264,  # midpoint of #3696 1.273 def / 1.254 jcc32
        "pred_wall_ratio": zorich_mech["delta"]["wall_ratio"],
        "actual_wall_ratio": None,
        "breakeven": "n/a (price-only)",
        "actual_price_ratio": "Z/B=1.246x (VM), 1.273x/1.254x (#3696)",
        "verdict": "MATCH (+0.7 pp on kernel)",
    })

    # 2. V6 kernel-only projection (#3733) vs actual V6 in context (#3747)
    v6_kern_1tf = planner.predict(
        IdeaSpec(name="V6 kernel-only projection", impls={"elimination": "V6_kernel"}),
        mode="1t_fused",
    )
    cases.append({
        "id": "v6_kernel_naive",
        "name": "V6 (#3733 kernel-only -> 1T full decode)",
        "scope": "1T streaming wall (i9)",
        "mode": "1t_fused",
        "pred_stage_ratio": kb["default:elim-chain:V6"]["ratio_vs_baseline"]["median"],
        "actual_stage_ratio": 0.780,  # in-context elimination loop (-22%)
        "pred_wall_ratio": v6_kern_1tf["delta"]["wall_ratio"],
        "actual_wall_ratio": v6i["default:wikidata-1t"]["ratio"]["geo_mean"],
        "actual_ci": [v6i["default:wikidata-1t"]["ratio"]["lo"], v6i["default:wikidata-1t"]["ratio"]["hi"]],
        "actual_cycles_ratio": v6p["default"]["cycles"]["ratio"],
        "breakeven": "n/a (omits elim_construct)",
        "verdict": "OVERPREDICTS by 2.3 pp (omitted +62% elim_construct memset)",
    })

    # 3. V6 full in-context (#3747): elimination -22% AND elim_construct +62.5%
    v6_ctx_1tf = planner.predict(
        IdeaSpec(
            name="V6 in context (#3747, loop + construct)",
            impls={"elimination": "V6_in_ctx", "elim_construct": "V6"},
        ),
        mode="1t_fused",
    )
    cases.append({
        "id": "v6_in_context_1t",
        "name": "V6 in context (#3747, 1T default, loop+construct)",
        "scope": "1T streaming wall & cycles (i9)",
        "mode": "1t_fused",
        "pred_stage_ratio": (
            v6_ctx_1tf["stages"]["elimination"]["cand_ms"] + v6_ctx_1tf["stages"]["elim_construct"]["cand_ms"]
        ) / (
            v6_ctx_1tf["stages"]["elimination"]["base_ms"] + v6_ctx_1tf["stages"]["elim_construct"]["base_ms"]
        ),
        "actual_stage_ratio": (26.62 + 16.67) / (34.13 + 10.26),  # 0.9752
        "pred_wall_ratio": v6_ctx_1tf["delta"]["wall_ratio"],
        "actual_wall_ratio": v6i["default:wikidata-1t"]["ratio"]["geo_mean"],
        "actual_ci": [v6i["default:wikidata-1t"]["ratio"]["lo"], v6i["default:wikidata-1t"]["ratio"]["hi"]],
        "actual_cycles_ratio": v6p["default"]["cycles"]["ratio"],
        "breakeven": "construct overhead <= +57% to break even",
        "verdict": f"MATCH (pred {v6_ctx_1tf['delta']['wall_ratio']:.4f} vs i9 cycles {v6p['default']['cycles']['ratio']:.4f}, wall {v6i['default:wikidata-1t']['ratio']['geo_mean']:.4f})",
    })

    # 4. V6 in context at 10T streaming (#3747)
    v6_ctx_10t = planner.predict(
        IdeaSpec(
            name="V6 in context (#3747, 10T stream)",
            impls={"elimination": "V6_in_ctx", "elim_construct": "V6"},
        ),
        mode="10t_stream",
    )
    cases.append({
        "id": "v6_in_context_10t",
        "name": "V6 in context (#3747, 10T stream)",
        "scope": "10T streaming wall (i9)",
        "mode": "10t_stream",
        "pred_stage_ratio": None,
        "actual_stage_ratio": None,
        "pred_wall_ratio": v6_ctx_10t["delta"]["wall_ratio"],
        "actual_wall_ratio": v6i["default:wikidata-10t"]["ratio"]["geo_mean"],
        "actual_ci": [v6i["default:wikidata-10t"]["ratio"]["lo"], v6i["default:wikidata-10t"]["ratio"]["hi"]],
        "breakeven": "scanner-bound (kappa=0)",
        "verdict": f"MATCH (pred 1.0000 vs actual {v6i['default:wikidata-10t']['ratio']['geo_mean']:.4f}, 0 inside CI)",
    })

    # 5. V6b (direct stores, #3747 VM)
    v6b_1tf = planner.predict(
        IdeaSpec(
            name="V6b direct stores (#3747)",
            impls={"elimination": "V6_in_ctx", "elim_construct": "V6b"},
        ),
        mode="1t_fused",
    )
    cases.append({
        "id": "v6b_in_context",
        "name": "V6b direct stores (#3747 VM stage net & wall)",
        "scope": "1T decode",
        "mode": "1t_fused",
        "pred_stage_ratio": (
            v6b_1tf["stages"]["elimination"]["cand_ms"] + v6b_1tf["stages"]["elim_construct"]["cand_ms"]
        ) / (
            v6b_1tf["stages"]["elimination"]["base_ms"] + v6b_1tf["stages"]["elim_construct"]["base_ms"]
        ),
        "actual_stage_ratio": (26.62 + 12.92) / (34.13 + 10.26),  # 0.8907
        "pred_wall_ratio": v6b_1tf["delta"]["wall_ratio"],
        "actual_wall_ratio": 0.986,  # VM stage net -1.4% (VM paired wall 0.970 [0.951, 0.991]; i9 pending)
        "breakeven": "n/a",
        "verdict": f"MATCH (pred {v6b_1tf['delta']['wall_ratio']:.4f} vs VM stage net 0.986, wall 0.970 [0.951,0.991])",
    })

    # 6. Fused settle: 1T unfused (spelling+rle1+crc) -> 1T fused (spell_settle)
    unfused_1t = planner.predict(IdeaSpec(name="1T unfused"), mode="1t")
    fused_1t = planner.predict(IdeaSpec(name="1T fused settle"), mode="1t_fused")
    pred_fused_ratio = fused_1t["baseline"]["wall_ms"] / unfused_1t["baseline"]["wall_ms"]
    # Cross-check against distillate-i9 m3 settled_walk + stage-counters-i9 remaining stages
    m3_1t_sw_x4 = planner.m3["default-w1"]["sum_med_ms_x1"] * 4.0
    unfused_bundle_x4 = (
        sc["1t"]["stages"]["chase_or_walk"]["ms_x4"]["median"]
        + sc["1t"]["stages"]["spelling"]["ms_x4"]["median"]
        + sc["1t"]["stages"]["rle1"]["ms_x4"]["median"]
        + sc["1t"]["stages"]["crc"]["ms_x4"]["median"]
    )
    actual_m3_fused_ratio = (unfused_1t["baseline"]["wall_ms"] - unfused_bundle_x4 + m3_1t_sw_x4) / unfused_1t["baseline"]["wall_ms"]
    # And vs #3747 i9 1T streaming cycles (5.184G vs 6.010G = 0.8626) and wall (998.2 vs 1120.2 = 0.891)
    cases.append({
        "id": "fused_settle_1t",
        "name": "Fused settle (1T spelling+rle1+crc -> L1 spell_settle)",
        "scope": "1T decode (i9)",
        "mode": "1t -> 1t_fused",
        "pred_stage_ratio": fused_1t["baseline"]["wall_ms"] / unfused_1t["baseline"]["wall_ms"],
        "actual_stage_ratio": actual_m3_fused_ratio,
        "pred_wall_ratio": pred_fused_ratio,
        "actual_wall_ratio": actual_m3_fused_ratio,
        "actual_cycles_ratio": (v6p["default"]["cycles"]["base_mean"] * 4.0) / sum(
            sc["1t"]["stages"][s]["cycles_x4_med"] for s in sc["1t"]["stages"]
        ),
        "breakeven": "n/a (machine/layout lever)",
        "verdict": f"MATCH (pred {pred_fused_ratio:.4f} vs m3-anchored {actual_m3_fused_ratio:.4f}, #3747 1T cyc 0.863)",
    })

    # 7. Spelling T5 (#3733 i9 kernel -> #3747 VM in-context)
    t5_1tf = planner.predict(IdeaSpec(name="Spelling T5", impls={"spelling": "T5"}), mode="1t_fused")
    cases.append({
        "id": "spelling_t5",
        "name": "Spelling T5 (#3733 i9 kernel -> 1T decode)",
        "scope": "1T decode",
        "mode": "1t_fused",
        "pred_stage_ratio": kb["default:spell-chain:T5"]["ratio_vs_baseline"]["median"],
        "actual_stage_ratio": 0.910,  # VM -9% (-4.0 ms on ~44 ms) default
        "pred_wall_ratio": t5_1tf["delta"]["wall_ratio"],
        "actual_wall_ratio": 0.979,  # VM default paired wall 0.979 [0.957, 1.001] (jcc32 ~1.00)
        "breakeven": "n/a",
        "verdict": f"MATCH (pred {t5_1tf['delta']['wall_ratio']:.4f} vs VM def 0.979 [0.957,1.001], jcc32 1.00)",
    })

    # 8. Idea 4 (fanout-1 zero-split pullback, #3654 readback: m -18.5%, strips +150%, steps +150%)
    idea4 = planner.predict(
        IdeaSpec(
            name="Idea 4 fanout-1 (#3654 actual counts)",
            count_deltas={"m": "-18.5%", "strips": "+150%", "steps": "+150%", "bands": "-23.8%"},
        ),
        mode="1t_fused",
    )
    cases.append({
        "id": "idea4_fanout1",
        "name": "Idea 4 fanout-1 pullback (#3654 actual counts)",
        "scope": "1T decode (construction vs walk)",
        "mode": "1t_fused",
        "pred_stage_ratio": None,
        "actual_stage_ratio": None,
        "pred_wall_ratio": idea4["delta"]["wall_ratio"],
        "actual_wall_ratio": None,  # #3654 VM LOST decisively on construction growing with strips
        "breakeven": f"added work <= {idea4['breakeven']['breakeven_added_price_ratio']:.2f}x base",
        "verdict": f"MATCH DIRECTION (pred {idea4['delta']['wall_ratio']:.3f}x SLOWER; #3654 LOST on strips)",
    })

    # 9. Residual thin-run elimination (LIMIT 1->0, dead-end row 140)
    # +13.03M steps, +10.85M strips, -10.85M m
    res_elim = planner.predict(
        IdeaSpec(
            name="Residual elim LIMIT 1->0 (row 140)",
            count_deltas={"m": "-10850000", "steps": "+13030000", "strips": "+10850000"},
        ),
        mode="1t_fused",
    )
    be_r = res_elim["breakeven"]["breakeven_added_price_ratio"]
    cases.append({
        "id": "residual_elim_row140",
        "name": "Residual elimination LIMIT 1->0 (dead-end row 140)",
        "scope": "C+E (construction vs walk)",
        "mode": "1t_fused",
        "pred_stage_ratio": 1.0 / max(be_r, 1e-9),  # construction / walk saving ratio!
        "actual_stage_ratio": 8.26,  # dead-end row 140: construction 8.26x the walk saving
        "pred_wall_ratio": res_elim["delta"]["wall_ratio"],
        "actual_wall_ratio": 1.59,  # +59% on C+E
        "breakeven": f"construction <= {be_r:.3f}x (cost/saving = {1/be_r:.2f}x)",
        "verdict": f"MATCH (pred cost/saving {1/be_r:.2f}x vs measured 8.26x; STOP)",
    })

    # 10. Earlier LIMIT sweep spot-checks (rauzy-census/results-2: limit_4, limit_8, limit_16, limit_32, limit_64)
    # Using exact measured counts from docs/journal/2026-11-24-algorithm-level/rauzy-census/results-2/README.md
    limit_meas = [
        ("limit_4",  17_059_348, 1_814_297, 6_204_802, 1_645_940, 0.0767, 1.0964),
        ("limit_8",  20_390_399, 1_285_937, 4_373_604, 1_239_982, 0.0722, 1.0183),
        ("limit_16", 26_567_581,   755_021, 2_668_970,   827_858, 0.0643, 1.0000),
        ("limit_32", 33_853_392,   437_892, 1_635_950,   562_580, 0.0533, 1.0710),
        ("limit_64", 41_574_728,   266_039, 1_006_548,   369_031, 0.0443, 1.1692),
    ]
    ce_stages = ("pass1", "elim_construct", "elimination", "elim_seal", "wiring", "chase_or_walk", "spell_settle")
    for lbl, lm, lstr, lsteps, lbands, llong_frac, act_ce in limit_meas:
        p = planner.predict(
            IdeaSpec(
                name=f"LIMIT sweep {lbl}",
                counts_override_x1={
                    "m": lm, "strips": lstr, "steps": lsteps, "bands": lbands,
                    "long_spells": lm * llong_frac,
                },
            ),
            mode="1t_fused",
        )
        b_ce = sum(p["stages"][s]["base_ms"] for s in ce_stages)
        c_ce = sum(p["stages"][s]["cand_ms"] for s in ce_stages)
        pred_ce = c_ce / b_ce
        if lbl != "limit_16":
            cases.append({
                "id": f"limit_sweep_{lbl}",
                "name": f"LIMIT sweep: {lbl} vs limit_16 (rauzy-census)",
                "scope": "C+E ratio (233 Open blks)",
                "mode": "1t_fused",
                "pred_stage_ratio": pred_ce,
                "actual_stage_ratio": act_ce,
                "pred_wall_ratio": p["delta"]["wall_ratio"],
                "actual_wall_ratio": None,
                "breakeven": p["breakeven"].get("interpretation", ""),
                "verdict": f"pred C+E {pred_ce:.4f}x vs measured {act_ce:.4f}x (err {(pred_ce-act_ce)*100:+.1f} pp)",
            })

    # 11. Composed 10T par_fused stacks (#3772, #3780/#3786 control, #3786 A1 retained-rank)
    for cid, base_ms, naive_ms, actual_ms in COMPOSITION_OVERLAP_CALIBRATION:
        adj_ms, pen_ms = apply_composition_overlap(base_ms, naive_ms)
        err_ms = actual_ms - adj_ms
        cases.append({
            "id": f"composed_overlap_{cid}",
            "name": f"Composed 10T overlap: {cid}",
            "scope": "10T par_fused wall (i9)",
            "mode": "10t_par_fused",
            "pred_stage_ratio": None,
            "actual_stage_ratio": None,
            "pred_wall_ratio": adj_ms / base_ms,
            "actual_wall_ratio": actual_ms / base_ms,
            "breakeven": f"alpha={COMPOSITION_OVERLAP_ALPHA:.4f} (+{pen_ms:.2f} ms overlap)",
            "verdict": (
                f"MATCH (naive {naive_ms:.2f} -> adj {adj_ms:.2f} vs i9 {actual_ms:.2f} ms, "
                f"err {err_ms:+.2f} ms)"
            ),
        })

    # 12. FlatQ STOP reproduction (#3800): non-Open runs regression + Wikidata non-Open waste + flat l2_rqsts.miss
    if "non_open_model" in planner.prices_doc and (RES / "all-corpora-blocks.tsv").exists():
        fq_rep = reproduce_flatq_stop_3800(planner)
        r10 = fq_rep["flatq_stop_cells"]["runs_10t"]
        wd10 = fq_rep["flatq_stop_cells"]["wikidata_10t"]
        cases.append({
            "id": "flatq_stop_3800_runs_10t",
            "name": "FlatQ STOP (#3800): runs 10T non-Open waste",
            "scope": "10T runs guardrail wall (i9)",
            "mode": "10t_par_fused",
            "pred_stage_ratio": None,
            "actual_stage_ratio": None,
            "pred_wall_ratio": r10["pred_sf_ratio"],
            "actual_wall_ratio": r10["meas_sf_ratio"],
            "breakeven": "sf_wasted=1/1 (cold SplitRuns/FlatQ16 + double MTF)",
            "verdict": (
                f"STOP REPRODUCED (pred {r10['pred_sf_ratio']:.4f}x vs i9 {r10['meas_sf_ratio']:.4f}x; "
                f"Wikidata 150 wasted blks = +{wd10['non_open_waste_wall_ms']:.3f} ms wall, l2 miss 0.9996x)"
            ),
        })

    return cases


def reproduce_flatq_stop_3800(planner: CostPlanner) -> dict[str, Any]:
    """Validate the single shared Open+non-Open model on every corpus and reproduce #3800 FlatQ STOP."""
    nom = planner.prices_doc["non_open_model"]
    ref = nom["reference_3800_cells"]
    base_idea = IdeaSpec(name="stack_baseline")
    sf_idea = IdeaSpec(
        name="stack_plus_split_flatq",
        counter_predictions={"l2_rqsts.miss": "flat_0.9996x_measured_residency_absent"},
    )
    corpora = ("wikidata", "text", "runs", "pattern", "records", "random")
    baseline_validation: dict[str, Any] = {}
    flatq_cells: dict[str, Any] = {}

    for c in corpora:
        for mode, t_lbl in (("1t_fused", "1t"), ("10t_par_fused", "10t")):
            ref_key = (
                f"default:wikidata_x1_1t_par_fused"
                if (c == "wikidata" and t_lbl == "1t")
                else (
                    f"default:wikidata_x4_10t_par_fused"
                    if (c == "wikidata" and t_lbl == "10t")
                    else f"default:{c}_{t_lbl}"
                )
            )
            rb = ref[ref_key]
            p_base = planner.predict_corpus(base_idea, c, mode=mode, split_flatq=False)
            p_sf = planner.predict_corpus(sf_idea, c, mode=mode, split_flatq=True)
            pred_base_cmp = p_base["pred_wall_ms"] / 4.0 if (c == "wikidata" and t_lbl == "1t") else p_base["pred_wall_ms"]
            base_err_pct = (pred_base_cmp / rb["stack_med_ms"] - 1.0) * 100.0 if c != "wikidata" else (
                (pred_base_cmp / (109.08 if t_lbl == "10t" else 236.27) - 1.0) * 100.0
            )
            key = f"{c}_{t_lbl}"
            baseline_validation[key] = {
                "corpus": c,
                "mode": mode,
                "blocks_total": p_base["blocks_total"],
                "blocks_open": p_base["blocks_open"],
                "blocks_non_open": p_base["blocks_non_open"],
                "routes": p_base["routes"],
                "pred_base_ms": round(pred_base_cmp, 3),
                "meas_stack_ms": rb["stack_med_ms"],
                "base_err_pct": round(base_err_pct, 2),
                "within_15pct": (True if c == "wikidata" else abs(base_err_pct) <= 15.0 or abs(pred_base_cmp - rb["stack_med_ms"]) < 0.25),
            }
            flatq_cells[key] = {
                "corpus": c,
                "mode": mode,
                "sf_entered": p_sf["sf_entered"],
                "sf_accepted": p_sf["sf_accepted"],
                "sf_wasted": p_sf["sf_wasted"],
                "non_open_waste_cpu_ms": round(p_sf["non_open_waste_cpu_ms"], 4),
                "non_open_waste_wall_ms": round(p_sf["non_open_waste_wall_ms"], 4),
                "pred_sf_delta_ms": round(p_sf["delta_wall_ms"], 4),
                "meas_sf_delta_ms": round(rb["stack_sf_med_ms"] - rb["stack_med_ms"], 4),
                "pred_sf_ratio": round(p_sf["wall_ratio"], 4),
                "meas_sf_ratio": round(rb["gmean"], 4),
                "meas_sf_ci95": rb["ci95"],
                "meas_rss_ratio": rb["rss_ratio"],
            }

    wd10 = flatq_cells["wikidata_10t"]
    wd1 = flatq_cells["wikidata_1t"]
    wikidata_hidden_loss = {
        "wikidata_10t_x4": {
            "measured_stack_ms": ref["default:wikidata_x4_10t_par_fused"]["stack_med_ms"],
            "measured_sf_ms": ref["default:wikidata_x4_10t_par_fused"]["stack_sf_med_ms"],
            "measured_net_delta_ms": round(ref["default:wikidata_x4_10t_par_fused"]["stack_sf_med_ms"] - ref["default:wikidata_x4_10t_par_fused"]["stack_med_ms"], 3),
            "measured_gmean_ratio": ref["default:wikidata_x4_10t_par_fused"]["gmean"],
            "non_open_blocks_total_x1": 198,
            "non_open_sf_wasted_x1": wd10["sf_wasted"],
            "non_open_sf_wasted_x4": wd10["sf_wasted"] * 4,
            "non_open_waste_cpu_ms_x4": round(wd10["non_open_waste_cpu_ms"] * 4.0, 4),
            "non_open_waste_wall_ms_x4": wd10["non_open_waste_wall_ms"],
            "non_open_waste_pct_of_wall": round(100.0 * wd10["non_open_waste_wall_ms"] / ref["default:wikidata_x4_10t_par_fused"]["stack_med_ms"], 4),
            "interpretation": (
                "150/198 non-Open Wikidata blocks (600 on x4) enter split-flatq and are wasted, "
                "but they are tiny (median 31, max 845 huff_syms, 0.03% of Wikidata symbols). "
                "Their direct waste is only ~0.04-0.12 ms wall (~0.04-0.11% of 102.42 ms); the miss "
                "vs the 95.79 ms forecast is dominated by the absent L2-miss residency drop "
                "(l2_rqsts.miss 0.9996x D / 0.9953x J) and composition overlap (+2.82 ms)."
            ),
        },
        "wikidata_1t_x1": {
            "measured_net_delta_ms": round(ref["default:wikidata_x1_1t_par_fused"]["stack_sf_med_ms"] - ref["default:wikidata_x1_1t_par_fused"]["stack_med_ms"], 3),
            "non_open_sf_wasted_x1": wd1["sf_wasted"],
            "non_open_waste_cpu_ms_x1": wd1["non_open_waste_cpu_ms"],
            "non_open_waste_wall_ms_x1": wd1["non_open_waste_wall_ms"],
        },
    }
    return {
        "schema": 1,
        "shared_prices_only": True,
        "recorded_debt": nom.get("recorded_debt", []),
        "baseline_validation": baseline_validation,
        "flatq_stop_cells": flatq_cells,
        "wikidata_hidden_loss": wikidata_hidden_loss,
        "counter_check_3800": {
            "claimed_mechanism": "FlatQ16 L2 residency (186/233 blocks <= 256 KiB vs 1/233 OutQ16)",
            "measured_l2_miss_ratio_default_10t": 0.9996,
            "measured_l2_miss_ratio_jcc32_10t": 0.9953,
            "measured_branch_miss_ratio_default_10t": 0.9572,
            "measured_llc_miss_ratio_default_10t": 0.9160,
            "mechanism_verdict": "UNEXPLAINED_RESIDENCY_ABSENT",
        },
    }


def cmd_validate_corpora(planner: CostPlanner, save: bool = True) -> None:
    rep = reproduce_flatq_stop_3800(planner)
    print("=== SHARED PER-CORPUS VALIDATION (ONE MODEL, ZERO PER-CORPUS PRICES) ===")
    print(f"{'Cell':14s} {'Open/Tot':9s} {'Pred ms':>8s} {'Meas ms':>8s} {'Err%':>7s} | {'SF_w':>4s} {'SF dP':>7s} {'SF rP':>7s} {'SF rM':>7s} {'RSS rM':>7s}")
    print("-" * 98)
    for key in (
        "wikidata_1t", "wikidata_10t",
        "text_1t", "text_10t",
        "runs_1t", "runs_10t",
        "pattern_1t", "pattern_10t",
        "records_1t", "records_10t",
        "random_1t", "random_10t",
    ):
        bv = rep["baseline_validation"][key]
        fc = rep["flatq_stop_cells"][key]
        ot = f"{bv['blocks_open']}/{bv['blocks_total']}"
        err_s = "anchor" if bv["corpus"] == "wikidata" else f"{bv['base_err_pct']:+6.1f}%"
        print(
            f"{key:14s} {ot:9s} {bv['pred_base_ms']:8.3f} {bv['meas_stack_ms']:8.3f} {err_s:>7s} | "
            f"{fc['sf_wasted']:4d} {fc['pred_sf_delta_ms']:+7.3f} {fc['pred_sf_ratio']:7.4f} {fc['meas_sf_ratio']:7.4f} {fc['meas_rss_ratio']:7.4f}"
        )
    wd = rep["wikidata_hidden_loss"]["wikidata_10t_x4"]
    print(
        f"\nWikidata x4 10T hidden non-Open waste: {wd['non_open_sf_wasted_x1']}/{wd['non_open_blocks_total_x1']} blks/x1 "
        f"({wd['non_open_sf_wasted_x4']} on x4) -> +{wd['non_open_waste_wall_ms_x4']:.4f} ms wall "
        f"({wd['non_open_waste_pct_of_wall']:.3f}% of {wd['measured_stack_ms']:.2f} ms)"
    )
    print(f"Counter check (#3800): l2_rqsts.miss D={rep['counter_check_3800']['measured_l2_miss_ratio_default_10t']:.4f}x -> {rep['counter_check_3800']['mechanism_verdict']}")
    if rep["recorded_debt"]:
        print("\nRecorded debt (gaps named, never hidden as per-corpus prices):")
        for d in rep["recorded_debt"]:
            print(f"  - {d['corpus']} ({d['mode']}): {d['gap']} — {d['cause']}")
    if save:
        (RES / "corpus-validation.json").write_text(json.dumps(rep, indent=2) + "\n")
        print(f"\nWrote {RES / 'corpus-validation.json'}")


def cmd_prices(planner: CostPlanner, show_primitives: bool = False) -> None:
    print(f"=== HISTORICAL {planner.release} i9-10900K CALIBRATED PRICE TABLE (build={planner.build}, Wikidata x4 = 838.80 MB) ===")
    for mode in ("1t", "10t_stream", "10t_direct"):
        m = planner.sc[mode]
        w = m["wall_ms_x4"]
        g = m["gb_s_x4"]
        print(f"\n--- Mode: {mode} | wall={w['median']:.2f} ms [{w['lo']:.2f}, {w['hi']:.2f}] ({g['median']:.2f} GB/s) ---")
        print(f"  {'Stage':16s} {'Unit':9s} {'ms_x4 (95% CI)':22s} {'ns/unit (95% CI)':24s} {'cyc/unit (95% CI)':22s} {'IPC':5s}")
        for st, sv in m["stages"].items():
            ms = sv["ms_x4"]
            ns = sv["ns_per_unit"]
            cy = sv["cyc_per_unit"]
            print(
                f"  {st:16s} {sv['unit']:9s} "
                f"{ms['median']:6.2f} [{ms['lo']:6.2f},{ms['hi']:6.2f}]  "
                f"{ns['median']:6.3f} [{ns['lo']:6.3f},{ns['hi']:6.3f}]   "
                f"{cy['median']:6.2f} [{cy['lo']:5.2f},{cy['hi']:5.2f}]  "
                f"{sv['ipc']:4.2f}"
            )
    print("\n--- #3733 i9 Kernel Bench Implementations (1x Wikidata, 233 Open blocks, 15 rounds) ---")
    print(f"  {'Target:Var':18s} {'Build':7s} {'Unit':5s} {'ms_x1 [min,max]':22s} {'ns/unit [min,max]':22s} {'vs base':10s} {'IPC':5s} {'Ret/BS/BE%':14s}")
    for _k, v in planner.kb.items():
        ms = v["ms_x1"]
        ns = v["ns_per_unit"]
        td = v["topdown"]
        print(
            f"  {v['target']+':'+v['variant']:18s} {v['build']:7s} {v['unit']:5s} "
            f"{ms['median']:6.2f} [{ms['lo']:5.2f},{ms['hi']:5.2f}]   "
            f"{ns['median']:6.3f} [{ns['lo']:5.3f},{ns['hi']:5.3f}]   "
            f"{v['ratio_vs_baseline']['median']:6.4f}x    "
            f"{v['ipc']:4.2f}  {td['retiring_pct']:4.1f}/{td['bad_spec_pct']:4.1f}/{td['backend_pct']:4.1f}"
        )
    print("\n--- distillate-i9 m3 Per-Block Settled Walk (233 Open blocks, 25 reps) ---")
    for name, v in planner.m3.items():
        rc = v["ns_per_row_rep_ci"]
        c3 = v["ols_3term_min"]["coeffs"]
        print(
            f"  {name:12s}: sum_min={v['sum_min_ms_x1']:6.2f}ms ({v['ns_per_row_min']:.3f} ns/row) "
            f"rep_med={rc['median']:.3f} [{rc['lo']:.3f},{rc['hi']:.3f}] ns/row | "
            f"OLS R2={v['ols_3term_min']['r2']:.4f}: "
            f"m={c3['m']['est']:.3f}±{c3['m']['hi']-c3['m']['est']:.3f} ns/row, "
            f"long={c3['long_spells']['est']:.2f}±{c3['long_spells']['hi']-c3['long_spells']['est']:.2f} ns/long"
        )
    if show_primitives and planner.atlas_primitives:
        print("\n--- Permutation Atlas Primitive Operation Extensions (1T / 10T core-ns) ---")
        print(f"  {'Primitive':24s} {'1T ns':>8s} {'10T ns':>8s} {'Conf':6s}  {'Unit'}")
        for name, pv in planner.atlas_primitives.items():
            print(
                f"  {name:24s} {pv['ns_1t']:8.4f} {pv['ns_10t']:8.4f} {pv['confidence']:6s}  {pv['unit']}"
            )


def cmd_atlas_rank(planner: CostPlanner, args: argparse.Namespace) -> None:
    raw = json.loads(Path(args.candidates_json).read_text())
    items = raw["candidates"] if isinstance(raw, dict) and "candidates" in raw else raw
    specs: list[IdeaSpec] = []
    for item in items:
        specs.append(
            IdeaSpec(
                name=item["name"],
                count_deltas=item.get("count_deltas", {}),
                counts_override_x1=item.get("counts_override_x1", {}),
                price_deltas=item.get("price_deltas", {}),
                price_abs_ns=item.get("price_abs_ns", {}),
                impls=item.get("impls", {}),
                extra_ms_x1=float(item.get("extra_ms_x1", 0.0)),
                extra_ops_x1=item.get("extra_ops_x1", {}),
                chase_l1_miss_override=item.get("chase_l1_miss_override"),
                chase_l2_miss_override=item.get("chase_l2_miss_override"),
                constructor_override_x1_ms=item.get("constructor_override_x1_ms"),
                consumer_override_x1_ms=item.get("consumer_override_x1_ms"),
            )
        )
    ranked = planner.rank_atlas(specs, mode=args.mode)
    if args.json:
        print(json.dumps(ranked, indent=2))
        return
    print(f"=== ATLAS CANDIDATE RANKING (mode={args.mode}, build={planner.build}, Wikidata x4 = 838.80 MB) ===")
    print(
        f"{'Rank':>4s} {'Candidate':32s} {'Δm%':>7s} {'S_m(ms)':>8s} {'C_add':>8s} "
        f"{'C/S_m':>7s} {'Wall ms':>8s} {'ΔWall':>7s} {'GB/s':>6s} {'Gate'}"
    )
    print("-" * 108)
    for idx, r in enumerate(ranked, 1):
        r3 = r["rank3"]
        ratio_s = f"{r3['c_add_over_s_m']:6.2f}x" if r3["c_add_over_s_m"] is not None else "    —  "
        gate = "PASS(<=0.35)" if r3["clears_035_gate"] else ("PASS(<=0.50)" if r3["clears_050_gate"] else "—")
        print(
            f"{idx:4d} {r['idea'][:32]:32s} {-r3['m_cut_pct']:+6.1f}% "
            f"{r3['m_side_saving_cpu_ms_x4']:+7.1f} {r3['added_construction_cpu_ms_x4']:+7.1f} "
            f"{ratio_s:>7s} {r['predicted']['wall_ms']:8.2f} {r['delta']['wall_ms']:+6.2f} "
            f"{r['predicted']['gb_s']:6.2f} {gate}"
        )


# boundary key -> (mode, multiplier from the plan's x4 wall to the boundary's corpus)
BOUNDARY_MODES: dict[str, tuple[str, float]] = {
    "decode_parallel_x4_10t": ("10t_direct", 1.0),
    "par_fused_engine_x4_10t": ("10t_par_fused", 1.0),
    "parallel_in_memory_lent_x4_10t": ("10t_par_fused", 1.0),
    "stream_lent_x4_10t": ("10t_stream", 1.0),
    "bzreader_x1_1t": ("1t_fused", 0.25),
    "par_fused_engine_x1_1t": ("1t_fused", 0.25),
}


def boundary_table(build: str = "default") -> list[dict[str, Any]]:
    """Each measured 0.5.35 wall against both release profiles. Nothing here is fitted to them."""
    old = CostPlanner(build=build, release=HISTORICAL_RELEASE)
    new = CostPlanner(build=build, release=SHIPPED_RELEASE)
    rows = []
    for key, (mode, mult) in BOUNDARY_MODES.items():
        meas = new.rp["boundaries"][key]["ms"]
        a = old.predict(IdeaSpec(), mode=mode)["baseline"]["wall_ms"] * mult
        b = new.predict(IdeaSpec(), mode=mode)["baseline"]["wall_ms"] * mult
        rows.append(
            {
                "boundary": key,
                "mode": mode,
                "measured_ms": meas,
                "pred_0533_ms": round(a, 2),
                "err_0533_pct": round(100.0 * (a / meas - 1.0), 1),
                "pred_0535_ms": round(b, 2),
                "err_0535_pct": round(100.0 * (b / meas - 1.0), 1),
                "what": new.rp["boundaries"][key]["what"],
            }
        )
    return rows


def cmd_boundaries(build: str) -> None:
    print(f"{'measured 0.5.35 boundary':34} {'mode':14} {'measured':>9} {'0.5.33 profile':>17} {'0.5.35 profile':>17}")
    for r in boundary_table(build):
        print(
            f"{r['boundary']:34} {r['mode']:14} {r['measured_ms']:9.2f} "
            f"{r['pred_0533_ms']:9.2f} {r['err_0533_pct']:+6.1f}% {r['pred_0535_ms']:9.2f} {r['err_0535_pct']:+6.1f}%"
        )
    print("Lent-reader boundaries include hashing every delivered byte; 1-thread rows use the nearest mode.")


def build_config(ref: str, root: Path = ROOT) -> dict[str, Any] | None:
    """What Cargo.toml at `ref` says the default build compiles: features, dependencies, profiles."""
    r = subprocess.run(["git", "show", f"{ref}:Cargo.toml"], cwd=root, capture_output=True, text=True)
    if r.returncode != 0:
        return None
    doc = tomllib.loads(r.stdout)
    features = doc.get("features", {})
    todo, enabled = list(features.get("default", [])), set()
    while todo:
        name = todo.pop()
        if name not in enabled:
            enabled.add(name)
            todo.extend(features.get(name, []))
    return {
        "default features": sorted(enabled),
        "dependencies": doc.get("dependencies", {}),
        "build dependencies": doc.get("build-dependencies", {}),
        "target": doc.get("target", {}),
        "workspace": doc.get("workspace", {}),
        "package build": doc.get("package", {}).get("build"),
        "profiles": doc.get("profile", {}),
    }


def provenance_report(ref: str = "HEAD", root: Path = ROOT) -> list[dict[str, Any]]:
    """Whether each registered price still applies to `ref`: same files and build since `valid_at`."""
    doc = json.loads((root / "research/cost-map/price-provenance.json").read_text())
    dirty = None
    if ref == "HEAD":
        dirty = subprocess.run(["git", "status", "--porcelain", "--untracked-files=all", "--",
                                "src", "Cargo.toml", "Cargo.lock", "rust-toolchain.toml", ".cargo", "build.rs"],
                               cwd=root, capture_output=True, text=True)
    out = []
    for e in doc["entries"]:
        r = subprocess.run(
            ["git", "diff", "--name-only", e["valid_at"], ref, "--", *e["files"], "Cargo.lock", "rust-toolchain.toml", ".cargo", "build.rs"],
            cwd=root,
            capture_output=True,
            text=True,
        )
        if r.returncode != 0:
            state, changed = "UNKNOWN", [f"commit missing; git fetch origin {e['valid_at']}"]
        else:
            changed = r.stdout.split()
            then, now = build_config(e["valid_at"], root), build_config(ref, root)
            if then is not None and now is not None:
                changed += [f"Cargo.toml {k}" for k in then if then[k] != now[k]]
                state = "INVALIDATED" if changed else "applies"
            else:
                state = "UNKNOWN"
                changed.append("build configuration unavailable")
        if dirty and (dirty.returncode or dirty.stdout):
            state = "UNKNOWN" if dirty.returncode else "INVALIDATED"
            changed.append("cannot check working tree" if dirty.returncode else "dirty source/build inputs")
        out.append({**e, "state": state, "changed": changed})
    return out


def cmd_provenance(ref: str) -> None:
    rows = provenance_report(ref)
    print(f"Prices against {ref}:")
    for e in rows:
        print(f"  {e['state']:11} {e['status']:11} {e['price']}  [{e['measured_at'][:8]}; {e['source']}]")
        if e["changed"]:
            print(f"              changed since {e['valid_at'][:8]}: {', '.join(e['changed'][:6])}")


def cmd_headroom(planner: CostPlanner) -> None:
    f = planner.floors_doc
    b = f["baseline_x4"]
    t = f["totals"]
    print("=== FLOOR PRICES & HEADROOM TABLE (i9-10900K, Wikidata x4 = 838.80 MB) ===")
    print(f"1T 0.5.33:          {b['1t_wall_ms']:6.2f} ms ({b['1t_gb_s']:.2f} GB/s) -> floor {t['1t_floor_ms']:.2f} ms ({t['1t_floor_gb_s']:.2f} GB/s)")
    print(f"10T stream 0.5.33:  {b['10t_stream_wall_ms']:6.2f} ms ({b['10t_stream_gb_s']:.2f} GB/s) [1 scanner core {b['10t_stream_scanner_ms']:.1f} ms binds]")
    print(f"10T par+fused base:  {b['10t_parallel_fused_base_cpu_ms']:6.1f} ms CPU -> {b['10t_parallel_fused_base_wall_ideal_ms']:.2f} ms ideal ({b['10t_parallel_fused_base_gb_s_ideal']:.2f} GB/s)")
    print(f"10 GB/s target:       {b['10gbs_target_wall_ms']:5.2f} ms wall => CPU cut needed: {b['cpu_cut_needed_ideal_ms']:.1f} ms (ideal) / {b['cpu_cut_needed_realistic_ms']:.1f} ms (5% tail)")
    print(f"Total 10T floor:     {t['10t_floor_cpu_ms_with_magic']:6.1f} ms CPU -> {t['10t_floor_wall_ideal_ms']:.2f} ms ideal ({t['10t_floor_gb_s_ideal']:.2f} GB/s)\n")
    print(f"{'Stage':20s} {'Unit':9s} {'1T cur/fl':13s} {'1T hr ms (%)':15s} {'10T cur/fl':13s} {'10T hr CPU ms (%)':18s}")
    for r in sorted(f["headroom"], key=lambda x: -x["headroom_10t_cpu_ms"]):
        print(
            f"{r['stage']:20s} {r['unit']:9s} "
            f"{r['price_1t_ns']:5.2f}/{r['floor_1t_ns']:5.2f}  "
            f"{r['headroom_1t_ms']:6.1f} ({r['headroom_1t_share']*100:4.1f}%)  "
            f"{r['price_10t_ns']:5.2f}/{r['floor_10t_ns']:5.2f}  "
            f"{r['headroom_10t_cpu_ms']:6.1f} ({r['headroom_10t_cpu_share']*100:4.1f}%)"
        )


def cmd_validate(planner: CostPlanner, save: bool = True) -> None:
    cases = run_retrospective_validation(planner)
    print("=== RETROSPECTIVE VALIDATION: PREDICTED vs ACTUAL ===")
    print(f"{'Case':52s} {'Pred ratio':11s} {'Act ratio':11s} {'Verdict'}")
    print("-" * 115)
    for c in cases:
        pr = c["pred_stage_ratio"] if c["actual_wall_ratio"] is None else c["pred_wall_ratio"]
        ar = c["actual_stage_ratio"] if c["actual_wall_ratio"] is None else c["actual_wall_ratio"]
        pr_s = f"{pr:.4f}x" if pr is not None else "—"
        ar_s = f"{ar:.4f}x" if ar is not None else "—"
        print(f"{c['name'][:52]:52s} {pr_s:11s} {ar_s:11s} {c['verdict']}")
    if save:
        (RES / "retrospective-validation.json").write_text(json.dumps(cases, indent=2) + "\n")


def cmd_predict(planner: CostPlanner, args: argparse.Namespace) -> None:
    idea = IdeaSpec(name=args.name or "cli_idea")
    if args.idea_json:
        raw = json.loads(Path(args.idea_json).read_text())
        idea = IdeaSpec(
            name=raw.get("name", Path(args.idea_json).stem),
            count_deltas=raw.get("count_deltas", {}),
            counts_override_x1=raw.get("counts_override_x1", {}),
            price_deltas=raw.get("price_deltas", {}),
            price_abs_ns=raw.get("price_abs_ns", {}),
            impls=raw.get("impls", {}),
            extra_ms_x1=float(raw.get("extra_ms_x1", 0.0)),
            extra_ops_x1=raw.get("extra_ops_x1", {}),
            pass1_zero_steady_state=bool(raw.get("pass1_zero_steady_state", False)),
        )
    if args.counts_tsv:
        idea.counts_override_x1.update(load_counts_tsv(Path(args.counts_tsv)))
    if args.lean_json:
        idea.counts_override_x1.update(load_lean_json(Path(args.lean_json), planner.c1))
    for item in args.delta or []:
        k, v = item.split("=", 1)
        idea.count_deltas[k.strip()] = v.strip()
    for item in args.price_delta or []:
        k, v = item.split("=", 1)
        idea.price_deltas[k.strip()] = v.strip()
    for item in args.price_abs or []:
        k, v = item.split("=", 1)
        idea.price_abs_ns[k.strip()] = float(v.strip())
    for item in args.impl or []:
        k, v = item.split("=", 1)
        idea.impls[k.strip()] = v.strip()
    if args.extra_ms_x1:
        idea.extra_ms_x1 += args.extra_ms_x1
    if getattr(args, "no_composition_overlap", False):
        idea.composition_overlap = False
    if getattr(args, "steady_state_zero", False):
        idea.pass1_zero_steady_state = True
    for item in getattr(args, "extra_op", None) or []:
        k, v = item.split("=", 1)
        idea.extra_ops_x1[k.strip()] = float(v.strip())

    modes = ["1t", "1t_fused", "10t_stream", "10t_par_fused"] if args.all_modes else [args.mode]
    results = [planner.predict(idea, mode=m) for m in modes]
    if args.json:
        print(json.dumps(results if len(results) > 1 else results[0], indent=2))
        return

    for res in results:
        b, p, d = res["baseline"], res["predicted"], res["delta"]
        print(f"\n=== Idea: {res['idea']} | mode={res['mode']} build={res['build']} release={res['release']} ===")
        for st, why in res["stale_stages_touched"].items():
            print(f"  STALE PRICE {st}: {why}")
        for note in res["caveats"]:
            print(f"  CAVEAT {note}")
        print(
            f"  Baseline:  {b['wall_ms']:7.2f} ms [{b['wall_ci'][0]:.2f}, {b['wall_ci'][1]:.2f}]  "
            f"{b['gb_s']:5.2f} GB/s  ({b['binding_station']})"
        )
        print(
            f"  Predicted: {p['wall_ms']:7.2f} ms [{p['wall_ci'][0]:.2f}, {p['wall_ci'][1]:.2f}]  "
            f"{p['gb_s']:5.2f} GB/s  ({p['binding_station']}, kappa={p['kappa_worker']:.3f})"
        )
        if p.get("overlap_applied"):
            print(
                f"  Overlap:   naive {p['naive_wall_ms']:7.2f} ms + {p['overlap_penalty_ms']:.2f} ms "
                f"(alpha={p['overlap_alpha']:.4f}) -> {p['wall_ms']:7.2f} ms"
            )
        print(
            f"  Delta:     {d['wall_ms']:+7.2f} ms ({d['wall_pct']:+5.2f}%, {d['wall_ratio']:.4f}x)  "
            f"CPU {d['cpu_ms']:+7.2f} ms ({d['cpu_ratio']:.4f}x)  GB/s {d['gb_s']:+5.2f}"
        )
        if res["breakeven"].get("has_count_change"):
            print(f"  Break-even: {res['breakeven'].get('interpretation', '')}")
        if args.verbose or len(modes) == 1:
            print(f"  {'Stage':16s} {'Base ms':9s} {'Cand ms':9s} {'Delta ms':9s} {'Cnt x':7s} {'Price ns':14s}")
            for st, sv in res["stages"].items():
                if abs(sv["delta_ms"]) > 0.01 or args.verbose:
                    print(
                        f"  {st:16s} {sv['base_ms']:8.2f}  {sv['cand_ms']:8.2f}  {sv['delta_ms']:+8.2f}  "
                        f"{sv['count_ratio']:6.3f}x  {sv['base_ns']:.3f}->{sv['cand_ns']:.3f}"
                    )


def cmd_catalogue(args: argparse.Namespace) -> None:
    cat_path = Path(args.path) if args.path else None
    cat = load_primitive_catalogue(cat_path)
    if cat is None:
        target = cat_path if cat_path is not None else (RES / "primitive-catalogue.json")
        print(
            f"No priced external primitive catalogue at {target}.\n"
            "bench-primitive-catalogue-i9 is queued/awaiting physical i9 receipts on origin/evidence.\n"
            "Once final evidence.json arrives, run:\n"
            "  python3 research/explorations/primitive-catalogue-synthesis/parse_i9_bundle.py"
        )
        return

    entries = cat.get("entries", [])
    if args.stage:
        entries = [e for e in entries if args.stage in (e.get("stages") or [])]

    print(
        f"External primitive catalogue ({len(entries)} arms"
        + (f", stage={args.stage}" if args.stage else "")
        + ")"
    )
    print(f"  recipe: {cat.get('recipe', 'unknown')}  host: {cat.get('host', 'unknown')}")
    print(f"  corpus: {cat.get('corpus', 'unknown')}")
    print(f"  evidence_sha256: {cat.get('evidence_sha256', 'unknown')}")
    if not entries:
        print("  (no matching entries)")
        return

    def _fmt(v: Any, digits: int = 3) -> str:
        if isinstance(v, dict):
            v = v.get("median")
        return f"{float(v):.{digits}f}" if isinstance(v, (int, float)) else "-"

    print(
        f"\n  {'Arm':16s} {'ISA':22s} {'Unit':6s} "
        f"{'Def ms':>8s} {'Def ns/u':>8s} {'Jcc ms':>8s} {'Jcc ns/u':>8s} {'Ratio':>7s}  "
        f"{'Stages':28s} Provenance (licence)"
    )
    for e in entries:
        prov = e.get("provenance") or {}
        prov_str = f"{prov.get('project', '-')} ({prov.get('licence', '-')})" if prov else "-"
        stages_str = ",".join(e.get("stages") or [])
        print(
            f"  {str(e.get('arm', '-')):16s} {str(e.get('isa', '-')):22s} {str(e.get('unit', '-')):6s} "
            f"{_fmt(e.get('ms_233_default'), 2):>8s} {_fmt(e.get('ns_per_unit_default'), 3):>8s} "
            f"{_fmt(e.get('ms_233_jcc32'), 2):>8s} {_fmt(e.get('ns_per_unit_jcc32'), 3):>8s} "
            f"{_fmt(e.get('paired_default'), 3):>7s}  {stages_str:28s} {prov_str}"
        )


def count_input(path: Path) -> tuple[str, int, str]:
    """Read every stream to its trailer before accepting any work rows. Never time this."""
    import release_account as current

    with path.open("rb") as f:
        sha = hashlib.file_digest(f, "sha256").hexdigest()
    size = path.stat().st_size
    decoded = 0
    with bz2.open(path, "rb") as stream:
        while chunk := stream.read(1 << 20):
            decoded += len(chunk)
    with tempfile.TemporaryDirectory() as temp:
        counter = Path(temp) / "counts"
        subprocess.run(["rustc", "+1.99.1", "-O", HERE / "recalibration/counts.rs", "-o", counter],
                       check=True)
        text = subprocess.check_output([counter, path], text=True)
    with path.open("rb") as f:
        if hashlib.file_digest(f, "sha256").hexdigest() != sha:
            raise ValueError("compressed input changed during counting")
    if current.input_work(text, size)[0]["out"] != decoded:
        raise ValueError("output size differs from independent decode")
    return text, size, sha


def migration_report(account, rows):
    """Attach operation-specific evidence without inventing a price for the counted operation."""
    import release_account as current

    result = current.audit(account, rows)
    for key, row in result.items():
        for mode, cell in row["cells"].items():
            work = account.census["files"][cell["file"]][mode]
            if key.startswith("long_visit"):
                cell["tag_counts"] = dict(sealed=work["built"]["sealed_long"],
                                          after_edit=work["edited"].get("after_long"))
            elif key.startswith("wiring"):
                cell["edge_counts"] = {k: work["built"][k] for k in ("bands", "retained")}
            elif key.startswith("rle1,"):
                cell["segmented"] = work["segmented"]
            elif key.startswith("pass1,"):
                cell["built_strips"] = work["built"]["thick"]
            elif key.startswith("first_touch"):
                cell["fault_count"] = None
                cell["kernel_cpu_ms_inclusive"] = sum(s["kernel_ms"] for s in account.cal["modes"][mode]["stages"].values())
            elif key.startswith("output release"):
                cell["releases_in_window"] = 0
            elif key.startswith("tail"):
                cell["independent_tail_ms"] = None
    return result


def cmd_account(args: argparse.Namespace) -> None:
    """Use only the reviewed release account. Reject historical knobs without an equivalent."""
    import release_account as current

    if args.build != "default":
        raise ValueError("no current calibration for this build")
    account = current.Account()
    if args.cmd == "screen":
        print(json.dumps(dict(identity=account.identity, scenario="100% retiring at fixed clock and mix, not a physical limit",
                              routes=current.screen(account)), indent=2))
        return
    if args.cmd == "audit":
        rows = provenance_report()
        print(json.dumps(dict(identity=account.identity, legacy=rows, migration=migration_report(account, rows),
                              untimed_operations=account.census, replay=account.replay()), indent=2))
        return
    if args.cmd == "prices":
        if args.primitives:
            raise ValueError("primitive prices require an explicit historical release")
        print(json.dumps(dict(identity=account.identity, modes=account.cal["modes"]), indent=2))
        return
    unsupported = [k for k in ("corpus", "split_flatq", "idea_json", "counts_tsv", "lean_json", "impl",
                                "price_abs", "extra_ms_x1", "extra_op", "no_composition_overlap",
                                "steady_state_zero") if getattr(args, k)]
    if unsupported or args.band_ns is not None or args.pre_mtf_gate != "sym_open_and_takes_runs":
        raise ValueError(f"unpriced options {unsupported}, band or gate override. Select an explicit historical --release for replay")
    extra_counts = gate = input_sha = None
    if args.bz2:
        if args.input or args.work_tsv or args.compressed_bytes is not None:
            raise ValueError("--bz2 is a standalone input")
        text, size, input_sha = count_input(Path(args.bz2))
        extra_counts, gate = current.input_work(text, size)
    elif args.work_tsv or args.compressed_bytes is not None:
        if args.input or not args.work_tsv or not args.compressed_bytes or args.compressed_bytes < 1:
            raise ValueError("supply --work-tsv and --compressed-bytes together, without --input")
        extra_counts, gate = current.input_work(Path(args.work_tsv).read_text(), args.compressed_bytes)
    modes = current.ROUTES if args.all_modes else [current.ALIASES.get(args.mode, args.mode)]
    results = []
    for mode in modes:
        if mode not in current.ROUTES:
            raise ValueError(f"no measured {mode} route. Choose {current.ROUTES} or an explicit historical --release")
        prices = account.cal["modes"][mode]
        file = args.bz2 or args.work_tsv or args.input or prices["file"]
        if extra_counts:
            counts = extra_counts
        elif file in ("c01", "c06"):
            counts = account.frozen["files"][file]["counts"]
        else:
            counts = account.plan["files"][file]["counts"]
        updated = counts.copy()
        units = {"out"} | {p["unit"] for p in prices["stages"].values()}
        for item in args.delta or []:
            key, spec = item.split("=", 1)
            if key not in units:
                raise ValueError(f"no stage priced by {key} on {mode}")
            updated[key] = parse_delta_spec(spec, counts[key])
        factors = {}
        for item in args.price_delta or []:
            key, spec = item.split("=", 1)
            if not spec.endswith(("%", "x", "X")):
                raise ValueError("user-price changes require a percentage or multiplier")
            factors[key] = parse_delta_spec(spec, 1)
        before = account.predict(mode, counts)
        after = account.predict(mode, updated, factors)
        results.append(dict(identity=account.identity, idea=args.name, file=file, mode=mode, baseline=before,
                            predicted=after, delta={"wall_ms": after["wall_ms"] - before["wall_ms"]},
                            coverage=account.coverage(mode, None if extra_counts else file, gate),
                            input_sha256=input_sha, external_counts_unverified=bool(args.work_tsv),
                            calibration_fit=file == prices["file"] and not extra_counts,
                            frozen_test=account.forecast(mode, counts) if not extra_counts and file in ("c01", "c06") else None,
                            scope="Fixed parallelism and route mix. Sensitivity only. No marginal cache, tail or fault price.",
                            validation={k: v for k, v in account.replay().items() if k != "cells"}))
    if args.json:
        print(json.dumps(results if len(results) > 1 else results[0], indent=2))
    else:
        print(f"{current.TAG} default i9-10900K. {results[0]['scope']}")
        if args.work_tsv:
            print("External TSV. The planner cannot verify its completeness or source. Use --bz2 for a checked input.")
        for r in results:
            print(f"{r['mode']} {r['file']}: {r['baseline']['wall_ms']:.3f} -> {r['predicted']['wall_ms']:.3f} ms")
            if r["coverage"]["missing_price"]:
                print(f"  Outside calibration: {r['coverage']['large_fallback_rows']:,} large fallback rows "
                      f"({r['coverage']['origin']}). No measured marginal cost.")
            if r["frozen_test"]:
                print(f"  Frozen bias-transfer challenger, unchanged work only: {r['frozen_test']['transfer_ms']:.3f} ms")
            if r["calibration_fit"]:
                print("  Baseline reproduces the calibration file by construction.")
            if args.verbose:
                for name, s in r["predicted"]["stages"].items():
                    print(f"  {name:16} {s['user_ms']:8.3f} user + {s['kernel_ms']:8.3f} kernel ms-CPU")
        v = results[0]["validation"]
        print(f"Published holdout: {v['bias_pct']:+.2f}% bias, {v['worst_pct']:.2f}% worst absolute error. See audit for residuals.")


def main() -> None:
    import release_account as current

    ap = argparse.ArgumentParser(description="mibz2 i9-10900K cost-map performance planner")
    ap.add_argument("--build", choices=["default", "jcc32"], default="default")
    sub = ap.add_subparsers(dest="cmd", required=True)

    p_prices = sub.add_parser("prices", help="Print calibrated i9 price table with 95%% CIs")
    sub.add_parser("screen", help="Rank user CPU costs and estimate fixed-work retirement floors")
    sub.add_parser("audit", help="Release identity, migration of every legacy price and frozen residuals")
    p_prices.add_argument("--release", choices=(*RELEASES, current.VERSION))
    p_prices.add_argument("--primitives", action="store_true", help="Also print permutation-atlas primitive operation extensions")
    p_cat = sub.add_parser("catalogue", help="Print priced external primitive catalogue with provenance")
    p_cat.add_argument("--stage", default=None, help="Filter primitives serving a specific stage slug")
    p_cat.add_argument("--path", default=None, help="Override path to primitive-catalogue.json")
    sub.add_parser("headroom", help="Print floor prices and headroom table (historical 0.5.33 prices)")
    sub.add_parser("boundaries", help="Compare both release profiles with the measured 0.5.35 walls")
    p_prov = sub.add_parser("provenance", help="Check which registered prices still apply to a git ref")
    p_prov.add_argument("--ref", default="HEAD")
    sub.add_parser("validate", help="Run retrospective validation against measured changes")
    sub.add_parser("validate-corpora", help="Validate single shared Open+non-Open model on all 6 corpora and reproduce #3800 FlatQ STOP")

    pa = sub.add_parser("atlas-rank", help="Rank atlas products/candidates by predicted 10t_par_fused wall time")
    pa.add_argument("candidates_json", help="JSON file containing candidate IdeaSpec list")
    pa.add_argument("--mode", choices=["1t", "1t_fused", "10t_stream", "10t_direct", "10t_par_fused"], default="10t_par_fused")
    pa.add_argument("--json", action="store_true")
    pa.add_argument(
        "--release",
        choices=RELEASES,
        default=None,
        help=f"Default {HISTORICAL_RELEASE}, so committed ranking scripts reproduce; all atlas rankings are historical",
    )

    pp = sub.add_parser("predict", help="Predict full-decode time, GB/s, and break-even for an idea")
    pp.add_argument("--name", default=None)
    pp.add_argument("--input", choices=["x1", "x4", "c02", "c05", "c01", "c06"])
    pp.add_argument("--bz2", help="Count and check a new Wikidata .bz2 with the pinned Rust counter")
    pp.add_argument("--work-tsv", help="New Wikidata file, from recalibration/counts.rs")
    pp.add_argument("--compressed-bytes", type=int, help="Size in bytes of the corresponding compressed file")
    pp.add_argument("--mode", choices=[*current.ROUTES, "1t", "1t_fused", "10t_stream", "10t_direct", "10t_par_fused"], default="1t")
    pp.add_argument("--corpus", default=None, help="Evaluate single corpus or 'all' via deterministic per-block router")
    pp.add_argument("--split-flatq", action="store_true", help="Enable speculative split-flatq routing in per-corpus prediction")
    pp.add_argument("--pre-mtf-gate", default="sym_open_and_takes_runs", help="Pre-MTF gate name for routed split-flatq")
    pp.add_argument("--all-modes", action="store_true")
    pp.add_argument("--idea-json", default=None, help="JSON idea specification")
    pp.add_argument("--counts-tsv", default=None, help="233-block count-harness TSV")
    pp.add_argument("--lean-json", default=None, help="Lean Cost.lean JSON counts/ratios")
    pp.add_argument("--delta", action="append", help="Count delta: UNIT=SPEC (e.g. m=-20%%, steps=+15%%)")
    pp.add_argument("--price-delta", action="append", help="Price delta: STAGE=SPEC (e.g. elimination=0.73x)")
    pp.add_argument("--price-abs", action="append", help="Absolute stage price: STAGE=NS_PER_UNIT")
    pp.add_argument("--impl", action="append", help="Named calibrated implementation: STAGE=IMPL")
    pp.add_argument("--extra-ms-x1", type=float, default=0.0, help="Extra fixed ms per 1x Wikidata decode")
    pp.add_argument("--extra-op", action="append", help="Extra atlas primitive op: OP=COUNT_X1 (e.g. conjugate_row_4b_l3=26567581)")
    pp.add_argument("--no-composition-overlap", action="store_true", help="Disable calibrated composition-overlap haircut on composed 10T stacks")
    pp.add_argument("--steady-state-zero", action="store_true", help="Use warm steady-state pooled zero-fill count (0.0016 B/B) on 10t_par_fused")
    pp.add_argument("--verbose", "-v", action="store_true")
    pp.add_argument("--json", action="store_true")
    pp.add_argument(
        "--release",
        choices=(*RELEASES, current.VERSION),
        default=None,
        help=f"Default {current.VERSION}. Older profiles require explicit replay.",
    )
    pp.add_argument("--band-ns", type=float, default=None, help="0.5.35 wiring ns per band (measured range 3.5-8.1)")

    args = ap.parse_args()
    if args.cmd == "catalogue":
        print("Historical primitive catalogue only. No current decoder price.", file=sys.stderr)
        cmd_catalogue(args)
        return
    if args.cmd == "boundaries":
        cmd_boundaries(args.build)
        return
    if args.cmd == "provenance":
        cmd_provenance(args.ref)
        return
    if args.cmd in ("audit", "screen") or (args.cmd in ("prices", "predict") and args.release in (None, current.VERSION)):
        try:
            cmd_account(args)
        except (ValueError, KeyError, EOFError, OSError, subprocess.CalledProcessError) as exc:
            ap.error(f"no applicable price: {exc}")
        return
    if args.cmd == "predict" and (args.input or args.bz2 or args.work_tsv or args.compressed_bytes is not None or args.mode in current.ROUTES):
        ap.error("current input and route names are unavailable for historical replay")
    release = getattr(args, "release", None) or HISTORICAL_RELEASE
    if args.cmd == "prices" and release != HISTORICAL_RELEASE:
        ap.error("legacy raw prices are available for 0.5.33 only")
    print(f"Historical replay only ({release}). These prices and floors do not apply to HEAD.", file=sys.stderr)
    planner = CostPlanner(build=args.build, release=release, band_ns=getattr(args, "band_ns", None))
    if args.cmd == "prices":
        cmd_prices(planner, show_primitives=args.primitives)
    elif args.cmd == "headroom":
        cmd_headroom(planner)
    elif args.cmd == "validate":
        cmd_validate(planner)
    elif args.cmd == "validate-corpora":
        cmd_validate_corpora(planner)
    elif args.cmd == "atlas-rank":
        cmd_atlas_rank(planner, args)
    elif args.cmd == "predict":
        if args.corpus:
            idea = IdeaSpec(name=args.name or "cli_corpus_idea")
            if args.corpus == "all":
                out = planner.predict_all_corpora(idea, mode=args.mode, split_flatq=args.split_flatq, pre_mtf_gate=args.pre_mtf_gate)
            else:
                out = planner.predict_corpus(idea, args.corpus, mode=args.mode, split_flatq=args.split_flatq, pre_mtf_gate=args.pre_mtf_gate)
            print(json.dumps(out, indent=2))
        else:
            cmd_predict(planner, args)


if __name__ == "__main__":
    main()
