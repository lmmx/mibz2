#!/usr/bin/env python3
"""One final reviewed S bundle. API wall time decides. Diagnostics never enter the test."""

import argparse
import json
import math
from pathlib import Path
import re
from statistics import fmean, median
import sys

import registration as reg
from prepare import ROOT, RUST, JCC, ARMS, PAIRS, require
from materialize import file_spec
from stage import INPUTS

sys.path.insert(0, str(ROOT / "bench"))
import cooperative as cp  # noqa: E402
from coop_decoder import geo_ci  # noqa: E402

X4 = "wikidata-x4"
LONG = "wikidata-distinct"
NROUND = 12
BLOCKS = {X4: 1724, "wikidata": 431, LONG: 3532, "text": 52}
SCAN = ("scan_launch", "scan", "scan_skew", "scan_join")
POOL = (
    "pool_launch",
    "pool_cap",
    "pool_join",
    "drain",
    "plan",
    "finish",
    "lock",
    "wait",
    "dispatch",
)
OTHER = (
    "route",
    "budget",
    "alloc",
    "validate",
    "growth",
    "serial_other",
    "drop",
    "shrink",
    "return",
)
CAPACITY = SCAN + POOL + OTHER
NESTED = (
    "wire",
    "wire_calls",
    "plans",
    "finishes",
    "bytes",
    "changed",
    "changed_bytes",
    "prefix_lag",
    "ready_lag",
    "epochs",
    "after_last_write_ns",
    "waits",
    "locks",
)
RESOURCE = ("cpu_us", "voluntary", "preempted", "minor", "major", "user_ticks", "system_ticks")
HOT = ("aa", "avx", "wire", "portable", "bits", "front", "chase", "spell")


def mask(value):
    ids = []
    for part in value.split(","):
        first, _, last = part.partition("-")
        lo, hi = int(first), int(last or first)
        require(0 <= lo <= hi < 65536, "bad CPU range")
        ids.extend(range(lo, hi + 1))
    return sorted(ids)


def check_regime(machine, ident):
    # The host writes identity. Inside Podman --hostname=housing names
    # the measuring process. The kernel, architecture and affinity agree.
    host = "housing" if "housing" in ident else ident["host"]
    require(
        machine["host"] == host
        and all(machine[key] == ident[key] for key in ["kernel", "machine", "affinity"]),
        "inconsistent machine identity",
    )
    env = machine["env"]
    ids = ident["affinity"]
    require(len(set(ids)) == len(ids) == 20 and env["cpus_allowed"] == ids, "unrestricted affinity")
    require(
        env["cores"] == len(env["core_cpus"]) == 10
        and sorted(i for group in env["core_cpus"] for i in mask(group)) == ids,
        "wrong core grouping",
    )
    require(env["cpu_quota"]["state"] == "unlimited", "limited or unknown CPU quota")


def check_code(meta, arm, pin):
    role, layout, diagnostic = ARMS[arm]
    expected = {
        "arm": arm,
        "decoder_base": reg.BASE,
        "pin": pin,
        "rustc": RUST,
        "source": INPUTS["src"],
        "role": role,
        "layout": layout,
        "rustflags": JCC if layout == "jcc32" else "",
        "diagnostic": diagnostic,
    }
    require(all(meta[k] == v for k, v in expected.items()), ("compiled identity", arm))
    require(re.fullmatch("[a-f0-9]{64}", meta["sha256"]), arm)
    top, *loops = meta["code"]
    fields = top.split()
    require(
        fields[:4] == ["file", arm, meta["sha256"], "disassembly"]
        and len(fields) == 5
        and re.fullmatch("[0-9a-f]{64}", fields[4]),
        ("disassembly", arm),
    )
    book = {l.split()[0]: l.split() for l in loops}
    require(len(loops) == len(book) and set(HOT + ("plan",)) <= set(book), ("missing loops", arm))
    require(("sparse" in book) == (role == "s"), ("wrong recovery path", arm))
    for k, l in book.items():
        require(
            len(l) == 12 and int(l[2]) > 0 and re.fullmatch("[0-9a-f]{20}", l[3]),
            ("wrong opcode report", k),
        )
        require(l[4::2] == ["vpmaskmovd", "vpmovzxwd", "vpmovmskb", "calls"], k)
    require(
        int(book["avx"][5]) >= 2
        and int(book["avx"][7]) >= 2
        and int(book["bits"][9]) > 0
        and int(book["aa"][5]) == 0,
        "missing vector instructions",
    )
    require({"aa", "avx"} <= set(book["wire"][-1].split(",")), "writer dispatch")
    plan = set(book["plan"][-1].split(","))
    require("wire" in plan and ("sparse" in plan) == (role == "s"), "plan call sites")
    return {k: book[k][2:10] for k in HOT}


def ledger(d, name, width, api, n):
    keys = CAPACITY + NESTED + ("api_ns", "capacity", "width", "active", "blocks", "gap")
    require(all(type(d[k]) is int and d[k] >= 0 for k in keys), "unsigned accounting fields")
    require(d["width"] == min(10, width) and 1 <= d["active"] <= d["width"], "wrong direct width")
    require(
        d["blocks"] == d["plans"] == d["finishes"] == BLOCKS[name] and d["bytes"] == n,
        "missing job or destination",
    )
    require(d["api_ns"] > 0 and abs(d["api_ns"] - api * 1e9) <= 501, "different clocks")
    require(
        d["capacity"] == d["api_ns"] * d["width"] == sum(d[k] for k in CAPACITY),
        "capacity does not close",
    )
    require(d["gap"] == d["capacity"] - d["plan"] - d["finish"], "gap identity")
    require(
        d["epochs"] > 0
        and d["wire"] <= d["plan"]
        and d["changed"] <= d["blocks"]
        and d["changed_bytes"] <= n,
        "invalid nested quantities",
    )
    require(d["plan"] > 0 and d["finish"] > 0, "empty service")
    if d["active"] == 1:
        require(d["changed_bytes"] == 0, "singleton owner changed")


def unpack(directory, pin, plan):
    require(re.fullmatch("[0-9a-f]{40}", pin), "expected 40 hex pin")
    cp.validate(plan)
    reg_hash = cp.registration_digest(plan)
    actual = json.loads((directory / "plan.json").read_text())
    require(cp.registration_digest(actual) == reg_hash, "wrong registration")
    ident = json.loads((directory / "identity.json").read_text())
    require(ident["pin"] == pin, "different pin")
    comp = json.loads((directory / "completeness.json").read_text())
    require(
        comp["attempt"].startswith(reg.NAME + "/")
        and comp
        == cp.completeness(comp["attempt"], reg_hash, plan["batches"] - 1, plan["batches"]),
        "not the complete attempt",
    )
    cm = cp.measure_module()
    batches = cp.verify(directory, plan, ident)
    cells, meta = {}, {}
    sources = {name: file_spec(name) for name in reg.FILES}
    require(plan["batches"] * plan["rounds_per_batch"] == NROUND, "rounds")
    for i, batch in enumerate(batches):
        machine = batch["machine"]
        require(machine["files"] == plan["measure"]["files"], "source hashes")
        require(
            machine["executables"][reg.CHILD] == plan["measure"]["builds"][reg.CHILD],
            "wrong child launcher",
        )
        require(machine["telemetry_check"] is True, "telemetry")
        check_regime(machine, ident)
        raw = machine["ab_records"]
        expected = cm.expected_cells(plan, cm.batch_rounds(plan, i))
        require(
            cm._match(raw, expected, plan["measure"]) == batch["samples"],
            "normalized samples differ from original",
        )
        for item, cell in zip(raw, expected, strict=True):
            r, f, t, label, _ = cell
            arm = label.split("@", 1)[0]
            name = Path(f).stem
            spec = sources[name]
            require(item["termination"] == "success" and item.get("err", "") == "", "child failed")
            require(
                item["parallel"] is True
                and mask(item["cpus"]) == ident["affinity"]
                and mask(item["cpus_allowed"]) == ident["affinity"],
                "changed affinity",
            )
            require(
                item["hash"] == spec["ab_hash"] and item["out"] == spec["decoded_bytes"],
                (name, arm, "output mismatch"),
            )
            for field in ("api_s", "read_s", "verify_s", "wall", "cpu", "rss_kb"):
                require(
                    type(item[field]) in (int, float)
                    and math.isfinite(item[field])
                    and item[field] > 0,
                    (field, name, t, arm),
                )
            require(
                item["api_s"] + item["verify_s"] + item["read_s"] <= item["wall"] + 0.000052,
                "impossible phase clocks",
            )
            require(item["sampler_s"] >= 0 and math.isfinite(item["sampler_s"]), "sampler")
            obs = item["call_resource"]
            require(all(type(obs[k]) is int and obs[k] >= 0 for k in RESOURCE), "resource record")
            require(obs["cpu_us"] > 0, "missing CPU")
            info = item["handoff_binary"]
            require(info == meta.setdefault(arm, info), ("unstable executable", arm))
            require(("handoff_ledger" in item) == ARMS[arm][2], "wrong diagnostic")
            if ARMS[arm][2]:
                ledger(item["handoff_ledger"], name, t, item["api_s"], item["out"])
            dst = cells.setdefault((name, t), {}).setdefault(r, {})
            require(arm not in dst, "duplicate arm")
            dst[arm] = item
    require(set(cells) == {(name, t) for name in reg.FILES for t in reg.WIDTHS}, "cell grid")
    for cell in cells.values():
        require(
            set(cell) == set(range(NROUND)) and all(set(x) == set(ARMS) for x in cell.values()),
            "incomplete pairs",
        )
    sig = {arm: check_code(meta[arm], arm, pin) for arm in ARMS}
    require(len({v["sha256"] for v in meta.values()}) == len(ARMS), "aliased children")
    for a, b in PAIRS:
        require(sig[a] == sig[b], (a, b, "unexpected hot loop differences"))
    return {k: [cell[r] for r in range(NROUND)] for k, cell in cells.items()}


def decide(data):
    for (name, _, _), (point, low, _, rss) in data.items():
        if rss > 1.02 or (low > 1 and (name != "text" or point > 1.015)):
            return "STOP"
    x, y = [data[X4, 10, b] for b in ("base", "base32")]
    if (
        x[2] < 1
        and y[0] < 1
        and all(
            data[name, t, b][0] < 1
            for name, t in ((X4, 20), (LONG, 10))
            for b in ("base", "base32")
        )
    ):
        return "GAIN"
    if x[0] < 1 and y[0] < 1:
        return "DIRECTION ONLY"
    return "UNRESOLVED"


def forecast(name, t):
    if t < 10 or name == "text":
        return (1, 0.01)
    return ({X4: 0.9912, LONG: 0.991, "wikidata": 0.993}[name], 0.015)


def paired(cells):
    result = {}
    print("API ms and S/base paired ratios, 95% log t intervals. RSS is a ratio of medians.")
    print("layout input request base_ms S_ms point lower upper rss prediction error in_band")
    for a, b in PAIRS[:2]:
        for (name, t), rows in sorted(cells.items()):
            med = {arm: 1e3 * median(row[arm]["api_s"] for row in rows) for arm in (a, b)}
            rss = [median(row[arm]["rss_kb"] for row in rows) for arm in (a, b)]
            est, lo, hi = geo_ci([row[b]["api_s"] / row[a]["api_s"] for row in rows])
            pred, margin = forecast(name, t)
            ratio = rss[1] / rss[0]
            result[name, t, a] = (est, lo, hi, ratio)
            print(
                ARMS[a][1],
                name,
                t,
                f"{med[a]:.4f} {med[b]:.4f} {est:.6f} {lo:.6f}",
                f"{hi:.6f} {ratio:.6f} {pred:.4f} {est - pred:+.6f} {abs(est - pred) <= margin}",
            )
            if name == X4 and t == 10:
                print(
                    "target",
                    ARMS[a][1],
                    f"{838.800784 / med[b]:.5f} GB/s",
                    f"forecast_ms_error={med[b] - 124.66:+.5f} remaining_ms={med[b] - 83.8800784:+.5f}",
                )
    print(
        "Resource medians. wall/cpu include IO and checking. Times ms, RSS KiB. Ticks as in proc(5)."
    )
    print(
        "input request arm read api verify wall cpu rss sampler call_cpu voluntary",
        "preempted minor major user_ticks system_ticks",
    )
    for (name, t), rows in sorted(cells.items()):
        for a in ARMS:
            clocks = [
                1000 * median(row[a][f] for row in rows)
                for f in ("read_s", "api_s", "verify_s", "wall", "cpu")
            ]
            rss = median(row[a]["rss_kb"] for row in rows)
            sampler = median(row[a]["sampler_s"] for row in rows) * 1000
            res = [median(row[a]["call_resource"][k] for row in rows) for k in RESOURCE]
            res[0] /= 1000
            print(name, t, a, *(f"{x:.4f}" for x in clocks + [rss, sampler] + res))
    return result


def account(cells):
    print("Mean elapsed ms per scanning place, including idle capacity. Wire is inside planning.")
    print("input request meter API W decode G/W", *CAPACITY, "wire")
    for (name, t), rows in sorted(cells.items()):
        for a in PAIRS[2]:
            tab = [r[a]["handoff_ledger"] for r in rows]
            w = min(t, 10)
            vals = [
                fmean(d[k] for d in tab) / w / 1e6 for k in ("capacity", "gap", *CAPACITY, "wire")
            ]
            require(len({d["active"] for d in tab}) == 1, "variable decode width")
            print(
                name, t, a, f"{vals[0]:.6f}", w, tab[0]["active"], *(f"{v:.6f}" for v in vals[1:])
            )
            share = sum(d["changed_bytes"] for d in tab) / sum(d["bytes"] for d in tab)
            print(
                "nested",
                name,
                t,
                a,
                "finish_bytes_on_other_thread",
                f"{share:.6f}",
                *(f"{k}={fmean(d[k] for d in tab):.3f}" for k in NESTED),
            )
    print("Summed plan+finish work relative to the forced singleton. These are not elapsed ratios.")
    for name in reg.FILES:
        for a in PAIRS[2]:
            work = []
            for t in reg.WIDTHS:
                obs = [r[a]["handoff_ledger"] for r in cells[name, t]]
                work.append(fmean(d["plan"] + d["finish"] for d in obs))
            print(
                name, a, *(f"{t}={v / work[0]:.5f}" for t, v in zip(reg.WIDTHS, work, strict=True))
            )
    r10 = cells[X4, 10]
    b = [r["meter"]["handoff_ledger"] for r in r10]

    def report(label, value, forecast, lo, hi):
        print(
            label,
            f"estimate={value:.5f} forecast={forecast:.5f} error={value - forecast:+.5f}",
            f"in_band={lo <= value <= hi}",
        )

    def per(k):
        return fmean(d[k] for d in b) / 10e6

    print("Wikidata x4 predictions, diagnostic control")
    report("G/10 ms", per("gap"), 7.5, 4, 13)
    report("scan/10 ms", per("scan"), 1, 0.5, 2)
    print(f"exit_skew_ms={per('drain'):.6f} below_1.3={per('drain') < 1.3}")
    share = sum(d["changed_bytes"] for d in b) / sum(d["bytes"] for d in b)
    print(f"changed_bytes_share={share:.6f} over_half={share > 0.5}")
    for field, expected in (
        ("epochs", 1),
        ("active", 10),
        ("wire_calls", 928),
        ("plans", 1724),
        ("finishes", 1724),
    ):
        observed = sorted({d[field] for d in b})
        print(field, observed, "forecast", expected, "match", observed == [expected])
    report("wiring/10 ms", per("wire"), 5.3, 3, 9)
    wire = geo_ci(
        [r["meter-s"]["handoff_ledger"]["wire"] / r["meter"]["handoff_ledger"]["wire"] for r in r10]
    )
    report("paired_wire", wire[0], 0.75, 0.6, 0.95)
    reliable = True
    for a, m in zip(PAIRS[0], PAIRS[2], strict=True):
        ratio = median(r[m]["api_s"] for r in r10) / median(r[a]["api_s"] for r in r10)
        is_ok = 0.95 <= ratio <= 1.05
        print(m, f"meter_over_public={ratio:.6f}", "within_5pct", is_ok)
        reliable = reliable and is_ok
    print("projection", "permitted with caveats" if reliable else "UNRELIABLE")
    for arm in ARMS:
        used = [r[arm] for r in r10]
        # The process CPU includes the sampler and a few microseconds outside API marks.
        hole = fmean(r["api_s"] * 1000 - r["call_resource"]["cpu_us"] / 10000 for r in used)
        sensitivity = fmean(r["sampler_s"] * 100 for r in used)
        print(arm, f"CPU_shortfall/10_ms={hole:.5f} whole_sampler_sensitivity_ms={sensitivity:.5f}")
        if arm == "meter":
            report("process occupancy shortfall", hole, 5, 2, 8)
        q = median(r[arm]["api_s"] for r in cells[X4, 20]) / median(r["api_s"] for r in used)
        print(arm, f"20_over_10={q:.5f} within_3pct={0.97 <= q <= 1.03}")


def evaluate(directory, pin, plan):
    cells = unpack(directory, pin, plan)
    results = paired(cells)
    account(cells)
    return decide(results)


if __name__ == "__main__":
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument("pin")
    cli.add_argument("bundle", type=Path)
    args = cli.parse_args()
    try:
        print(evaluate(args.bundle, args.pin, reg.verify()))
    except (
        KeyError,
        ValueError,
        TypeError,
        IndexError,
        ArithmeticError,
        OSError,
        RuntimeError,
    ) as e:
        print("VOID", e)
        sys.exit(1)
