#!/usr/bin/env python3
"""Frozen physical i9 oracle-crossing composition (decoder-composition--oracle-crossing-composition).

Registration: research/composition-probes/oracle-crossing-composition/README.md (frozen before
data). Recipe: `just bench-oracle-crossing-composition` (physical.sh). Copied from the frozen 2x2
scorer (research/composition-probes/oracle-crossing-2x2/physical.py at 8133626c); only the arms,
the names and the decision rule differ. Diagnostic only: no production change, adoption or
release gate.

    python3 physical.py run OUT_DIR [--smoke]
    python3 physical.py score OUT_DIR [--smoke]
"""

from __future__ import annotations

import argparse
import json
import math
import os
import random
import signal
import statistics
import subprocess
import sys
import tempfile
import threading
import time
from pathlib import Path
from typing import Any

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[2]
sys.path.insert(0, str(ROOT / "bench"))

import ideal_screen as base  # noqa: E402
from mtf_fold import paired_ratio_ci  # noqa: E402

RECIPE = "bench-oracle-crossing-composition"
REGISTRATION = HERE / "README.md"
CONTROL = "SC"
VENDORED = "SCv"
ORACLE_ARMS = ("SC", "SCv", "SCa", "SCM", "SCMa", "SCMab")
REAL = "real-default"
ARMS = (*ORACLE_ARMS, REAL)
WALKS = {
    "SC": "shipped",
    "SCv": "vendored",
    "SCa": "codes",
    "SCM": "shipped",
    "SCMa": "codes",
    "SCMab": "both",
}
CANDIDATES = ("SCa", "SCM", "SCMa", "SCMab")
DIRECT = ("SCMab",)
# The primary comparison: codes and segment order supplied on top of ideal MTF/RLE2
PRIMARY, PRIMARY_BASE = "SCMa", "SCM"
COMPOSE_SHARE = 0.75  # retained share of the codes saving at or above which the gains compose

THREADS = 10
ROUNDS = 12
SEED = 20261207
TIMEOUT_S = 180.0
SMOKE_THREADS = 8
SMOKE_ROUNDS = 3

DECODED_BYTES = 838_800_784
THRESHOLD_S = 0.08388  # 10 GB/s for 838,800,784 decoded bytes
RECEIPT_SC_S = 0.10871  # frontier/model/receipt.json, ideal S and C together
VENDOR_BAND = (0.97, 1.03)
TEMP_VOID_C = 5.0
CROSS_ROUND_SHARE = 2 / 3
MEASUREMENT_CAP_S = 1800.0


class InvalidRun(RuntimeError):
    """A frozen precondition failed: nothing is measured or scored."""

    pass


def package_temp_c() -> float | None:
    """The hottest coretemp package sensor in degrees C, or None if unreadable."""
    best = None
    for hw in Path("/sys/class/hwmon").glob("hwmon*"):
        try:
            if (hw / "name").read_text().strip() != "coretemp":
                continue
        except OSError:
            continue
        for label in hw.glob("temp*_label"):
            try:
                if not label.read_text().startswith("Package"):
                    continue
                v = int((hw / label.name.replace("_label", "_input")).read_text()) / 1000
            except (OSError, ValueError):
                continue
            best = v if best is None else max(best, v)
    return best


def child(cmd: list[str], timeout: float) -> dict[str, Any]:
    """One fresh child process with per-child rusage (as research/ideal-screen/runner.py)."""
    with tempfile.TemporaryFile() as out_f, tempfile.TemporaryFile() as err_f:
        proc = subprocess.Popen(cmd, stdout=out_f, stderr=err_f, start_new_session=True)
        timed_out = False

        def kill() -> None:
            nonlocal timed_out
            timed_out = True
            try:
                os.killpg(proc.pid, signal.SIGKILL)
            except OSError:
                pass

        timer = threading.Timer(timeout, kill)
        timer.start()
        try:
            _pid, status, ru = os.wait4(proc.pid, 0)
        finally:
            timer.cancel()
        out_f.seek(0)
        err_f.seek(0)
        return {
            "rc": os.waitstatus_to_exitcode(status),
            "timed_out": timed_out,
            "stdout": out_f.read().decode("utf-8", "replace"),
            "stderr": err_f.read().decode("utf-8", "replace")[-4000:],
            "user_s": ru.ru_utime,
            "sys_s": ru.ru_stime,
            "maxrss_kib": ru.ru_maxrss,
        }


def build(root: Path) -> tuple[Path, Path, dict[str, Any]]:
    """Build the oracle child and the default-feature control (`--locked --release`)."""
    env = {
        k: v
        for k, v in os.environ.items()
        if k not in (*base.BASELINE_FORBIDDEN_ENV_VARS, "CARGO_TARGET_DIR")
    }
    screen = base._cargo_build_artifact(
        ["cargo", "build", "--manifest-path", str(HERE / "Cargo.toml"), "--locked", "--release"],
        target_name="oracle-crossing-composition",
        target_kind="bin",
        cwd=root,
        env=env,
    )
    real = base._cargo_build_artifact(
        [
            "cargo",
            "build",
            "--manifest-path",
            str(root / "research/ideal-screen/real-control/Cargo.toml"),
            "--locked",
            "--release",
        ],
        target_name="ideal-screen-real-control",
        target_kind="bin",
        cwd=root,
        env=env,
    )
    meta = {
        "oracle_crossing": {"path": str(screen), "sha256": base.sha256_file(screen)},
        "real_control": {"path": str(real), "sha256": base.sha256_file(real)},
    }
    if meta["oracle_crossing"]["sha256"] == meta["real_control"]["sha256"]:
        raise InvalidRun("oracle and default-feature control binaries are identical")
    return screen, real, meta


def schedule(rounds: int) -> list[list[str]]:
    """Every arm once per round, in a seeded random order (complete paired rounds)."""
    return [random.Random(SEED + r).sample(list(ARMS), len(ARMS)) for r in range(rounds)]


def run(out: Path, *, smoke: bool, root: Path = base.ROOT) -> int:
    """Run the frozen attempt into `out` and score it."""
    out.mkdir(parents=True, exist_ok=True)
    threads = SMOKE_THREADS if smoke else THREADS
    rounds = SMOKE_ROUNDS if smoke else ROUNDS
    if not smoke:
        base.check_baseline_env()
    git = base.check_checkout(root, require_clean=not smoke, expected_fingerprint=None)
    (out / "commits.txt").write_text(
        f"head {git['head']}\nperformance_fingerprint {git['performance_fingerprint']}\n"
    )
    host = base.check_host(out, require_i9=not smoke, require_perf=False)
    screen, real, bins = build(root)
    after = base.check_checkout(root, require_clean=not smoke, expected_fingerprint=None)
    if after["head"] != git["head"]:
        raise InvalidRun("HEAD moved during the build")
    with tempfile.TemporaryDirectory(prefix="mibz2-oracle-crossing-composition-") as tmp_s:
        tmp = Path(tmp_s)
        corpus = (
            base.materialize_smoke_corpus(tmp)
            if smoke
            else base.materialize_wikidata_x4(tmp, root=root, verify_x4_sha=True)
        )
        ref = base.reference_decompress(corpus)
        if not smoke and ref["out"] != DECODED_BYTES:
            raise InvalidRun(f"wikidata x4 decodes to {ref['out']} bytes")
        provenance = {
            "recipe": RECIPE,
            "smoke": smoke,
            "git": after,
            "registration_sha256": base.sha256_file(REGISTRATION),
            "physical_py_sha256": base.sha256_file(Path(__file__)),
            "threads": threads,
            "rounds": rounds,
            "seed": SEED,
            "arms": list(ARMS),
            "corpus_sha256": base.sha256_file(corpus),
            "reference": ref,
            "binaries": bins,
            "host": host,
        }
        base.save_json(out / "provenance.json", provenance)
        order = schedule(rounds)
        rows = []
        t0 = time.monotonic()
        capped = False
        with (out / "raw_runs.jsonl").open("w") as raw:
            for r, arms in enumerate(order):
                if capped:
                    break
                for pos, arm in enumerate(arms):
                    if time.monotonic() - t0 > MEASUREMENT_CAP_S:
                        capped = True
                        print(f"measurement cap {MEASUREMENT_CAP_S:.0f} s reached", flush=True)
                        break
                    if arm == REAL:
                        cmd = [str(real), str(corpus), str(threads), ref["sha256"]]
                    else:
                        cmd = [str(screen), str(corpus), str(threads), arm, ref["sha256"]]
                    temp = package_temp_c()
                    res = child(cmd, TIMEOUT_S)
                    row = {"round": r, "position": pos, "arm": arm, "temp_c_before": temp}
                    row |= {k: res[k] for k in ("rc", "timed_out", "user_s", "sys_s", "maxrss_kib")}
                    try:
                        row["child"] = json.loads(res["stdout"].strip().splitlines()[-1])
                    except (ValueError, IndexError):
                        row["child"] = None
                        row["stderr"] = res["stderr"]
                    raw.write(json.dumps(row) + "\n")
                    raw.flush()
                    rows.append(row)
                    print(
                        f"round {r} {arm:>12}: rc {res['rc']} "
                        f"wall {row['child']['wall'] if row['child'] else 'n/a'}",
                        flush=True,
                    )
        base.save_json(
            out / "measurement.json",
            {"seconds": time.monotonic() - t0, "cap_s": MEASUREMENT_CAP_S, "capped": capped},
        )
    return score_dir(out, smoke=smoke)


def validate(rows: list[dict[str, Any]], prov: dict[str, Any], *, smoke: bool) -> list[str]:
    """Frozen VOID checks; an empty list is a valid attempt."""
    problems = []
    rounds = prov["rounds"]
    expected = {(r, a) for r in range(rounds) for a in ARMS}
    seen = {}
    for row in rows:
        key = (row["round"], row["arm"])
        if key in seen or key not in expected:
            problems.append(f"duplicate or unexpected row {key}")
        seen[key] = row
    if set(seen) != expected:
        problems.append(f"incomplete grid: {len(seen)} of {len(expected)} rows")
        return problems
    ref = prov["reference"]
    plans = set()
    for (r, a), row in sorted(seen.items()):
        c = row["child"]
        if row["rc"] != 0 or row["timed_out"] or not c or c.get("termination") != "success":
            problems.append(f"round {r} {a}: failed child")
            continue
        if c["hash"] != ref["sha256"] or c["out"] != ref["out"]:
            problems.append(f"round {r} {a}: output differs from libbzip2")
        if not (isinstance(c["wall"], (int, float)) and math.isfinite(c["wall"]) and c["wall"] > 0):
            problems.append(f"round {r} {a}: invalid wall")
        plans.add((c["threads"], c["window"], c["lazy"], c["service"], c["pipelined"]))
        if a == REAL:
            continue
        x = c["crossing"]
        lanes = c["c_record"]["walk_lanes"]
        if x["walk"] != WALKS[a]:
            problems.append(f"round {r} {a}: walk {x['walk']}")
        if x["missing"] or x["bad"] or x["record_refused"]:
            problems.append(f"round {r} {a}: supplied information missing or inconsistent {x}")
        if x["supplied"] != (0 if WALKS[a] == "shipped" else lanes):
            problems.append(f"round {r} {a}: supplied {x['supplied']} of {lanes} four-lane blocks")
        if not smoke and lanes == 0:
            problems.append(f"round {r} {a}: no four-lane blocks (vacuous)")
        if c["c_timed"]["replay_lanes"] != lanes or c["c_timed"]["constructed"] != 0:
            problems.append(f"round {r} {a}: construction not ideal or walk routing changed")
    if not smoke and any(row.get("temp_c_before") is None for row in rows):
        problems.append("package temperature unreadable: the matched-temperature check is unmet")
    if len(plans) != 1:
        problems.append(f"decoder plan differs between children: {sorted(plans)}")
    return problems


def score_dir(out: Path, *, smoke: bool = False) -> int:
    """Score `out` and write score.json and outcome.txt."""
    prov = json.loads((out / "provenance.json").read_text())
    rows = [json.loads(line) for line in (out / "raw_runs.jsonl").read_text().splitlines() if line]
    res = score(rows, prov, smoke=smoke)
    base.save_json(out / "score.json", res)
    (out / "outcome.txt").write_text(res["outcome"] + "\n")
    print(json.dumps(res["summary"], indent=1))
    print(res["outcome"])
    return 0


def score(rows: list[dict[str, Any]], prov: dict[str, Any], *, smoke: bool) -> dict[str, Any]:
    """The frozen VOID checks and decision rule over every row."""
    problems = validate(rows, prov, smoke=smoke)
    if problems:
        return {"outcome": "VOID: " + "; ".join(problems[:8]), "problems": problems, "summary": {}}
    rounds = prov["rounds"]
    by = {a: [None] * rounds for a in ARMS}
    for row in rows:
        by[row["arm"]][row["round"]] = row
    wall = {a: [by[a][r]["child"]["wall"] for r in range(rounds)] for a in ARMS}
    temps = {a: [by[a][r]["temp_c_before"] for r in range(rounds)] for a in ARMS}
    workers = by[CONTROL][0]["child"]["threads"]
    summary: dict[str, Any] = {"threshold_s": THRESHOLD_S, "workers": workers, "arms": {}}
    sc = statistics.median(wall[CONTROL])
    for a in ARMS:
        ratio = paired_ratio_ci(wall[a], wall[CONTROL])
        med = statistics.median(wall[a])
        entry = {
            "median_wall_s": med,
            "min_wall_s": min(wall[a]),
            "max_wall_s": max(wall[a]),
            "rounds_at_or_below_threshold": sum(w <= THRESHOLD_S for w in wall[a]),
            "ratio_vs_SC": ratio,
            "gap_closed": (sc - med) / (sc - THRESHOLD_S) if sc > THRESHOLD_S else None,
            "median_cpu_s": statistics.median(
                by[a][r]["user_s"] + by[a][r]["sys_s"] for r in range(rounds)
            ),
            "median_maxrss_kib": statistics.median(by[a][r]["maxrss_kib"] for r in range(rounds)),
        }
        if a != REAL:
            ct = [by[a][r]["child"]["c_timed"] for r in range(rounds)]
            xs = [by[a][r]["child"]["crossing"] for r in range(rounds)]
            entry["median_replay_walk_ns"] = statistics.median(c["replay_walk_ns"] for c in ct)
            entry["median_replay_edge_copy_ns"] = statistics.median(
                c["replay_edge_copy_ns"] for c in ct
            )
            entry["median_grown_bytes"] = statistics.median(x["grown_bytes"] for x in xs)
            entry["median_grow_ns"] = statistics.median(x["grow_ns"] for x in xs)
            entry["store_bytes"] = xs[0]["store_bytes"]
        known = [t for t in temps[a] if t is not None]
        entry["median_temp_c_before"] = statistics.median(known) if known else None
        summary["arms"][a] = entry
    # Frozen validity controls on the measured data
    void = []
    v = summary["arms"][VENDORED]["ratio_vs_SC"][0]
    if not (VENDOR_BAND[0] <= v <= VENDOR_BAND[1]):
        void.append(f"vendored control {v:.4f} outside {VENDOR_BAND}")
    t_sc = summary["arms"][CONTROL]["median_temp_c_before"]
    for a in ARMS:
        t = summary["arms"][a]["median_temp_c_before"]
        if t is not None and t_sc is not None and abs(t - t_sc) > TEMP_VOID_C:
            void.append(f"{a} median package temperature differs from SC by more than 5 C")
    if void:
        return {"outcome": "VOID: " + "; ".join(void), "problems": void, "summary": summary}
    verdicts = {}
    for a in CANDIDATES:
        e = summary["arms"][a]
        crosses = (
            e["median_wall_s"] <= THRESHOLD_S
            and e["ratio_vs_SC"][2] < 1
            and e["rounds_at_or_below_threshold"] >= math.ceil(CROSS_ROUND_SHARE * rounds)
        )
        if crosses:
            verdicts[a] = "CROSSES"
        elif (
            a in DIRECT
            and e["median_wall_s"] - e["median_grow_ns"] / 1e9 / max(workers, 1) <= THRESHOLD_S
            and e["ratio_vs_SC"][2] < 1
        ):
            verdicts[a] = "CROSSES-ONLY-WITH-SIZED-BUFFER"
        else:
            verdicts[a] = "NOT-CROSSED"
    summary["verdicts"] = verdicts
    # Primary: does codes-and-order still save time once MTF/RLE2 is ideal?
    ratio = paired_ratio_ci(wall[PRIMARY], wall[PRIMARY_BASE])
    med = {a: summary["arms"][a]["median_wall_s"] for a in ARMS}
    saving_alone = sc - med["SCa"]
    saving_given_m = med[PRIMARY_BASE] - med[PRIMARY]
    retained = saving_given_m / saving_alone if saving_alone > 0 else None
    if not ratio[2] < 1:
        composition = "OVERLAP"
        meaning = "codes and order buy no detectable time once MTF/RLE2 is ideal"
    elif retained is not None and retained >= COMPOSE_SHARE:
        composition = "COMPOSE"
        meaning = "codes and order keep most of their saving once MTF/RLE2 is ideal"
    else:
        composition = "PARTIAL"
        meaning = "codes and order still save time once MTF/RLE2 is ideal, but less than alone"
    summary["primary"] = {
        "comparison": f"{PRIMARY} vs {PRIMARY_BASE}",
        "ratio": ratio,
        "saving_alone_s": saving_alone,
        "saving_given_mtf_s": saving_given_m,
        "retained_share": retained,
        "composition": composition,
    }
    reading = (
        f"{composition}: {meaning}; the pair "
        + ("crosses" if verdicts[PRIMARY] == "CROSSES" else "does not cross")
        + " 83.88 ms"
    )
    summary["reading"] = reading
    summary["competing_explanation"] = (
        "ideal MTF/RLE2 alone crosses"
        if verdicts["SCM"] == "CROSSES"
        else "ideal MTF/RLE2 alone does not cross"
    )
    shift = sc / RECEIPT_SC_S
    summary["control_vs_receipt"] = shift
    summary["control_shift"] = not (0.9 <= shift <= 1.1)
    tag = "SMOKE " if smoke else ""
    outcome = (
        f"{tag}VALID: {reading}; {summary['competing_explanation']}; "
        + ", ".join(
            f"{a} {verdicts[a]} ({summary['arms'][a]['median_wall_s'] * 1e3:.2f} ms)"
            for a in CANDIDATES
        )
        + f"; SC {sc * 1e3:.2f} ms"
    )
    return {"outcome": outcome, "problems": [], "summary": summary}


def main(argv: list[str] | None = None) -> int:
    """Command line entry point."""
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("command", choices=("run", "score"))
    p.add_argument("out", type=Path)
    p.add_argument("--smoke", action="store_true")
    a = p.parse_args(argv)
    try:
        if a.command == "run":
            return run(a.out, smoke=a.smoke)
        return score_dir(a.out, smoke=a.smoke)
    except (InvalidRun, base.InvalidRun) as e:
        (a.out / "outcome.txt").write_text(f"INVALID: {e}\n")
        print(f"INVALID: {e}", file=sys.stderr)
        return 1


if __name__ == "__main__":
    sys.exit(main())
