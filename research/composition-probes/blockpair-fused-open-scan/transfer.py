"""Frozen ColumnDirect physical screen; --readback DIR reproduces its verdict."""

import argparse
import hashlib
import itertools
import json
import math
import os
from pathlib import Path
import statistics
import subprocess
import sys
import time

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[2]
sys.path.insert(0, str(ROOT / "bench"))
from mtf_fold import paired_ratio_ci  # noqa: E402
from text_knee import (  # noqa: E402
    check_baseline_env, check_cpu_quota_unlimited, check_machine,
    materialize_wikidata, reference_bz2,
)

SOURCE = "287341f5843dbe03fb229935a3cd1f5c7bf26655"
SOURCE_PATHS = [".cargo", "rust-toolchain.toml", "src", "Cargo.toml", "Cargo.lock", "build.rs", "examples", "tests/common",
                "research/fused-scan-mtf", "research/parallel-bitstream-scan",
                "research/composition-probes/wide-overlaid-pipelined-open",
                "research/composition-probes/blockpair-fused-open-scan/src",
                "research/composition-probes/blockpair-fused-open-scan/Cargo.toml",
                "research/composition-probes/blockpair-fused-open-scan/Cargo.lock",
                "bench/wikidata.json", "bench/wikidata.py", "bench/text_knee.py", "bench/mtf_fold.py"]
PRIMARY = ("wikidata", "text")
GUARDS = ("records", "random", "pattern", "onebyte", "runs")
ARMS = ("base", "candidate", "shipped")
ROUNDS = 9
CELLS = [(c, t) for c in PRIMARY for t in (1, 4, 8, 12)] + [(c, t) for c in GUARDS for t in (1, 8)] + [("probe_text", t) for t in (1, 8)]


def save(path, data):
    path.write_text(json.dumps(data, indent=2, allow_nan=False) + "\n")


def command(args, **kw):
    return subprocess.run([str(x) for x in args], check=True, cwd=ROOT, **kw)


def cpu():
    return [int(x) for x in Path("/proc/stat").read_text().splitlines()[0].split()[1:]]


def settle():
    # At most 15 seconds of waiting per sample, with a 15-minute outer hard cap.
    for _ in range(75):
        before = cpu()
        time.sleep(0.2)
        after = cpu()
        delta = [b-a for a, b in zip(before, after)]
        total = sum(delta[:8])
        busy = (total-delta[3]-delta[4]) / max(total, 1) * os.cpu_count()
        if busy <= 2.0:
            return busy
    raise ValueError("background activity exceeds two logical CPUs")


def readback(out):
    meta = json.loads((out / "metadata.json").read_text())
    if meta["source"] != SOURCE:
        raise ValueError("source pin mismatch")
    rows = [json.loads(line) for line in (out / "rows.jsonl").read_text().splitlines()]
    if meta["smoke"]:
        return {"verdict": "SMOKE", "production_acceptance": False}
    expected = {(c, t, r, a, False) for c, t in CELLS for r in range(ROUNDS) for a in ARMS}
    expected |= {(c, 8, r, a, True) for c in PRIMARY for r in range(5) for a in ("aa0", "aa1")}
    observed = {(r["corpus"], r["threads"], r["round"], r["arm"], r["aa"]) for r in rows}
    if observed != expected or len(rows) != len(expected):
        raise ValueError("missing, duplicate or unexpected sample")
    for r in rows:
        reference = meta["corpora"][r["corpus"]]
        if (r["bytes"], r["sha256"]) != (reference["out"], reference["sha256"]):
            raise ValueError("output parity failure")
        if not all(math.isfinite(r[key]) for key in ("wall_ns", "rss_kib", "steal_fraction")):
            raise ValueError("nonfinite timing/resource/steal value")
        if r["wall_ns"] <= 0 or r["rss_kib"] <= 0 or r["fallback"]:
            raise ValueError("invalid timing/resource/fallback sample")
        if r["corpus"] in PRIMARY and r["arm"] != "shipped" and r["workers"] != r["threads"]:
            raise ValueError("requested worker concurrency not achieved")
        if r["steal_fraction"] > 0.005:
            raise ValueError("CPU steal above 0.5%")
    def values(c, t, arm, field, aa=False):
        return [r[field] for r in sorted(rows, key=lambda r: r["round"])
                if (r["corpus"], r["threads"], r["arm"], r["aa"]) == (c, t, arm, aa)]
    controls = {}
    for c in PRIMARY:
        ratio = paired_ratio_ci(values(c, 8, "aa1", "wall_ns", True), values(c, 8, "aa0", "wall_ns", True))
        controls[c] = ratio
        if not 0.97 <= ratio[0] <= 1.03:
            raise ValueError(f"{c} A/A geometric mean outside [0.97,1.03]")
    cells = []
    for c, t in CELLS:
        ratio = paired_ratio_ci(values(c,t,"candidate","wall_ns"), values(c,t,"base","wall_ns"))
        cells.append({"corpus": c, "threads": t, "wall_candidate_base": ratio,
                      "wall_candidate_shipped": paired_ratio_ci(values(c,t,"candidate","wall_ns"), values(c,t,"shipped","wall_ns")),
                      "base_ms": statistics.median(values(c,t,"base","wall_ns"))/1e6,
                      "candidate_ms": statistics.median(values(c,t,"candidate","wall_ns"))/1e6,
                      "rss_candidate_base": paired_ratio_ci(values(c,t,"candidate","rss_kib"), values(c,t,"base","rss_kib"))})
    primary = [c for c in cells if c["corpus"] in PRIMARY]
    regression = any(c["wall_candidate_base"][1] > 1 for c in primary)
    gain = any(c["wall_candidate_base"][2] < 1 for c in primary)
    verdict = "REGRESSES" if regression else "TRANSFERS" if gain else "INCONCLUSIVE"
    return {"verdict": verdict, "production_acceptance": False, "aa": controls, "cells": cells,
            "secondary_above_5pct": [c for c in cells if c["corpus"] in GUARDS and c["wall_candidate_base"][0] > 1.05],
            "rss_above_10pct": [c for c in cells if c["rss_candidate_base"][0] > 1.10]}


def run(out, smoke):
    check_baseline_env()
    if any(k.startswith("CARGO_PROFILE_RELEASE_") and v for k, v in os.environ.items()):
        raise ValueError("release profile overrides forbidden")
    for pin in (SOURCE, "88178376434fea67bcdb08db1eecc4f73f2ed1f6"):
        if subprocess.run(["git", "cat-file", "-e", pin + "^{commit}"], cwd=ROOT, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL).returncode:
            command(["git", "fetch", "--depth=1", "--no-tags", "origin", pin])
    if not smoke:
        check_machine(out)
        command(["git", "diff", "--exit-code", SOURCE, "--", *SOURCE_PATHS])
        version = command(["rustc", "--version"], capture_output=True, text=True).stdout
        if not version.startswith("rustc 1.99.1 "):
            raise ValueError("physical screen requires Rust 1.99.1")
    target = ROOT / "target/column-direct-transfer-build"
    env = {**os.environ, "CARGO_TARGET_DIR": str(target / "root")}
    command(["cargo", "build", "--release", "--locked", "--example", "ab", "--example", "windows"], env=env)
    probe_env = {**os.environ, "CARGO_TARGET_DIR": str(target / "probe")}
    command(["cargo", "build", "--release", "--locked", "--manifest-path", HERE / "Cargo.toml", "--bin", "transfer", "--bin", "blockpair-fused-open-scan"], env=probe_env)
    ab = target / "root/release/examples/ab"
    binary = target / "probe/release/transfer"
    facts = json.loads(command([ab, "env", "--facts"], capture_output=True, text=True).stdout)
    save(out / "environment.json", facts)
    if not smoke:
        check_cpu_quota_unlimited(facts)
    corp = out / "corpora"
    generated = command([ab, "gen", corp, "8"], capture_output=True, text=True)
    (out / "corpus-generation.txt").write_text(generated.stdout + generated.stderr)
    if "text source: pinned v0.5.22" not in generated.stderr:
        raise ValueError("pinned text corpus unavailable")
    if not smoke:
        probe_corp = out / "probe-corpora"
        command([target / "probe/release/blockpair-fused-open-scan", "dump-corpora", "--extra-dir", probe_corp])
        (corp / "probe_text.bz2").write_bytes((probe_corp / "text.bz2").read_bytes())
        wd = materialize_wikidata(corp, ROOT, target / "root/release/examples/windows")
        assert wd["wall_path"] == corp / "wikidata.bz2"
    selected = [("text", 1), ("text", 4)] if smoke else CELLS
    corpora = {name: {**reference_bz2(corp / f"{name}.bz2"),
                      "compressed_sha256": hashlib.sha256((corp / f"{name}.bz2").read_bytes()).hexdigest()}
               for name in sorted({c for c, _ in selected})}
    meta = {"smoke": smoke, "source": SOURCE,
            "ready_commit": command(["git","rev-parse","HEAD"], capture_output=True,text=True).stdout.strip(),
            "binary_sha256": hashlib.sha256(binary.read_bytes()).hexdigest(), "corpora": corpora,
            "rounds": 2 if smoke else ROUNDS}
    save(out / "metadata.json", meta)
    permutations = list(itertools.permutations(ARMS))
    with (out / "rows.jsonl").open("x") as stream:
        def sample(c, t, r, label, aa=False):
            arm = "base" if aa else label
            idle_busy = 0 if smoke else settle()
            before = cpu()
            result = command([binary, arm, t, corp / f"{c}.bz2"], capture_output=True, text=True, timeout=60)
            after = cpu()
            row = json.loads(result.stdout)
            row.update(corpus=c, threads=t, round=r, arm=label, aa=aa, idle_busy=idle_busy,
                       steal_fraction=(after[7]-before[7])/max(sum(b-a for a,b in zip(before[:8],after[:8])),1))
            stream.write(json.dumps(row)+"\n")
            stream.flush()
            ref = corpora[c]
            if (row["bytes"],row["sha256"]) != (ref["out"],ref["sha256"]):
                raise ValueError(f"byte parity failed {c}/{t}/{label}")
        if not smoke:
            for c in PRIMARY:
                for r in range(5):
                    for label in (("aa0","aa1") if r%2 == 0 else ("aa1","aa0")):
                        sample(c,8,r,label,True)
        for c, t in selected:
            for r in range(2 if smoke else ROUNDS):
                for arm in permutations[r % len(permutations)]:
                    sample(c,t,r,arm)
    return readback(out)


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("out", type=Path)
    parser.add_argument("--smoke", action="store_true")
    parser.add_argument("--readback", action="store_true")
    args = parser.parse_args()
    try:
        result = readback(args.out) if args.readback else run(args.out, args.smoke)
    except Exception as exc:
        save(args.out / "summary.json", {"verdict": "VOID", "reason": str(exc), "production_acceptance": False})
        (args.out / "outcome.txt").write_text(f"VOID: {exc}\n")
        raise
    save(args.out / "summary.json", result)
    (args.out / "outcome.txt").write_text(result["verdict"]+"\n")
    print(json.dumps(result, indent=2))


if __name__ == "__main__":
    main()
