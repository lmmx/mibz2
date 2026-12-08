"""Decisive i9 run for `registration.md` (frozen at 94485428): build baseline and native binaries of
this crate, require exactness, run `benchwf` (7 repeats, warm and 64 MiB-evict, one pinned core),
and score G1/G2 exactly as registered. `--score DIR` rescores a finished results directory."""
from __future__ import annotations

import csv
import hashlib
import json
import os
from pathlib import Path
import statistics
import subprocess
import sys

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[2]
sys.path.insert(0, str(ROOT / "bench"))
from text_knee import (  # noqa: E402
    InvalidRun, check_baseline_env, check_machine, materialize_wikidata, sha256_file,
)

CORPUS_SHA256 = "82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915"
REPEATS = 7
CPU = "2"
CTRL = "ctrl_open_fwd_4lane"
V4D = "v4d_endpoint_direct7"
WF1 = "wf1_wavefront_fused"
REPORTED = ("v4e_bands_rle_u8", "wf0_wavefront_direct", "wf1b_fused_batched_diag")
BUILDS = ("baseline", "native")
REGIMES = ("WARM", "EVICT64")
BIN = "wavefront-factored-column-constructor"


def run(cmd, log, env=None, cwd=ROOT):
    print("+", " ".join(map(str, cmd)), flush=True)
    with open(log, "w") as fh:
        p = subprocess.run(cmd, cwd=cwd, env=env, stdout=fh, stderr=subprocess.STDOUT, text=True)
    sys.stdout.write(Path(log).read_text()[-4000:])
    if p.returncode != 0:
        raise InvalidRun(f"command failed ({p.returncode}): {' '.join(map(str, cmd))}")


def build(out: Path, kind: str) -> Path:
    env = dict(os.environ)
    for var in ("RUSTFLAGS", "CARGO_BUILD_RUSTFLAGS", "CARGO_ENCODED_RUSTFLAGS"):
        env.pop(var, None)
    if kind == "native":
        env["RUSTFLAGS"] = "-C target-cpu=native"
    target = out / f"target-{kind}"
    run(["cargo", "build", "--release", "--locked", "--manifest-path", str(HERE / "Cargo.toml"),
         "--target-dir", str(target)], out / f"build-{kind}.log", env=env)
    return target / "release" / BIN


def cells(tsv: Path):
    """{regime: {arm: {repeat: CE_ms}}} from a raw per-repeat TSV."""
    d: dict = {}
    with open(tsv) as fh:
        for row in csv.DictReader(fh, delimiter="\t"):
            d.setdefault(row["regime"], {}).setdefault(row["arm"], {})[int(row["repeat"])] = float(
                row["CE_ms"])
    return d


def score(res: Path) -> dict:
    out = {"cells": [], "registration": "94485428d11a51d6e5076c14953d1dac751eaea2"}
    valid = 0
    g1_all = g2_all = True
    for kind in BUILDS:
        d = cells(res / f"heldout_{kind}_repeats.tsv")
        for reg in REGIMES:
            arms = d[reg]
            rep = sorted(arms[CTRL])
            assert len(rep) == REPEATS, f"{kind} {reg}: {len(rep)} repeats"
            ce = {a: [arms[a][i] for i in rep] for a in arms}
            med = {a: statistics.median(v) for a, v in ce.items()}
            spread = max(ce[CTRL]) / min(ce[CTRL])
            ok = spread <= 1.25
            paired = sum(x < y for x, y in zip(ce[WF1], ce[V4D]))
            g1 = med[WF1] < med[V4D] and paired >= 5
            g2 = med[WF1] <= med[CTRL]
            cell = {
                "build": kind, "regime": reg, "control_spread": round(spread, 4),
                "valid": ok, "median_ce_ms": {a: round(v, 3) for a, v in med.items()},
                "wf1_over_v4d": round(med[WF1] / med[V4D], 4),
                "wf1_paired_lower_than_v4d": paired,
                "wf1_over_ctrl4": round(med[WF1] / med[CTRL], 4),
                "v4d_over_ctrl4": round(med[V4D] / med[CTRL], 4),
                "reported_over_v4d": {a: round(med[a] / med[V4D], 4) for a in REPORTED if a in med},
                "G1": g1, "G2": g2,
            }
            out["cells"].append(cell)
            if ok:
                valid += 1
                g1_all &= g1
                g2_all &= g2
    out["valid_cells"] = valid
    if valid < 2:
        verdict = "VOID (fewer than two valid cells; one retry allowed by the registration)"
    elif g1_all and g2_all:
        verdict = "PASS (G1 and G2 in every valid cell)"
    elif g1_all:
        verdict = "SCOPED (G1 beats v4d in every valid cell; G2 paid break-even with Open fails)"
    else:
        verdict = "STOP (G1 fails in at least one valid cell)"
    out["verdict"] = verdict
    lines = [f"OUTCOME: {verdict}; valid cells {valid}/4"]
    for c in out["cells"]:
        m = c["median_ce_ms"]
        lines.append(
            f"{c['build']} {c['regime']}: spread {c['control_spread']} {'VALID' if c['valid'] else 'VOID'}"
            f" | C+E ctrl4 {m[CTRL]:.2f} v4d {m[V4D]:.2f} wf1 {m[WF1]:.2f}"
            f" | wf1/v4d {c['wf1_over_v4d']} paired {c['wf1_paired_lower_than_v4d']}/7"
            f" | wf1/ctrl4 {c['wf1_over_ctrl4']} v4d/ctrl4 {c['v4d_over_ctrl4']}"
            f" | reported/v4d {c['reported_over_v4d']} | G1 {c['G1']} G2 {c['G2']}")
    (res / "summary.txt").write_text("\n".join(lines) + "\n")
    (res / "summary.json").write_text(json.dumps(out, indent=2) + "\n")
    (res / "outcome.txt").write_text(lines[0] + "\n")
    print("\n".join(lines))
    return out


def main() -> None:
    if len(sys.argv) == 3 and sys.argv[1] == "--score":
        score(Path(sys.argv[2]))
        return
    res = Path(sys.argv[1])
    res.mkdir()
    check_baseline_env()
    check_machine(res)
    head = subprocess.check_output(["git", "rev-parse", "HEAD"], cwd=ROOT, text=True).strip()
    (res / "commits.txt").write_text(f"pin {head}\nregistration 94485428d11a51d6e5076c14953d1dac751eaea2\n")
    env_lines = [subprocess.check_output(c, cwd=ROOT, text=True, shell=True).strip() for c in (
        "uname -a", "rustc -V", "cargo -V", "cat /proc/loadavg",
        "cat /sys/devices/system/cpu/cpu2/cpufreq/scaling_governor 2>/dev/null || true",
        "cat /sys/devices/system/cpu/intel_pstate/no_turbo 2>/dev/null || true")]
    (res / "environment.txt").write_text("\n".join(env_lines) + "\n")
    run(["cargo", "build", "--release", "--example", "windows"], res / "build-windows.log")
    (res / "corpus").mkdir()  # materialize_wikidata creates it only when it must fetch the corpus
    wd = materialize_wikidata(res / "corpus", ROOT, ROOT / "target/release/examples/windows")
    corpus = Path(wd["base_path"])
    if sha256_file(corpus) != CORPUS_SHA256:
        raise InvalidRun("wikidata corpus SHA-256 mismatch")
    (res / "inputs.txt").write_text(f"wikidata.bz2 {CORPUS_SHA256}\n")
    bins = {k: build(res, k) for k in BUILDS}
    (res / "binaries.sha256").write_text(
        "".join(f"{sha256_file(b)}  {k}\n" for k, b in bins.items()))
    for k, b in bins.items():
        run([str(b), "exactwf", str(corpus)], res / f"exact-{k}.txt")
        text = (res / f"exact-{k}.txt").read_text()
        if "exact=233 declined=0" not in text or "routing synthetic15: exact=15" not in text:
            raise InvalidRun(f"exactness gate failed ({k})")
    for k, b in bins.items():
        run(["taskset", "-c", CPU, str(b), "benchwf", str(corpus), "--repeats", str(REPEATS),
             "--raw-tsv", str(res / f"heldout_{k}_repeats.tsv")], res / f"heldout_{k}.txt")
    score(res)
    subprocess.run(["rm", "-rf", str(res / "target-baseline"), str(res / "target-native"),
                    str(res / "corpus")], check=False)


if __name__ == "__main__":
    try:
        main()
    except InvalidRun as e:
        res = Path(sys.argv[-1])
        res.mkdir(exist_ok=True)
        (res / "outcome.txt").write_text(f"OUTCOME: INVALID RUN: {e}\n")
        print(f"INVALID RUN: {e}")
        sys.exit(2)
