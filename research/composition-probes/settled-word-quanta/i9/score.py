"""Require a final cooperative attempt with six verified binaries before scoring."""

from __future__ import annotations

import argparse
import json
import math
import re
import subprocess
import sys
from pathlib import Path
from statistics import median

from assemble import BASE, FLAGS, HERE, REPO, digest
from parity import require
from roles import (
    ARMS,
    CONTROLLER,
    FILES,
    FROZEN,
    LABELS,
    OUTPUTS,
    PLAN,
    RECIPE,
    WRAPPER,
    X4,
    X4_OUTPUT,
    check_role,
)

sys.path.insert(0, str(REPO / "bench"))
import coop_decoder as cd
import coop_measure as cm
import cooperative as coop
import primary_tradeoff as tradeoff

INVESTIGATION = "decoder-composition--settled-word-quanta"
FOCAL = "wikidata-x4"
EXPECTED = 48
PRIMARY = (FOCAL, "wikidata", "text-x8", "text")
METRICS = ("api_s", "wall", "cpu", "rss_kb", "read_s", "verify_s")
FEATURES = "-C target-feature=+avx2,+pclmulqdq,+sse4.1,+ssse3"
INPUTS = [
    "src",
    "Cargo.toml",
    "Cargo.lock",
    "build.rs",
    ".cargo",
    "rust-toolchain.toml",
    "examples",
    "benches",
    "bench/cooperative.py",
    "bench/coop_measure.py",
    "bench/coop_decoder.py",
    "bench/primary_tradeoff.py",
]


def load(path):
    return json.loads(path.read_bytes())


def registration(plan):
    require(plan["schema"] == 2 and plan["investigation"] == INVESTIGATION, "investigation")
    require(
        plan["purpose"] == "transfer-confirmation" and plan["roles"]["baseline"] == BASE, "roles"
    )
    require(set(plan["roles"]) == {"baseline", "candidate"}, "unexpected role")
    require((plan["batches"], plan["rounds_per_batch"], plan["warmups"]) == (2, 24, 1), "rounds")
    require(plan["batches"] * plan["rounds_per_batch"] == EXPECTED, "unbalanced pairs")
    m = plan["measure"]
    require(m["ab"] == CONTROLLER and m["arms"] == ARMS and m["threads"] == [10], "arm grid")
    require(m["files"] == FILES and list(m["files"]) == list(FILES), "corpora")
    require(m["builds"] == {p: digest(REPO / p) for p in (WRAPPER, CONTROLLER)}, "wrappers")
    require(
        m["args"] == ["--settle", "0", "--unpinned", "--prespin-ms", "100", "--sysfs-state"],
        "changed regime",
    )
    require("env.sq_builds" in m["regime"]["equal"], "unbound binary receipts")
    require(m["settle"] == {"seconds": 30, "interval": 1}, "missing preflight")
    require(not cm.validate_measure(plan), cm.validate_measure(plan))
    coop.validate(plan)


def carry(plan, pin):
    registration(plan)
    require(re.fullmatch("[a-f0-9]{40}", pin), "full pin required")

    def git(*args):
        return subprocess.check_output(["git", *map(str, args)], cwd=REPO)

    candidate = plan["roles"]["candidate"]
    probe = HERE.parent.relative_to(REPO)
    reg = PLAN.relative_to(REPO)
    git("merge-base", "--is-ancestor", candidate, pin)
    git("diff", "--exit-code", "--quiet", BASE, candidate, "--", *INPUTS)
    git("diff", "--exit-code", "--quiet", candidate, pin, "--", *INPUTS, probe)
    git("diff", "--exit-code", "--quiet", pin, "--", *INPUTS, probe, reg)
    require(git("show", pin + ":" + str(reg)) == PLAN.read_bytes(), "changed registration bytes")
    require(
        not git("status", "--porcelain", "--untracked-files=all", "--", probe),
        "uncommitted overlay inputs",
    )
    return coop.registration_digest(plan)


def count_of(check):
    # No tuning or scaling when the event was missing or multiplexed.
    times = (check.get("perf_times_ns") or {}).get("instructions")
    value = check.get("instructions")
    if (
        type(value) is not int
        or value <= 0
        or not times
        or len(times) != 2
        or type(times[0]) is not int
        or times[0] <= 0
        or times[0] != times[1]
        or "instructions" in (check.get("perf_multiplexed") or [])
        or check.get("perf_scope") not in ("user", "user+kernel")
        or any(x["counter"] == "instructions" for x in check.get("perf_ctl_errors") or [])
    ):
        return None
    return value


def machine(info, plan, pin, identity, frozen):
    m = plan["measure"]
    require(info["files"] == FILES and info["executables"] == m["builds"], "batch inputs")
    expected_host = "housing" if "housing" in identity else identity["host"]
    require(info["host"] == expected_host, "execution host")
    for k in ("kernel", "machine", "affinity"):
        require(info[k] == identity[k], "machine mismatch " + k)
    env = info["env"]
    require(
        env["facts"] == "ab env --facts/1"
        and env["cpus_allowed"] == info["affinity"]
        and len(set(info["affinity"])) == env["cpus"] >= 10,
        "CPU allowance",
    )
    receipt = env["sq_builds"]
    checks = info["settle"]["sq_checks"]
    require(receipt["pin"] == pin and receipt["joined"] == X4, "pin or joined input")
    bins = receipt["arms"]
    require(set(bins) == set(LABELS) == set(checks), "missing role")
    require(len(set(r["executable"] for r in bins.values())) == len(LABELS), "duplicate binary")
    for label, entry in bins.items():
        check_role(label, entry, frozen)
        c = checks[label]
        require(
            c["executable"] == entry["executable"]
            and c["sha256"] == X4_OUTPUT
            and (c["out"], c["hash"]) == OUTPUTS[FOCAL],
            "wrong preflight",
        )
    counters = {}
    for layout, flags in FLAGS.items():
        stock = bins["matched-" + layout]
        trial = bins["trial-" + layout]
        require(
            stock["flags"] == trial["flags"] == (flags + " " + FEATURES).strip(), "mismatched ISA"
        )
        require(
            stock["lock"] == trial["lock"]
            and stock["harness"] == trial["harness"]
            and stock["source"] != trial["source"],
            "mismatched build",
        )
        a, b = [checks[k + "-" + layout] for k in ("matched", "trial")]
        x, y = map(count_of, (a, b))
        comparable = bool(x and y and a["perf_scope"] == b["perf_scope"])
        counters[layout] = dict(matched=x, trial=y, difference=y - x if comparable else None)
    return counters


def verify(bundle, plan, pin, frozen=None):
    registration(plan)
    if frozen is None:
        frozen = load(FROZEN)
    require(
        load(bundle / "plan.json") == plan and load(bundle / "roles.json") == plan["roles"],
        "wrong plan or roles",
    )
    identity = load(bundle / "identity.json")
    require(identity["pin"] == pin, "wrong ready pin")
    last = load(bundle / "completeness.json")
    require(
        re.fullmatch(re.escape(RECIPE) + r"/[0-9]{8}T[0-9]{6}Z-" + pin[:12], last["attempt"]),
        "wrong attempt",
    )
    require(
        last
        == coop.completeness(
            last["attempt"], identity["registration"], plan["batches"] - 1, plan["batches"]
        ),
        "partial evidence",
    )
    rows = coop.verify(bundle, plan, identity)
    data = {k: [{} for _ in range(EXPECTED)] for k in OUTPUTS}
    counts = []
    for row in rows:
        counts.append(machine(row["machine"], plan, pin, identity, frozen))
        for s in row["samples"]:
            stem = Path(s["file"]).stem
            require(
                s["hash"] == OUTPUTS[stem][1] and s["termination"] == "success" and s["err"] == "",
                "wrong output or error on " + stem,
            )
            for k in METRICS:
                x = s[k]
                require(type(x) in (int, float) and math.isfinite(x) and x > 0, "invalid " + k)
            # whole() marks three spans. It never marks the streaming end.
            require("last_byte_s" not in s, "unexpected streaming mark")
            total = s["read_s"] + s["api_s"] + s["verify_s"]
            require(total <= s["wall"] + 0.000052, "impossible timing")
            pair = data[stem][s["round"]]
            name = s["arm"].split("@")[0]
            require(name not in pair, "duplicated arm")
            pair[name] = s
    for pairs in data.values():
        require(all(set(p) == set(LABELS) for p in pairs), "incomplete pairs")
    return data, counts


def compare(pairs, layout, metric):
    values = {
        role: [p[role + "-" + layout][metric] for p in pairs]
        for role in ("plain", "matched", "trial")
    }
    ratios = [x / y for x, y in zip(values["trial"], values["matched"])]
    point, lo, hi = cd.geo_ci(ratios)
    units = "MiB" if metric == "rss_kb" else "ms"
    factor = 1 / 1024 if metric == "rss_kb" else 1000
    centers = {k: factor * median(v) for k, v in values.items()}
    return dict(
        point=point,
        lo=lo,
        hi=hi,
        units=units,
        medians=centers,
        delta=centers["trial"] - centers["matched"],
        batches=[cd.geo_ci(ratios[i : i + 24])[0] for i in (0, 24)],
    )


def guardrails(rows, metric):
    def cell(stem):
        v = rows[stem][metric]
        return dict(
            corpus=stem.split("-")[0], threads=10, **{k: v[k] for k in ("point", "lo", "hi")}
        )

    status, details = tradeoff.assess([cell(k) for k in PRIMARY])
    losses = [k for k in PRIMARY if rows[k][metric]["lo"] > 1]
    rand = rows["random"][metric]
    large = rand["lo"] > 1 and rand["point"] > 1.05
    return dict(
        primary=status,
        details=details,
        losses=losses,
        random_flag=large,
        clear=status != "owner" and not large,
    )


def evaluate(data, counts):
    layouts = {}
    for layout in FLAGS:
        rows = {
            stem: {k: compare(pairs, layout, k) for k in METRICS} for stem, pairs in data.items()
        }
        main = rows[FOCAL]["api_s"]
        for stem in rows:
            medians = rows[stem]["api_s"]["medians"]
            rows[stem]["GB_s"] = {k: OUTPUTS[stem][0] / 1e6 / v for k, v in medians.items()}
        guards = {k: guardrails(rows, k) for k in ("api_s", "wall")}
        memory = {
            stem: dict(growth=rows[stem]["rss_kb"]["point"] - 1, MiB=rows[stem]["rss_kb"]["delta"])
            for stem in rows
            if rows[stem]["rss_kb"]["point"] > 1.10
        }
        layouts[layout] = dict(
            cells=rows,
            guards=guards,
            report_rss=memory,
            win=main["hi"] < 1,
            loss=main["lo"] > 1,
            clear=all(g["clear"] for g in guards.values()),
        )
    term = list(layouts.values())
    # This is an information objective. A supported gain in D with
    # neutral J remains visible under the standing performance policy.
    if any(not v["clear"] or v["loss"] for v in term):
        verdict = "harm or guard conflict"
    elif all(v["win"] for v in term):
        verdict = "both layouts faster"
    elif any(v["win"] for v in term):
        verdict = "one layout faster"
    else:
        verdict = "unresolved"
    diffs = [r["difference"] for batch in counts for r in batch.values()]
    counter = (
        "unavailable"
        if None in diffs
        else ("lower in every check" if all(x < 0 for x in diffs) else "miss")
    )
    return dict(
        verdict=verdict,
        layouts=layouts,
        preflight_instructions=counts,
        counter=counter,
        pairs=EXPECTED,
    )


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--carry", required=True, metavar="PIN")
    parser.add_argument("bundle", nargs="?", type=Path)
    args = parser.parse_args()
    plan = load(PLAN)
    checksum = carry(plan, args.carry)
    result = dict(pin=args.carry, registration=checksum)
    if args.bundle is not None:
        result.update(evaluate(*verify(args.bundle, plan, args.carry)))
    print(json.dumps(result, sort_keys=True, indent=2, allow_nan=False))


if __name__ == "__main__":
    main()
