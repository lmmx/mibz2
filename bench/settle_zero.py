"""Settle 0 against settle 2 on the i9: the frozen comparison behind bench/settle_policy.json.

Registration: docs/journal/2026-12-17-settle-zero-registration.md (frozen before data).

`ab run --settle 2` samples the other processes for 2 s, idle, before every timed run; that
sample was about 57 of the 0.5.33 worker-count sweep's 63 minutes and 25 of its preflight's
28. Bench 3.10.0's `--settle 0` keeps the check from the runs themselves and sleeps before
none (examples/ab.rs). The i9 clock-modes verdict (28 November 2026) found settle 0 as clean
as 2 at 1 and 6 threads; this asks the question the release recipes need answered, on the
cells they measure.

Design: one build of ab at the pin and a byte-identical copy of it (`mibz2` against
`mibz2@<copy>`: any difference between them is false), on the Wikidata sample (one copy) and
text, at 1, 4, 8, 10 and 20 threads, in two placement families: pinned (--spread, the held
spinner up to 10 threads, as the preflight and release scaling run) and unpinned (every online
CPU, as the sweep's unpinned family and the whole-output History runs). Each family runs four
blocks, settle 0 / 2 / 2 / 0 (ABBA): 24 rounds in each settle-0 block, so each runs back to
back for as long as a whole preflight invocation does (the heat and power-limit soak), and 8 in
each settle-2 block. Every run records its clock against the reference clock and the package
temperature (--machine-state).

    python3 bench/settle_zero.py run OUT        # the workstation run (just bench-settle-zero)
    python3 bench/settle_zero.py plan           # the frozen schedule, one ab invocation a line
    python3 bench/settle_zero.py score OUT      # re-score a bundle: verdict.json/.md, outcome.txt,
                                                #   proposed-policy.json

The rule (per cell: family x corpus x threads; settle 0 judged against settle 2 in the cell):
  R1 false difference: the identical arms' paired log-ratio interval (95%, t) at settle 0
     excludes 0 by more than 0.5% (|exp(mean)-1| > 0.005 and the interval excludes 0);
  R2 pair noise: the paired log-ratios' SD at settle 0 <= max(1.25 x settle 2's, settle 2's
     + 0.005);
  R3 spread: the runs' robust CV (1.4826 MAD / median, mean of the two arms) at settle 0 <=
     max(1.25 x settle 2's, settle 2's + 0.005);
  R4 clock: the median cycles_per_ref at settle 0 >= 0.98 x settle 2's, and the share of
     settle-0 runs below 0.95 x settle 2's median at most settle 2's share + 0.05;
  R5 heat and power: the median wall at settle 0 <= 1.02 x settle 2's; within the settle-0
     blocks the last third's median wall <= 1.02 x the first third's; and no settle-0 run's
     package temperature (before or after it) at or above 95 C.
A cell passing all five is CLEAN; any failure, or anything unreadable it needs (a missing clock
or temperature), is PAUSE. The proposed policy: a family whose every cell pauses keeps settle
2; otherwise settle 0, with `settle_at` T=2 for each thread count with a paused cell (either
corpus). Validity (else INVALID, no proposal): the two builds byte-identical; every planned run
present, successful, with one output hash per corpus; the machine an i9-10900K.
"""

from __future__ import annotations

import argparse
import hashlib
import json
import math
import os
import shutil
import statistics
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
THREADS = (1, 4, 8, 10, 20)
CORPORA = ("wikidata", "text")
TEXT = "research/composition-probes/a6b-aos6fp-ship-i9/corpora/text.bz2"
FAMILIES = {
    "pinned": ["--spread", "--hold-cpu", "auto", "--hold-max-threads", "10"],
    "unpinned": ["--unpinned"],
}
# (settle, rounds) per block, ABBA; round ids continue within a settle so ab's arm order
# rotates as in one long run of that settle
BLOCKS = ((0, 24), (2, 8), (2, 8), (0, 24))
MAX_BUSY = "1.5"
REQUIRED_CPU = "i9-10900K"
# the frozen thresholds
FALSE_DIFF = 0.005
NOISE_REL, NOISE_ABS = 1.25, 0.005
CLOCK_MED, CLOCK_SLOW, CLOCK_SHARE = 0.98, 0.95, 0.05
WALL_LEVEL, WALL_DRIFT, TEMP_MAX = 1.02, 1.02, 95.0
T975 = {
    n: v
    for n, v in zip(
        range(1, 31),
        [
            12.706,
            4.303,
            3.182,
            2.776,
            2.571,
            2.447,
            2.365,
            2.306,
            2.262,
            2.228,
            2.201,
            2.179,
            2.160,
            2.145,
            2.131,
            2.120,
            2.110,
            2.101,
            2.093,
            2.086,
            2.080,
            2.074,
            2.069,
            2.064,
            2.060,
            2.056,
            2.052,
            2.048,
            2.045,
            2.042,
        ],
    )
}


def t975(df: int) -> float:
    return T975.get(df, 2.0)


def plan() -> list[dict]:
    """The frozen schedule: one ab invocation per (family, block)."""
    out = []
    for family in FAMILIES:
        next_round = {0: 0, 2: 0}
        for b, (settle, rounds) in enumerate(BLOCKS):
            out.append(
                {
                    "family": family,
                    "block": b,
                    "settle": settle,
                    "rounds": rounds,
                    "round_start": next_round[settle],
                    "file": f"runs-{family}-s{settle}.jsonl",
                }
            )
            next_round[settle] += rounds
    return out


def ab_argv(ab: Path, twin: Path, step: dict, out: Path, files: list[Path]) -> list[str]:
    return [
        str(ab),
        "run",
        str(out / step["file"]),
        "--arms",
        f"mibz2,mibz2@{twin}",
        "--threads",
        ",".join(map(str, THREADS)),
        "--rounds",
        str(step["rounds"]),
        "--round-start",
        str(step["round_start"]),
        "--settle",
        str(step["settle"]),
        "--max-busy",
        MAX_BUSY,
        "--machine-state",
        *FAMILIES[step["family"]],
        *map(str, files),
    ]


def _sha(p: Path) -> str:
    return hashlib.sha256(p.read_bytes()).hexdigest()


def run(out: Path) -> int:
    out.mkdir(parents=True, exist_ok=True)
    env = {**os.environ, "RUSTUP_TOOLCHAIN": os.environ.get("RUSTUP_TOOLCHAIN", "1.99.1")}
    if subprocess.run(
        ["git", "status", "--porcelain", "--untracked-files=no"],
        cwd=ROOT,
        capture_output=True,
        text=True,
        check=True,
    ).stdout.strip():
        (out / "outcome.txt").write_text("REFUSED: the checkout has local changes\n")
        return 1
    head = subprocess.check_output(["git", "rev-parse", "HEAD"], cwd=ROOT, text=True).strip()
    (out / "commit.txt").write_text(head + "\n")
    subprocess.run(
        [
            "cargo",
            "build",
            "-q",
            "--locked",
            "--release",
            "--example",
            "ab",
            "--example",
            "windows",
        ],
        cwd=ROOT,
        env=env,
        check=True,
    )
    rel = ROOT / "target/release/examples"
    ab, twin = out / "bin" / "ab", out / "bin" / "ab-twin"
    ab.parent.mkdir(exist_ok=True)
    shutil.copy2(rel / "ab", ab)
    shutil.copy2(rel / "ab", twin)
    corp = out / "corpora"
    corp.mkdir(exist_ok=True)
    spec = json.loads((ROOT / "bench/wikidata.json").read_text())
    wdir = ROOT / spec["windows_dir"]
    if not list(wdir.glob("*.bin")):
        subprocess.run(
            ["git", "fetch", "-q", "origin", "bench-data:refs/remotes/origin/bench-data"],
            cwd=ROOT,
            check=False,
        )
        arch = subprocess.Popen(
            ["git", "archive", "origin/bench-data", spec["windows_dir"]],
            cwd=ROOT,
            stdout=subprocess.PIPE,
        )
        subprocess.run(["tar", "-x"], cwd=ROOT, stdin=arch.stdout, check=False)
        arch.wait()
    subprocess.run(
        [
            sys.executable,
            str(ROOT / "bench/wikidata.py"),
            "fetch",
            str(ROOT / "bench/wikidata.json"),
            str(wdir),
        ],
        check=True,
        stdout=subprocess.DEVNULL,
    )
    subprocess.run(
        [
            sys.executable,
            str(ROOT / "bench/wikidata.py"),
            "build",
            str(ROOT / "bench/wikidata.json"),
            str(wdir),
            str(rel / "windows"),
            str(corp / "wikidata.bz2"),
        ],
        check=True,
    )
    shutil.copy2(ROOT / TEXT, corp / "text.bz2")
    files = [corp / f"{c}.bz2" for c in CORPORA]
    inputs = {
        "commit": head,
        "ab_sha256": _sha(ab),
        "twin_sha256": _sha(twin),
        **{f"corpus_{f.stem}_sha256": _sha(f) for f in files},
    }
    (out / "inputs.json").write_text(json.dumps(inputs, indent=2) + "\n")
    (out / "env.json").write_text(subprocess.check_output([str(ab), "env"], text=True))
    (out / "lscpu.txt").write_text(subprocess.check_output(["lscpu"], text=True))
    with open(out / "blocks.jsonl", "a") as log:
        for step in plan():
            argv = ab_argv(ab, twin, step, out, files)
            print("settle-zero:", " ".join(argv[3:]), flush=True)
            t0 = subprocess.check_output(["date", "-u", "+%FT%TZ"], text=True).strip()
            subprocess.run(argv, check=True)
            t1 = subprocess.check_output(["date", "-u", "+%FT%TZ"], text=True).strip()
            log.write(json.dumps({**step, "start": t0, "end": t1}) + "\n")
            log.flush()
    verdict = score(out)
    print("settle-zero: OUTCOME:", verdict["outcome"])
    return 0 if verdict["valid"] else 1


# --- scoring ---------------------------------------------------------------------------


def _rows(out: Path, family: str, settle: int) -> list[dict]:
    p = out / f"runs-{family}-s{settle}.jsonl"
    if not p.exists():
        return []
    return [json.loads(line) for line in p.read_text().splitlines() if line.strip()]


def _corpus(r: dict) -> str:
    return str(r.get("corpus", ""))


def _arm(r: dict) -> str:
    return "twin" if "@" in str(r.get("arm", "")) else "ab"


def _rcv(xs: list[float]) -> float:
    m = statistics.median(xs)
    return 1.4826 * statistics.median(abs(x - m) for x in xs) / m if m > 0 else math.inf


def _pairs(rows: list[dict]) -> list[float]:
    by: dict[int, dict[str, float]] = {}
    for r in rows:
        by.setdefault(int(r["round"]), {})[_arm(r)] = float(r["wall"])
    return [
        math.log(v["ab"] / v["twin"])
        for v in by.values()
        if "ab" in v and "twin" in v and v["ab"] > 0 and v["twin"] > 0
    ]


def _position_terms(rows: list[dict]) -> list[float]:
    """log(first run's wall / second run's) in each round of a cell, rows in run order.

    The arms are identical builds, so this is the position and carryover term alone: under
    settle 0 the first arm of a cell follows the previous cell's last run with no gap. Reported,
    never judged (review of #3631, B2): a 3-arm, 10-round production run does not balance it."""
    by: dict[int, list[float]] = {}
    for r in rows:
        by.setdefault(int(r["round"]), []).append(float(r["wall"]))
    return [math.log(w[0] / w[1]) for w in by.values() if len(w) >= 2 and w[0] > 0 and w[1] > 0]


def _interval(d: list[float]) -> tuple[float, float, float, float]:
    n = len(d)
    m = statistics.fmean(d)
    sd = statistics.stdev(d) if n > 1 else math.inf
    h = t975(n - 1) * sd / math.sqrt(n) if n > 1 else math.inf
    return m, sd, m - h, m + h


def _temps(r: dict) -> list[float]:
    out = []
    for k in ("machine_pre", "machine_post"):
        t = (r.get(k) or {}).get("pkg_temp_c")
        if isinstance(t, (int, float)):
            out.append(float(t))
    return out


def _block_thirds(rows: list[dict], blocks: list[dict]) -> tuple[list[float], list[float]]:
    """walls in the first and last third of the rounds of each settle-0 block"""
    first, last = [], []
    for b in blocks:
        lo, n = b["round_start"], b["rounds"]
        third = n // 3
        for r in rows:
            k = int(r["round"]) - lo
            if 0 <= k < third:
                first.append(float(r["wall"]))
            elif n - third <= k < n:
                last.append(float(r["wall"]))
    return first, last


def judge_cell(s0: list[dict], s2: list[dict], blocks0: list[dict]) -> dict:
    res: dict = {"n0": len(s0), "n2": len(s2), "fails": []}
    d0, d2 = _pairs(s0), _pairs(s2)
    if len(d0) < 4 or len(d2) < 4:
        res["fails"].append("too few pairs")
        return res
    m0, sd0, lo0, hi0 = _interval(d0)
    m2, sd2, lo2, hi2 = _interval(d2)
    res.update(
        ratio0=math.exp(m0),
        ci0=[math.exp(lo0), math.exp(hi0)],
        sd0=sd0,
        ratio2=math.exp(m2),
        ci2=[math.exp(lo2), math.exp(hi2)],
        sd2=sd2,
    )
    if (lo0 > 0 or hi0 < 0) and abs(math.exp(m0) - 1) > FALSE_DIFF:
        res["fails"].append(
            f"R1 false difference {math.exp(m0):.4f} [{math.exp(lo0):.4f}, {math.exp(hi0):.4f}]"
        )
    if sd0 > max(NOISE_REL * sd2, sd2 + NOISE_ABS):
        res["fails"].append(f"R2 pair noise sd {sd0:.4f} against {sd2:.4f}")
    cv0 = statistics.fmean(
        _rcv([float(r["wall"]) for r in s0 if _arm(r) == a]) for a in ("ab", "twin")
    )
    cv2 = statistics.fmean(
        _rcv([float(r["wall"]) for r in s2 if _arm(r) == a]) for a in ("ab", "twin")
    )
    res.update(rcv0=cv0, rcv2=cv2)
    if cv0 > max(NOISE_REL * cv2, cv2 + NOISE_ABS):
        res["fails"].append(f"R3 spread {cv0:.4f} against {cv2:.4f}")
    c0 = [
        float(r["cycles_per_ref"]) for r in s0 if isinstance(r.get("cycles_per_ref"), (int, float))
    ]
    c2 = [
        float(r["cycles_per_ref"]) for r in s2 if isinstance(r.get("cycles_per_ref"), (int, float))
    ]
    if len(c0) < len(s0) or len(c2) < len(s2) or not c0 or not c2:
        res["fails"].append("R4 clock unreadable (cycles_per_ref missing)")
    else:
        med2 = statistics.median(c2)
        slow0 = sum(c < CLOCK_SLOW * med2 for c in c0) / len(c0)
        slow2 = sum(c < CLOCK_SLOW * med2 for c in c2) / len(c2)
        res.update(cpr0=statistics.median(c0), cpr2=med2, slow0=slow0, slow2=slow2)
        if statistics.median(c0) < CLOCK_MED * med2:
            res["fails"].append(f"R4 clock {statistics.median(c0):.3f} against {med2:.3f}")
        if slow0 > slow2 + CLOCK_SHARE:
            res["fails"].append(f"R4 slow-clock share {slow0:.2f} against {slow2:.2f}")
    p0, p2 = _position_terms(s0), _position_terms(s2)
    if len(p0) > 1 and len(p2) > 1:
        pm0, _, plo0, phi0 = _interval(p0)
        pm2, _, plo2, phi2 = _interval(p2)
        res.update(
            position0=[math.exp(pm0), math.exp(plo0), math.exp(phi0)],
            position2=[math.exp(pm2), math.exp(plo2), math.exp(phi2)],
        )
    w0 = statistics.median(float(r["wall"]) for r in s0)
    w2 = statistics.median(float(r["wall"]) for r in s2)
    first, last = _block_thirds(s0, blocks0)
    drift = statistics.median(last) / statistics.median(first) if first and last else math.inf
    temps = [t for r in s0 for t in _temps(r)]
    res.update(
        wall0=w0,
        wall2=w2,
        level=w0 / w2,
        drift=drift,
        temp_max0=max(temps) if temps else None,
        temp_max2=max((t for r in s2 for t in _temps(r)), default=None),
    )
    if w0 > WALL_LEVEL * w2:
        res["fails"].append(f"R5 wall level {w0 / w2:.4f}")
    if drift > WALL_DRIFT:
        res["fails"].append(f"R5 drift through the settle-0 blocks {drift:.4f}")
    if len(temps) < 2 * len(s0):
        res["fails"].append("R5 temperature unreadable")
    elif max(temps) >= TEMP_MAX:
        res["fails"].append(f"R5 package temperature {max(temps):.0f} C")
    return res


def score(out: Path) -> dict:
    problems: list[str] = []
    inputs = json.loads((out / "inputs.json").read_text()) if (out / "inputs.json").exists() else {}
    if not inputs or inputs.get("ab_sha256") != inputs.get("twin_sha256"):
        problems.append("the two builds are not byte-identical (inputs.json)")
    lscpu = (out / "lscpu.txt").read_text() if (out / "lscpu.txt").exists() else ""
    if REQUIRED_CPU not in lscpu:
        problems.append(f"not an {REQUIRED_CPU}")
    steps = plan()
    cells: dict[str, dict] = {}
    gates: dict[str, int] = {}
    for family in FAMILIES:
        rows = {s: _rows(out, family, s) for s in (0, 2)}
        blocks0 = [s for s in steps if s["family"] == family and s["settle"] == 0]
        for s, rs in rows.items():
            want = sum(st["rounds"] for st in steps if st["family"] == family and st["settle"] == s)
            want *= len(THREADS) * len(CORPORA) * 2
            if len(rs) != want:
                problems.append(f"{family} settle {s}: {len(rs)} runs of {want}")
            bad = [r for r in rs if r.get("termination") != "success" or r.get("err")]
            if bad:
                problems.append(f"{family} settle {s}: {len(bad)} failed runs")
        for r in rows[0]:
            g = r.get("gate") or {}
            key = f"{family} {g.get('kind')}" + (f" ({g.get('why')})" if g.get("why") else "")
            gates[key] = gates.get(key, 0) + 1
        for corpus in CORPORA:
            hashes = {r.get("hash") for s in (0, 2) for r in rows[s] if r.get("corpus") == corpus}
            if len(hashes) != 1:
                problems.append(f"{family} {corpus}: {len(hashes)} output hashes")
            for t in THREADS:
                sel = {
                    s: [r for r in rows[s] if _corpus(r) == corpus and int(r["threads"]) == t]
                    for s in (0, 2)
                }
                c = judge_cell(sel[0], sel[2], blocks0)
                c["verdict"] = "CLEAN" if not c["fails"] else "PAUSE"
                cells[f"{family}/{corpus}/{t}"] = c
    valid = not problems
    proposal = None
    if valid:
        fams = {}
        for family in FAMILIES:
            paused = sorted(
                {
                    t
                    for t in THREADS
                    for corpus in CORPORA
                    if cells[f"{family}/{corpus}/{t}"]["verdict"] == "PAUSE"
                }
            )
            if len(paused) == len(THREADS):
                fams[family] = {"settle": 2, "settle_at": {}}
            else:
                fams[family] = {"settle": 0, "settle_at": {str(t): 2 for t in paused}}
        proposal = {"families": fams}
        if all(f == {"settle": 0, "settle_at": {}} for f in fams.values()):
            outcome = "VALID CLEAN: settle 0 in every cell"
        elif all(f["settle"] == 2 for f in fams.values()):
            outcome = "VALID NOT CLEAN: settle 2 stays in both families"
        else:
            desc = "; ".join(
                f"{k} settle {v['settle']}"
                + (f" except {','.join(v['settle_at'])} threads at 2 s" if v["settle_at"] else "")
                for k, v in fams.items()
            )
            outcome = f"VALID PARTIAL: {desc}"
    else:
        outcome = "INVALID: " + "; ".join(problems)
    verdict = {
        "valid": valid,
        "outcome": outcome,
        "problems": problems,
        "cells": cells,
        "gates_at_settle_0": gates,
        "proposed_policy": proposal,
        "inputs": inputs,
    }
    (out / "verdict.json").write_text(json.dumps(verdict, indent=2, default=str) + "\n")
    (out / "outcome.txt").write_text(outcome + "\n")
    if proposal:
        (out / "proposed-policy.json").write_text(json.dumps(proposal, indent=2) + "\n")
    lines = [
        f"# settle 0 against settle 2: {outcome}",
        "",
        "| cell | verdict | identical ratio s0 [95%] | s2 | sd s0/s2 | rCV s0/s2 | clock s0/s2 | wall s0/s2 | drift | max C s0 | fails |",
        "|---|---|---|---|---|---|---|---|---|---|---|",
    ]
    for k, c in cells.items():
        f = (
            lambda key, fmt="{:.4f}": fmt.format(c[key])
            if isinstance(c.get(key), (int, float))
            else "-"
        )  # noqa: E731
        ci = f"{c['ratio0']:.4f} [{c['ci0'][0]:.4f}, {c['ci0'][1]:.4f}]" if "ci0" in c else "-"
        lines.append(
            f"| {k} | {c['verdict']} | {ci} | {f('ratio2')} | {f('sd0')}/{f('sd2')} | {f('rcv0')}/{f('rcv2')} | "
            f"{f('cpr0', '{:.3f}')}/{f('cpr2', '{:.3f}')} | {f('level')} | {f('drift')} | {f('temp_max0', '{:.0f}')} | {'; '.join(c['fails'])} |"
        )
    lines += [
        "",
        "Position term, first run of a round against the second (identical builds; reported, not judged):",
        "",
        "| cell | settle 0 [95%] | settle 2 [95%] |",
        "|---|---|---|",
    ]
    for k, c in cells.items():
        g = lambda key: f"{c[key][0]:.4f} [{c[key][1]:.4f}, {c[key][2]:.4f}]" if key in c else "-"  # noqa: E731
        lines.append(f"| {k} | {g('position0')} | {g('position2')} |")
    lines += ["", "Gate at settle 0: " + ", ".join(f"{k}: {v}" for k, v in sorted(gates.items()))]
    (out / "verdict.md").write_text("\n".join(lines) + "\n")
    return verdict


def main(argv: list[str] | None = None) -> int:
    ap = argparse.ArgumentParser(
        description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter
    )
    sub = ap.add_subparsers(dest="cmd", required=True)
    sub.add_parser("run").add_argument("out", type=Path)
    sub.add_parser("score").add_argument("out", type=Path)
    sub.add_parser("plan")
    a = ap.parse_args(argv)
    if a.cmd == "plan":
        for step in plan():
            print(json.dumps(step))
        return 0
    if a.cmd == "score":
        v = score(a.out)
        print(v["outcome"])
        return 0 if v["valid"] else 1
    return run(a.out)


if __name__ == "__main__":
    sys.exit(main())
