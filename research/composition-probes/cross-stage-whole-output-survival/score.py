"""Verify and score the final 4-arm 2x2 i9 bundle (`bench-cross-stage-spell-direct-i9`).

Compares complete contiguous `decode_parallel` output at 10 unrestricted threads across:
  - `stock`:        shipped 0.5.30 `decode_parallel`
  - `direct`:       #3528 corrected production direct placement (measured width 10/10/8/8/3)
  - `spell`:        #3492 safe `B3_movups` SelfDesc16 spelling alone on shipped `decode_parallel`
  - `spell-direct`: #3492 safe `B3_movups` + #3528 direct placement combined

Primary objective: Wikidata x4 (838,800,784 B) complete `decode_parallel` API and full paid wall
time at 10 unrestricted threads, with Wikidata x1, text-x8, text, and random guards.
"""

import argparse
from collections import defaultdict
import hashlib
import json
import math
from pathlib import Path
import re
from statistics import median
import subprocess
import sys

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[2]
sys.path.insert(0, str(ROOT / "bench"))
import cooperative as coop  # noqa: E402
import coop_decoder as cd  # noqa: E402
import coop_measure as cm  # noqa: E402
import primary_tradeoff as pt  # noqa: E402

RECIPE = "bench-cross-stage-spell-direct-i9"
REG = ROOT / "bench/cooperative" / (RECIPE + ".json")

EXPECT = {
    "wikidata-x4": "0bb184f44d120804",
    "wikidata": "a8830caee5c511a6",
    "text-x8": "826eacf18008d332",
    "text": "fc777964fd9417b8",
    "random": "bb2c86aa2b3fdab2",
}
CORPORA = tuple(EXPECT)
PRIMARY_CORPORA = ("wikidata-x4", "wikidata", "text-x8", "text")
FOCAL = ("wikidata-x4", 10)
BYTES = {"wikidata": 209_700_196, "wikidata-x4": 838_800_784}
METRICS = ("api_s", "wall", "cpu")
ARM_KEYS = ("stock", "direct", "spell", "spell-direct")


def require(ok, message):
    if not ok:
        raise ValueError(message)


def arm_short(label):
    return label.split("@", 1)[0]


def carry(plan, pin):
    """Verify exact source carry from baseline -> candidate -> pin -> working tree."""
    require(re.fullmatch("[0-9a-f]{40}", pin), "expected a full 40-hex SHA")
    src = ["src", "Cargo.toml", "Cargo.lock", "rust-toolchain.toml", "examples/ab.rs"]
    harness = [
        "bench/" + n + ".py"
        for n in ("cooperative", "coop_measure", "coop_decoder", "primary_tradeoff")
    ]
    probe = HERE.relative_to(ROOT)
    placement = Path("research/composition-probes/prefix-budget-placement")
    frozen = [
        probe / name
        for name in (
            "stage.py",
            "transfer.py",
            "child.sh",
            "score.py",
            "validate.py",
            "test_score.py",
            "TRANSFER.md",
            "x4.rs",
        )
    ]
    frozen.extend(
        placement / name for name in ("linear.rs", "budget.rs", "zero.rs", "tests.rs")
    )
    frozen.append(
        Path("research/composition-probes/width-stratified-swar-osf-spell/ws_b3movups.rs")
    )
    frozen.extend(
        Path(path)
        for path in plan["measure"]["files"]
        if not path.startswith("corpora/")
    )
    for rel, digest in plan["measure"]["builds"].items():
        actual = hashlib.sha256((ROOT / rel).read_bytes()).hexdigest()
        require(actual == digest, f"stale build digest for {rel}: {actual} != {digest}")
    base, candidate = (plan["roles"][x] for x in ("baseline", "candidate"))
    for a, b, paths in [
        (base, candidate, src + harness),
        (candidate, pin, src + harness + frozen),
    ]:
        subprocess.run(
            ["git", "diff", "--exit-code", "--quiet", a, b, "--", *paths],
            cwd=ROOT,
            check=True,
        )
    subprocess.run(
        [
            "git",
            "diff",
            "--exit-code",
            "--quiet",
            pin,
            "--",
            *src,
            *harness,
            *frozen,
            REG.relative_to(ROOT),
        ],
        cwd=ROOT,
        check=True,
    )
    print("Carried inputs", pin, coop.registration_digest(plan))


def _pair_stats(rounds_map, base_arm, cand_arm):
    require(len(rounds_map) == 16, f"expected 16 complete rounds, got {len(rounds_map)}")
    ordered = [rounds_map[k] for k in sorted(rounds_map)]
    a = [r[base_arm] for r in ordered]
    b = [r[cand_arm] for r in ordered]
    out = {}
    for key in METRICS:
        ratios = [y[key] / x[key] for x, y in zip(a, b)]
        g, lo, hi = cd.geo_ci(ratios)
        out[key] = dict(
            point=g,
            lo=lo,
            hi=hi,
            base=median(x[key] for x in a),
            cand=median(x[key] for x in b),
            wins=sum(r < 1.0 for r in ratios),
            saved=median(x[key] - y[key] for x, y in zip(a, b)),
        )
    ra = [x["rss_kb"] / 1024.0 for x in a]
    rb = [x["rss_kb"] / 1024.0 for x in b]
    out.update(
        rss_base=median(ra),
        rss_cand=median(rb),
        peak_base=max(ra),
        peak_cand=max(rb),
        rss=median(rb) / median(ra),
        delta=median(rb) - median(ra),
        worst=max(rb) - min(ra),
    )
    return out


def _interaction_stats(rounds_map, stock_arm, direct_arm, spell_arm, combo_arm):
    """Exact paired 2x2 interaction I = (combo / direct) / (spell / stock)."""
    require(len(rounds_map) == 16, f"expected 16 complete rounds, got {len(rounds_map)}")
    ordered = [rounds_map[k] for k in sorted(rounds_map)]
    out = {}
    for key in METRICS:
        ratios = [
            (r[combo_arm][key] / r[direct_arm][key]) / (r[spell_arm][key] / r[stock_arm][key])
            for r in ordered
        ]
        g, lo, hi = cd.geo_ci(ratios)
        out[key] = dict(point=g, lo=lo, hi=hi)
    return out


def verify(bundle, plan, pin):
    """Verify archive completeness, digests, bounds, hashes, and compute 2x2 contrasts."""
    def read(name):
        return json.loads((bundle / name).read_text())

    require(
        coop.registration_digest(read("plan.json")) == coop.registration_digest(plan),
        "wrong registration",
    )
    identity = read("identity.json")
    require(identity["pin"] == pin, "wrong ready pin")
    require(read("roles.json") == plan["roles"], "wrong roles")
    last = read("completeness.json")
    require(
        last["attempt"].startswith(RECIPE + "/")
        and last
        == coop.completeness(
            last["attempt"],
            identity["registration"],
            plan["batches"] - 1,
            plan["batches"],
        ),
        "not final",
    )
    rows = coop.verify(bundle, plan, identity)
    m = plan["measure"]
    by_short = {arm_short(a): a for a in m["arms"]}
    require(set(by_short) == set(ARM_KEYS), f"unexpected arm set: {sorted(by_short)}")
    cells = defaultdict(lambda: defaultdict(dict))
    for b, row in enumerate(rows):
        machine = row["machine"]
        require(machine["files"] == m["files"], "corpus digest mismatch")
        for path in [m["ab"], *m["builds"]]:
            sha = machine["executables"][path]
            require(
                re.fullmatch("[0-9a-f]{64}", sha) and m["builds"].get(path, sha) == sha,
                f"executable digest mismatch for {path}",
            )
        require(row["effort_seconds"] <= plan["batch_seconds"], "batch overrun")
        for s in row["samples"]:
            name = Path(s["file"]).stem
            require(
                name in EXPECT
                and s["termination"] == "success"
                and s["hash"] == EXPECT[name],
                f"failed run or wrong bytes on {name}",
            )
            spans = ("read_s", "api_s", "verify_s")
            for key in (*spans, "wall", "cpu", "rss_kb"):
                x = s[key]
                require(
                    type(x) in (float, int) and math.isfinite(x) and x > 0,
                    f"invalid {key} on {name}",
                )
            # wall: four decimals; each mark: six decimals.
            require(
                sum(s[k] for k in spans) <= s["wall"] + 0.000052,
                f"impossible timing on {name}",
            )
            cells[name, s["threads"]][b, s["round"]][s["arm"]] = s

    expected_keys = {(name, 10) for name in CORPORA}
    require(set(cells) == expected_keys, f"wrong cell grid: {sorted(cells)}")

    stock_a = by_short["stock"]
    direct_a = by_short["direct"]
    spell_a = by_short["spell"]
    combo_a = by_short["spell-direct"]
    return {
        "direct_vs_stock": {k: _pair_stats(v, stock_a, direct_a) for k, v in cells.items()},
        "spell_vs_stock": {k: _pair_stats(v, stock_a, spell_a) for k, v in cells.items()},
        "combo_vs_direct": {k: _pair_stats(v, direct_a, combo_a) for k, v in cells.items()},
        "combo_vs_stock": {k: _pair_stats(v, stock_a, combo_a) for k, v in cells.items()},
        "interaction": {
            k: _interaction_stats(v, stock_a, direct_a, spell_a, combo_a)
            for k, v in cells.items()
        },
    }


def _assess_pair(pair_out, *, rss_mode):
    """Evaluate one contrast (all 5 corpora at 10T) under the frozen decision rule."""
    require(set(pair_out) == {(name, 10) for name in CORPORA}, "wrong decision grid")
    primary = {k: v for k, v in pair_out.items() if k[0] in PRIMARY_CORPORA}
    notes, decisions = [], set()

    # Primary focal objective: Wikidata x4 10T must beat control on BOTH API and full paid wall.
    if pair_out[FOCAL]["api_s"]["hi"] >= 1.0:
        decisions.add("NOT-ESTABLISHED-API")
    if pair_out[FOCAL]["wall"]["hi"] >= 1.0:
        decisions.add("NOT-ESTABLISHED-WALL")

    for metric in ("api_s", "wall"):
        cells = [
            dict(
                corpus="wikidata" if name.startswith("wikidata") else "text",
                threads=t,
                **v[metric],
            )
            for (name, t), v in primary.items()
        ]
        status, lines = pt.assess(cells)
        notes.append(f"Primary {metric} {status}")
        notes.extend(lines)
        if status == "owner":
            decisions.add("OWNER")
        rand = pair_out["random", 10][metric]
        g = rand["point"]
        if g > 1.0:
            gains = [1.0 - c["point"] for c in cells if c["hi"] < 1.0]
            exc = g <= 1.06 and bool(gains) and all(c["lo"] <= 1.0 for c in cells)
            notes.append(f"Random 10T {metric} {g - 1.0:+.2%}")
            if g > 1.10:
                decisions.add("OWNER")
            elif g > 1.05 and not exc and max(gains, default=0.0) < 2.0 * (g - 1.0):
                decisions.add("DEFER")

    if rss_mode == "strict_spell":
        # Safe SelfDesc16 spelling replaces inline16+lens with slot16+long_spans; zero large bloat.
        if any(v["rss"] > 1.05 or v["worst"] > 8.0 for v in pair_out.values()):
            decisions.add("WEIGH-MEMORY")
    elif rss_mode == "rule4_direct":
        # Direct placement carries #3486's bounded rule-4 allowance (<= 64 MiB worst delta).
        if any(v["rss"] > 1.10 for v in pair_out.values()):
            substantial_api = any(
                v["api_s"]["hi"] < 1.0 and v["api_s"]["point"] <= 0.95
                for v in primary.values()
            )
            substantial_wall = any(
                v["wall"]["hi"] < 1.0 and v["wall"]["point"] <= 0.95
                for v in primary.values()
            )
            if (
                substantial_api
                and substantial_wall
                and max(v["worst"] for v in pair_out.values()) <= 64.0
            ):
                notes.append("RSS growth accepted under rule 4")
            else:
                decisions.add("WEIGH-MEMORY")
    else:
        raise ValueError(f"unknown rss_mode {rss_mode!r}")

    return sorted(decisions) or ["PASS"], notes


def decide(results):
    """Frozen joint decision across the 2x2 factorial.

    Every winning branch checks its own full guard + RSS criteria:
      - SCREEN-PASS-COMBINED: `spell-direct / direct` passes ALL focal (Wikidata x4 API & wall),
        primary guard (Wikidata x1, text-x8, text), random guard, and strict RSS gates, AND
        `spell-direct / stock` passes ALL focal, guard, and rule-4 RSS gates.
      - SCREEN-PASS-SPELL-ALONE: `spell-direct` did not clear on top of `direct`, BUT `spell / stock`
        independently passes ALL its own focal, primary guard, random guard, and strict RSS gates.
      - HOLD: neither passed; reports the exact blocking reasons for both routes.
    """
    combo_inc_d, combo_inc_notes = _assess_pair(
        results["combo_vs_direct"], rss_mode="strict_spell"
    )
    combo_tot_d, combo_tot_notes = _assess_pair(
        results["combo_vs_stock"], rss_mode="rule4_direct"
    )
    spell_alone_d, spell_alone_notes = _assess_pair(
        results["spell_vs_stock"], rss_mode="strict_spell"
    )

    if combo_inc_d == ["PASS"] and combo_tot_d == ["PASS"]:
        verdict = "SCREEN-PASS-COMBINED"
    elif spell_alone_d == ["PASS"]:
        verdict = "SCREEN-PASS-SPELL-ALONE"
    else:
        verdict = "HOLD"

    return {
        "verdict": verdict,
        "combo_vs_direct": (combo_inc_d, combo_inc_notes),
        "combo_vs_stock": (combo_tot_d, combo_tot_notes),
        "spell_vs_stock": (spell_alone_d, spell_alone_notes),
    }


def _fmt_metric(m):
    return (
        f"{m['base'] * 1e3:.2f}→{m['cand'] * 1e3:.2f} ms "
        f"{m['point']:.4f} [{m['lo']:.4f}, {m['hi']:.4f}] {m['wins']}/16"
    )


def _fmt_rate(name, m):
    if name not in BYTES:
        return "-"
    return "→".join(f"{BYTES[name] / 1e9 / m[k]:.3f}" for k in ("base", "cand"))


def _print_table(title, out):
    print(f"\n### {title}")
    print(
        "| file | T | API | paired API ms saved | API GB/s | wall | wall GB/s | CPU | "
        "peak RSS MiB (med, max) | RSS %, med & worst Δ MiB |"
    )
    print("|---|---|---|---|---|---|---|---|---|---|")
    for name in CORPORA:
        v = out[name, 10]
        print(
            f"| {name} | 10 | {_fmt_metric(v['api_s'])} | {v['api_s']['saved'] * 1e3:+.2f} | "
            f"{_fmt_rate(name, v['api_s'])} | {_fmt_metric(v['wall'])} | "
            f"{_fmt_rate(name, v['wall'])} | {_fmt_metric(v['cpu'])} | "
            f"{v['rss_base']:.1f}→{v['rss_cand']:.1f} ({v['peak_base']:.1f}→{v['peak_cand']:.1f}) | "
            f"{v['rss'] - 1.0:+.2%}, {v['delta']:+.1f}, {v['worst']:+.1f} |"
        )


def report(results):
    _print_table("direct / stock (#3528 placement reproduction)", results["direct_vs_stock"])
    _print_table("spell / stock (#3492 B3_movups alone)", results["spell_vs_stock"])
    _print_table(
        "spell-direct / direct (#3492 B3_movups incremental on #3528)",
        results["combo_vs_direct"],
    )
    _print_table(
        "spell-direct / stock (combined over 0.5.30 stock)", results["combo_vs_stock"]
    )
    print("\n### Exact paired 2x2 interaction I = (spell-direct/direct) / (spell/stock)")
    print("| file | T | API I [95% CI] | wall I [95% CI] | CPU I [95% CI] |")
    print("|---|---|---|---|---|")
    for name in CORPORA:
        iv = results["interaction"][name, 10]
        print(
            f"| {name} | 10 | "
            f"{iv['api_s']['point']:.4f} [{iv['api_s']['lo']:.4f}, {iv['api_s']['hi']:.4f}] | "
            f"{iv['wall']['point']:.4f} [{iv['wall']['lo']:.4f}, {iv['wall']['hi']:.4f}] | "
            f"{iv['cpu']['point']:.4f} [{iv['cpu']['lo']:.4f}, {iv['cpu']['hi']:.4f}] |"
        )
    j = decide(results)
    for key in ("combo_vs_direct", "combo_vs_stock", "spell_vs_stock"):
        ds, notes = j[key]
        print(f"\n{key}:", *ds)
        for line in notes:
            print(" ", line)
    print("\nFINAL VERDICT:", j["verdict"])


def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("bundle", nargs="?", type=Path)
    p.add_argument("pin")
    p.add_argument("--carry", action="store_true")
    args = p.parse_args()
    if args.carry == bool(args.bundle):
        p.error("use --carry PIN or BUNDLE PIN")
    plan = json.loads(REG.read_text())
    coop.validate(plan)
    require(not cm.validate_measure(plan), "invalid grid")
    carry(plan, args.pin)
    if args.bundle:
        report(verify(args.bundle, plan, args.pin))


if __name__ == "__main__":
    main()
