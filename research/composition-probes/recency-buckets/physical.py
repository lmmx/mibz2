"""Verify and score the final dense reader bundle against its ready pin."""

import argparse
import json
import math
import re
import subprocess
import sys
from collections import defaultdict
from pathlib import Path
from statistics import median

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[2]
sys.path.insert(0, str(ROOT / "bench"))
import coop_decoder as cd
import coop_measure as cm
import cooperative as coop
import primary_tradeoff as pt

RECIPE = "bench-recency-buckets-i9"
REG = ROOT / "bench/cooperative" / (RECIPE + ".json")
EXPECT = {
    "wikidata": "a8830caee5c511a6",
    "text": "42f93fc1f921e585",
    "random": "cc6875414231a8c8",
    "records": "dfda3ff8d9d9f08f",
}
DENSE = ("random", "records")
WIDTHS = (1, 4, 10)
METRICS = ("wall", "cpu", "last_byte_s")
SIZES = {
    "wikidata": 209700196,
    "text": 55563809,
    "random": 32000000,
    "records": 38400000,
}


def require(ok, message):
    if not ok:
        raise ValueError(message)


def carry(plan, pin):
    require(re.fullmatch("[0-9a-f]{40}", pin), "expected a full SHA")
    src = [
        "src",
        "Cargo.toml",
        "Cargo.lock",
        "build.rs",
        "rust-toolchain.toml",
        "examples",
        "tests",
        "benches",
        "research/composition-probes/cycle-tape-emitter-i9/src",
    ]
    harness = [
        "bench/" + n + ".py"
        for n in ("cooperative", "coop_measure", "coop_decoder", "primary_tradeoff")
    ]
    probe = HERE.relative_to(ROOT)
    frozen = [
        probe / name
        for name in (
            "recency.rs",
            "checks.rs",
            "transfer.py",
            "child.sh",
            "inputs.py",
            "physical.py",
            "validate.py",
            "test_physical.py",
            "TRANSFER.md",
            "data/release/identity.jsonl",
        )
    ]
    frozen.extend(
        path for path in plan["measure"]["files"] if not path.startswith("corpora/")
    )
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
            probe,
            *src,
            *harness,
            *frozen,
            REG.relative_to(ROOT),
        ],
        cwd=ROOT,
        check=True,
    )
    print("Carried inputs", pin, coop.registration_digest(plan))


def verify(bundle, plan, pin):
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
    rows = coop.verify(bundle, plan, identity)  # checksums, accounting, verify_grid
    m = plan["measure"]
    cells = defaultdict(lambda: defaultdict(dict))
    for b, row in enumerate(rows):
        machine = row["machine"]
        require(machine["files"] == m["files"], "corpus digest mismatch")
        for path in [m["ab"], *m["builds"]]:
            sha = machine["executables"][path]
            require(
                re.fullmatch("[0-9a-f]{64}", sha) and m["builds"].get(path, sha) == sha,
                "executable digest mismatch",
            )
        require(0 < row["effort_seconds"] <= plan["batch_seconds"], "batch overrun")
        env = machine["env"]
        require(
            env["cores"] == 10
            and sorted(env["cpus_allowed"]) == list(range(20))
            and env["cpu_quota"]["state"] == "unlimited",
            "wrong i9 topology or quota",
        )
        for s in row["samples"]:
            name = Path(s["file"]).stem
            require(
                s["termination"] == "success" and s["hash"] == EXPECT[name],
                f"failed run or wrong bytes on {name}",
            )
            for key in (*METRICS, "rss_kb"):
                x = s[key]
                require(
                    type(x) in (float, int) and math.isfinite(x) and x > 0,
                    f"invalid {key} on {name}",
                )
            require(
                s["last_byte_s"] <= s["wall"] + 0.000052,
                f"delivery after finish on {name}",
            )
            cells[name, s["threads"]][b, s["round"]][s["arm"]] = s
    return {k: stats(pairs, m["arms"]) for k, pairs in cells.items()}


def stats(pairs, arms):
    require(len(pairs) == 16 and len(arms) == 2, "expected sixteen complete pairs")
    a, b = ([pair[arm] for pair in pairs.values()] for arm in arms)
    out = {}
    for key in METRICS:
        ratio = [y[key] / x[key] for x, y in zip(a, b)]
        g, lo, hi = cd.geo_ci(ratio)
        out[key] = {
            "point": g,
            "lo": lo,
            "hi": hi,
            "base": median(x[key] for x in a),
            "cand": median(x[key] for x in b),
            "wins": sum(x < 1 for x in ratio),
            "saved": median(x[key] - y[key] for x, y in zip(a, b)),
        }
    ra, rb = ([x["rss_kb"] / 1024 for x in arm] for arm in (a, b))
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


def verdict(out):
    require(set(out) == {(name, t) for name in EXPECT for t in WIDTHS}, "wrong grid")
    decisions = set()
    guards = [
        {"corpus": name, "threads": t, **v["wall"]}
        for (name, t), v in out.items()
        if name not in DENSE
    ]
    status, notes = pt.assess(guards)
    notes.append("Primary rule " + status)
    if any(c["lo"] > 1 for c in guards):
        decisions.add("PRIMARY-LOSS")
    if any(v["rss"] > 1.10 or v["worst"] > 64 for v in out.values()):
        decisions.add("WEIGH-MEMORY")
    for name in DENSE:
        for t in WIDTHS:
            v = out[name, t]
            if v["wall"]["lo"] > 1 or v["wall"]["point"] > 1.05 or v["cpu"]["lo"] > 1:
                decisions.add("DENSE-LOSS")
            if t == 1 and any(
                v[k]["point"] > 0.95 or v[k]["hi"] >= 1 for k in ("wall", "cpu")
            ):
                decisions.add("SINGLE-THREAD-NOT-ESTABLISHED")
            if t == 4 and (v["cpu"]["point"] > 0.95 or v["cpu"]["hi"] >= 1):
                decisions.add("CPU-NOT-ESTABLISHED")
    if not any(out[name, 4]["wall"]["hi"] < 1 for name in DENSE):
        decisions.add("NO-FOUR-THREAD-WALL-GAIN")
    if not any(c["hi"] < 1 for c in guards):
        notes.append("No independent primary win. Rule 1 prevents standalone adoption.")
    return sorted(decisions) or ["TRANSFER-TO-COMPOSITION"], notes


def report(out):
    def fmt(m):
        return (
            f"{m['base'] * 1e3:.2f}→{m['cand'] * 1e3:.2f} ms "
            f"{m['point']:.4f} [{m['lo']:.4f}, {m['hi']:.4f}] {m['wins']}/16"
        )

    print(
        "| File | T | Wall | Wall GB/s | CPU | Last byte | Peak RSS MiB median and max | Relative RSS, median and worst Δ MiB |"
    )
    print("|---|---|---|---|---|---|---|---|")
    for (name, t), v in sorted(out.items()):
        rate = "→".join(
            f"{SIZES[name] / 1e9 / v['wall'][k]:.3f}" for k in ("base", "cand")
        )
        print(
            f"| {name} | {t} | {fmt(v['wall'])} | {rate} | {fmt(v['cpu'])} | "
            f"{fmt(v['last_byte_s'])} | {v['rss_base']:.1f}→{v['rss_cand']:.1f}, "
            f"{v['peak_base']:.1f}→{v['peak_cand']:.1f} | "
            f"{v['rss'] - 1:+.2%}, {v['delta']:+.1f}, {v['worst']:+.1f} |"
        )
    decision, notes = verdict(out)
    print(*notes, sep="\n")
    print("DEVELOPMENT ONLY", *decision)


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
