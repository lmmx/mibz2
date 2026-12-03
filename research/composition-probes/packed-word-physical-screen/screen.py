"""Bounded #2396 physical transfer screen; registration.md freezes the contract."""
from __future__ import annotations

import bz2
import hashlib
import json
import math
import os
from pathlib import Path
import random
import statistics
import subprocess
import sys
import time

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[2]
sys.path.insert(0, str(ROOT / "bench"))
from mtf_fold import paired_ratio_ci  # noqa: E402
from text_knee import (  # noqa: E402
    InvalidRun, check_baseline_env, check_cpu_quota_unlimited, check_machine,
    materialize_wikidata, reference_bz2, sha256_file,
)

SOURCE = "c70915b1bb9dd27d294d0d3f9f11f757908f8f00"
INPUT_PATHS = ("src", "Cargo.toml", "Cargo.lock", "build.rs", "examples",
               "research/fused-scan-mtf", "research/parallel-bitstream-scan",
               "research/composition-probes/packed-word-direct-slab-open")
PRIMARY = ("wikidata", "text")
GUARDS = ("records", "random", "runs", "pattern", "onebyte", "rle_dense_open")
THREADS = (1, 4, 8, 12)
ARMS = ("base", "cand", "aa")
ROUNDS = 12
CELLS = tuple((c, t) for c in PRIMARY for t in THREADS) + tuple(
    (c, t) for c in GUARDS for t in (1, 8))
SEED = 2396
X4_SHA256 = "0b820d14299af637bf7f644d172f5efe91ad59e169cf2a50bd0962f5c89ce08e"
MAX_SECONDS = 1200


def save(path, obj):
    path.write_text(json.dumps(obj, indent=2, allow_nan=False) + "\n")


def command(*args, **kw):
    return subprocess.check_output(args, cwd=ROOT, text=True, **kw).strip()


def spread(xs):
    q = statistics.quantiles(xs, n=4)
    return (q[2] - q[0]) / statistics.median(xs)


def analyse(rows, expected=CELLS, rounds=ROUNDS):
    """Fail closed on the complete registered matrix, pairing, parity and A/A controls."""
    indexed = {}
    for r in rows:
        key = (r["corpus"], r["threads"], r["round"], r["arm"])
        if key in indexed:
            return {"verdict": "VOID", "reason": "duplicate sample"}
        if any(not math.isfinite(r[k]) or r[k] <= 0 for k in ("wall_ns", "rss_kib", "bytes")):
            return {"verdict": "VOID", "reason": "invalid positive sample"}
        indexed[key] = r
    keys = {(c, t, n, a) for c, t in expected for n in range(rounds) for a in ARMS}
    if set(indexed) != keys:
        return {"verdict": "VOID", "reason": "incomplete or unexpected sample matrix"}
    cells = []
    for c, t in expected:
        armrows = {a: [indexed[c, t, n, a] for n in range(rounds)] for a in ARMS}
        parity = {(r["bytes"], r["sha256"]) for rs in armrows.values() for r in rs}
        if len(parity) != 1:
            return {"verdict": "VOID", "reason": "parity changed within cell"}
        times = {a: [r["wall_ns"] for r in rs] for a, rs in armrows.items()}
        ratio, lo, hi = paired_ratio_ci(times["cand"], times["base"])
        aa, alo, ahi = paired_ratio_ci(times["aa"], times["base"])
        valid = all(spread(v) <= .20 for v in times.values())
        valid &= not ((alo > 1 or ahi < 1) and abs(aa - 1) > .02)
        rss = paired_ratio_ci([r["rss_kib"] for r in armrows["cand"]],
                              [r["rss_kib"] for r in armrows["base"]])[0]
        label = "INVALID" if not valid else "HARM" if lo > 1 else "WIN" if hi < 1 else "NEUTRAL"
        cells.append({"corpus": c, "threads": t, "class": label, "ratio": ratio,
                      "lo": lo, "hi": hi, "aa_ratio": aa, "aa_ci95": [alo, ahi],
                      "rss_ratio": rss, "base_ms": statistics.median(times["base"]) / 1e6,
                      "cand_ms": statistics.median(times["cand"]) / 1e6,
                      "base_rss_kib": statistics.median(r["rss_kib"] for r in armrows["base"]),
                      "cand_rss_kib": statistics.median(r["rss_kib"] for r in armrows["cand"])})
    primary = [c for c in cells if c["corpus"] in PRIMARY]
    verdict = ("REGRESSES" if any(c["class"] == "HARM" for c in primary)
               else "INCONCLUSIVE" if any(c["class"] == "INVALID" for c in cells)
               else "TRANSFERS" if any(c["class"] == "WIN" for c in primary)
               else "NO-TRANSFER")
    return {"verdict": verdict, "cells": cells,
            "scope": "diagnostic only; secondary and RSS costs require policy assessment before adoption"}


def validate_inputs(observed):
    expected = json.loads((HERE / "inputs.json").read_text())
    if observed != expected:
        raise InvalidRun("corpus fingerprints differ from frozen inputs.json")


def main(out, smoke=False):
    started = time.monotonic()
    out.mkdir(parents=True, exist_ok=False)
    rows = []
    try:
        check_baseline_env()
        if not smoke:
            check_machine(out)
            if command("git", "status", "--porcelain", "--untracked-files=no"):
                raise InvalidRun("dirty checkout")
            if not command("rustc", "--version").startswith("rustc 1.99.1 "):
                raise InvalidRun("registered Rust 1.99.1 required")
            if command("git", "diff", SOURCE, "HEAD", "--", *INPUT_PATHS):
                raise InvalidRun("decoder or generator differs from frozen source")
        target = ROOT / "target" / "packed-word-physical-screen"
        env = dict(os.environ, CARGO_TARGET_DIR=str(target))
        subprocess.run(["cargo", "build", "--release", "--locked", "--manifest-path", str(HERE / "Cargo.toml")],
                       cwd=ROOT, env=env, check=True, timeout=300)
        driver = target / "release" / "packed-word-physical-screen"
        corp = out / "corpora"
        corp.mkdir()
        if smoke:
            raw = bytes(range(256)) * 600
            (corp / "text.bz2").write_bytes(bz2.compress(raw, compresslevel=1))
            (corp / "records.bz2").write_bytes(bz2.compress(raw[::-1], compresslevel=1))
            cells = (("text", 1), ("text", 4), ("records", 8))
            rounds = 2
        else:
            subprocess.run(["cargo", "build", "--release", "--locked", "--example", "ab", "--example", "windows"],
                           cwd=ROOT, env=env, check=True, timeout=300)
            ab = target / "release/examples/ab"
            facts = json.loads(command(str(ab), "env", "--facts"))
            check_cpu_quota_unlimited(facts)
            save(out / "env-facts.json", facts)
            wd = materialize_wikidata(corp, ROOT, target / "release/examples/windows")
            if wd["wall_bz2_sha256"] != X4_SHA256:
                raise InvalidRun("Wikidata x4 hash mismatch")
            gen = subprocess.run([str(ab), "gen", str(corp), "4"], cwd=ROOT,
                                 capture_output=True, text=True, check=True, timeout=180)
            (out / "generator.txt").write_text(gen.stdout + gen.stderr)
            if "text source: pinned" not in gen.stderr:
                raise InvalidRun("pinned text was not used")
            subprocess.run([str(driver), "gen-rle", str(corp / "rle_dense_open.bz2")], check=True, timeout=60)
            cells, rounds = CELLS, ROUNDS
        refs = {c: reference_bz2(corp / f"{c}.bz2") for c in sorted({name for name, _ in cells})}
        meta = {"source": SOURCE, "head": command("git", "rev-parse", "HEAD"), "smoke": smoke,
                "rustc": command("rustc", "-Vv"), "seed": SEED,
                "binary_sha256": sha256_file(driver), "rounds": rounds,
                "corpora": {c: dict(ref, compressed_sha256=sha256_file(corp / f"{c}.bz2")) for c, ref in refs.items()}}
        if not smoke:
            validate_inputs(meta["corpora"])
        save(out / "meta.json", meta)
        cells = list(cells)
        random.Random(SEED).shuffle(cells)
        with (out / "samples.jsonl").open("w") as log:
            for c, t in cells:
                ref = refs[c]
                for n in range(rounds):
                    # All six permutations across consecutive rounds; each arm has equal position.
                    orders = (("base", "cand", "aa"), ("aa", "cand", "base"),
                              ("cand", "aa", "base"), ("base", "aa", "cand"),
                              ("aa", "base", "cand"), ("cand", "base", "aa"))
                    for a in orders[n % 6]:
                        left = MAX_SECONDS - (time.monotonic() - started)
                        if left <= 0:
                            raise InvalidRun("20-minute attempt cap reached; no automatic repeat")
                        # Fresh process gives an independent per-arm high-water RSS; input read is untimed.
                        time.sleep(0 if smoke else .15)
                        result = command(str(driver), str(corp / f"{c}.bz2"), a, str(t),
                                         str(ref["out"]), ref["sha256"], timeout=min(90, left))
                        wall, rss, size, digest = result.split("\t")
                        if int(size) != ref["out"] or digest != ref["sha256"]:
                            raise InvalidRun("driver reference mismatch")
                        row = {"corpus": c, "threads": t, "round": n, "arm": a,
                               "wall_ns": int(wall), "rss_kib": int(rss), "bytes": int(size), "sha256": digest}
                        rows.append(row)
                        log.write(json.dumps(row) + "\n")
                        log.flush()
                print(f"finished {c}/{t}", flush=True)
        result = analyse(rows, cells, rounds)
        if smoke:
            result["verdict"] = "SMOKE-NOT-EVIDENCE"
        save(out / "results.json", result)
        (out / "outcome.txt").write_text(result["verdict"] + "\n")
        return 0
    except (InvalidRun, subprocess.SubprocessError, ValueError, OSError) as error:
        save(out / "results.json", {"verdict": "VOID", "reason": str(error)})
        (out / "outcome.txt").write_text(f"VOID: {error}\n")
        return 1


if __name__ == "__main__":
    sys.exit(main(Path(sys.argv[1]).resolve(), "--smoke" in sys.argv[2:]))
