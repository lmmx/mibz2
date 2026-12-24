"""Early physical i9 wall-time transfer screen of the #2391 and #2392 decoder compositions.

Registration: docs/journal/2026-12-03-composition-transfer/registration.md (frozen before any i9 data).

Each cell is one fresh driver process (bench/composition-transfer/driver) decoding one corpus at
one thread count with every registered arm: it checks every arm's full output against the
libbzip2 digest first, then times paired rounds in rotating arm order. Elapsed wall time per
decode is the outcome; the verdicts follow the registration's frozen rule.

    python3 bench/composition-transfer/screen.py OUT_DIR           # the registered run (i9 only)
    python3 bench/composition-transfer/screen.py OUT_DIR --smoke   # a small local run, same code path
"""

from __future__ import annotations

import bz2
import hashlib
import json
import os
import platform
import random
import statistics
import subprocess
import sys
import time
from pathlib import Path

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[1]
sys.path.insert(0, str(ROOT / "bench"))

from text_knee import (  # noqa: E402
    InvalidRun,
    check_baseline_env,
    check_machine,
    materialize_wikidata,
)

REGISTRATION = "docs/journal/2026-12-03-composition-transfer/registration.md"
SEED = 2391_2392
BOOT = 10_000
THREADS = (1, 4, 8, 10, 12)
GUARD_THREADS = (1, 8)
PRIMARY = ("wikidata", "text")
GUARDS = ("records", "random", "runs", "pattern", "onebyte")
# The probes' own primary corpora (where their VM gains were measured), from #2392's
# deterministic generator: reported at 1T and 8T, never deciding.
REGIME = ("keyed_r08", "keyed_r13", "open_low_rn", "open_mid_rn")
REGIME_GEN = "research/composition-probes/direct-mtf-openlf-reverse-simd/gen_corpora.py"
ROUNDS = {"wikidata": 10, "text": 16}
GUARD_ROUNDS = 8
SETTLE_S = 1.0
MAX_IQR = 0.10
HARM_MEDIAN = 1.02
# The registered wall input (bench/wikidata.json's corpus, four streams).
WIKIDATA_X4_BZ2_SHA256 = "0b820d14299af637bf7f644d172f5efe91ad59e169cf2a50bd0962f5c89ce08e"

SHIP = ["ship"]
DA_BAR = [
    "da:bar:C1_v2b",
    "da:bar:C2_co16_k12",
    "da:bar:V2_a32_k12_dual2inl",
    "da:bar:V2_a32_k12_inllong",
]
DA_OV = ["da:ov:C2_co16_k12", "da:ov:V2_a32_k12_dual2inl", "da:ov:V2_a32_k12_inllong"]
DM = [
    "dm:par:C1_fwd_v2b",
    "dm:par:C3_fwd_dmtf_col1rc",
    "dm:par:V1_lf_dmtf_backra",
    "dm:par:V4_lf_dmtf_co_k12_s32",
]

# (name, composition, candidate, base, thread counts it applies to, primary?)
CONTRASTS = [
    ("2391-kernel", "2391", "da:bar:V2_a32_k12_dual2inl", "da:bar:C2_co16_k12", THREADS, True),
    (
        "2391-composition",
        "2391",
        "da:ov:V2_a32_k12_dual2inl",
        "da:bar:C2_co16_k12",
        THREADS[1:],
        True,
    ),
    (
        "2392-composition",
        "2392",
        "dm:par:V4_lf_dmtf_co_k12_s32",
        "dm:par:C3_fwd_dmtf_col1rc",
        THREADS,
        True,
    ),
    ("2392-openlf-1t", "2392", "dm:par:V1_lf_dmtf_backra", "dm:par:C3_fwd_dmtf_col1rc", (1,), True),
    (
        "2391-kernel-inllong",
        "2391",
        "da:bar:V2_a32_k12_inllong",
        "da:bar:C2_co16_k12",
        THREADS,
        False,
    ),
    (
        "2391-composition-inllong",
        "2391",
        "da:ov:V2_a32_k12_inllong",
        "da:bar:C2_co16_k12",
        THREADS[1:],
        False,
    ),
    ("2391-pool-only", "2391", "da:ov:C2_co16_k12", "da:bar:C2_co16_k12", THREADS[1:], False),
    ("2391-kernel-vs-C1", "2391", "da:bar:V2_a32_k12_dual2inl", "da:bar:C1_v2b", THREADS, False),
    ("2391-vs-ship-1t", "2391", "da:bar:V2_a32_k12_dual2inl", "ship", (1,), False),
    ("2391-vs-ship", "2391", "da:ov:V2_a32_k12_dual2inl", "ship", THREADS[1:], False),
    (
        "2392-openlf",
        "2392",
        "dm:par:V1_lf_dmtf_backra",
        "dm:par:C3_fwd_dmtf_col1rc",
        THREADS[1:],
        False,
    ),
    ("2392-vs-C1", "2392", "dm:par:V4_lf_dmtf_co_k12_s32", "dm:par:C1_fwd_v2b", THREADS, False),
    ("2392-dmtf-control", "2392", "dm:par:C3_fwd_dmtf_col1rc", "dm:par:C1_fwd_v2b", THREADS, False),
    ("2392-vs-ship", "2392", "dm:par:V4_lf_dmtf_co_k12_s32", "ship", THREADS, False),
]
# Headline wikidata cells that decide TRANSFERS (registration §5).
DECIDING = {
    "2391": [("2391-kernel", 1), ("2391-composition", 8), ("2391-composition", 10)],
    "2392": [("2392-openlf-1t", 1), ("2392-composition", 8), ("2392-composition", 10)],
}


def arms_for(t: int) -> list[str]:
    return SHIP + DA_BAR + (DA_OV if t > 1 else []) + DM


def output(*cmd, cwd=ROOT) -> str:
    return subprocess.run(cmd, cwd=cwd, check=True, capture_output=True, text=True).stdout.strip()


def sha256_file(path: Path) -> str:
    h = hashlib.sha256()
    with open(path, "rb") as f:
        for block in iter(lambda: f.read(1 << 20), b""):
            h.update(block)
    return h.hexdigest()


def reference(path: Path) -> tuple[str, int]:
    """The libbzip2 (Python bz2, multistream) output digest and length: the parity oracle."""
    h = hashlib.sha256()
    n = 0
    with bz2.open(path, "rb") as f:
        for block in iter(lambda: f.read(1 << 24), b""):
            h.update(block)
            n += len(block)
    return h.hexdigest(), n


# ---- statistics (pure; tested in test_screen.py) ----


def iqr_ratio(xs: list[float]) -> float:
    s = sorted(xs)
    n = len(s)
    if n < 4:
        return 0.0
    med = statistics.median(s)
    return (s[(3 * n) // 4] - s[n // 4]) / med if med > 0 else 0.0


def paired_ratio_ci(cand: list[float], base: list[float], seed: int) -> dict:
    assert len(cand) == len(base) and cand
    ratios = [c / b for c, b in zip(cand, base)]
    rng = random.Random(seed)
    n = len(ratios)
    meds = sorted(statistics.median(rng.choices(ratios, k=n)) for _ in range(BOOT))
    return {
        "median": statistics.median(ratios),
        "lo": meds[int(0.025 * BOOT)],
        "hi": meds[int(0.975 * BOOT) - 1],
        "wins": sum(r < 1.0 for r in ratios),
        "n": n,
    }


def classify(ci: dict, valid: bool) -> str:
    if not valid:
        return "INVALID"
    if ci["lo"] > 1.0 and ci["median"] > HARM_MEDIAN:
        return "HARM"
    if ci["hi"] < 1.0:
        return "WIN"
    return "NEUTRAL"


def verdict(comp: str, cells: dict, crashed: bool) -> str:
    """cells: {(contrast, corpus, t): class}. Registration §5, frozen."""
    if crashed:
        return "VOID"
    primary = {c[0] for c in CONTRASTS if c[1] == comp and c[5]}
    if any(k[0] in primary and k[1] in PRIMARY and v == "HARM" for k, v in cells.items()):
        return "REGRESSES"
    deciding = [cells.get((name, "wikidata", t), "MISSING") for name, t in DECIDING[comp]]
    if any(v in ("INVALID", "MISSING") for v in deciding):
        return "INCONCLUSIVE"
    if all(v == "WIN" for v in deciding):
        return "TRANSFERS"
    return "NO-TRANSFER"


def analyse(rows: list[dict], crashed: dict) -> dict:
    """rows: one dict per timed decode (corpus, arm, t, round, wall_ns)."""
    by: dict = {}
    for r in rows:
        by.setdefault((r["corpus"], r["t"]), {}).setdefault(r["arm"], {})[r["round"]] = r["wall_ns"]
    results = []
    cls: dict = {"2391": {}, "2392": {}}
    for (corpus, t), arms in sorted(by.items()):
        for name, comp, cand, base, ts, primary in CONTRASTS:
            if t not in ts or cand not in arms or base not in arms:
                continue
            rounds = sorted(set(arms[cand]) & set(arms[base]))
            c = [arms[cand][r] / 1e6 for r in rounds]
            b = [arms[base][r] / 1e6 for r in rounds]
            ci = paired_ratio_ci(c, b, SEED + 1009 * t + sum(map(ord, name + corpus)))
            valid = iqr_ratio(c) <= MAX_IQR and iqr_ratio(b) <= MAX_IQR
            k = classify(ci, valid)
            cls[comp][(name, corpus, t)] = k
            results.append(
                {
                    "contrast": name,
                    "composition": comp,
                    "primary": primary,
                    "corpus": corpus,
                    "threads": t,
                    "cand": cand,
                    "base": base,
                    "cand_med_ms": statistics.median(c),
                    "base_med_ms": statistics.median(b),
                    "cand_iqr": iqr_ratio(c),
                    "base_iqr": iqr_ratio(b),
                    **ci,
                    "class": k,
                }
            )
    verdicts = {
        comp: verdict(comp, cls[comp], crashed.get(comp, False)) for comp in ("2391", "2392")
    }
    return {"cells": results, "verdicts": verdicts}


# ---- the run ----


def run_cell(
    driver: Path,
    out: Path,
    corpus: str,
    path: Path,
    ref: tuple[str, int],
    t: int,
    rounds: int,
    offset: int,
    *,
    arms_override: list[str] | None = None,
    cpus: list[int] | None = None,
    plans: bool = False,
) -> tuple[list[dict], str]:
    arms = arms_override if arms_override is not None else arms_for(t)
    raw = out / "raw" / f"{corpus}-t{t}.tsv"
    load = Path("/proc/loadavg").read_text().split()[0] if Path("/proc/loadavg").exists() else "?"
    cmd = [
        str(driver),
        "--corpus",
        corpus,
        "--file",
        str(path),
        "--sha256",
        ref[0],
        "--raw-bytes",
        str(ref[1]),
        "--threads",
        str(t),
        "--rounds",
        str(rounds),
        "--offset",
        str(offset),
        "--arms",
        ",".join(arms),
    ]
    if plans:
        cmd.append("--plans")
    if cpus is not None:
        cmd = ["taskset", "-c", ",".join(map(str, cpus)), *cmd]
    t0 = time.time()
    p = subprocess.run(cmd, capture_output=True, text=True)
    raw.write_text(p.stdout)
    (out / "raw" / f"{corpus}-t{t}.stderr").write_text(p.stderr)
    rows = []
    for line in p.stdout.splitlines():
        f = line.split("\t")
        if f[0] == "RUN":
            rows.append(
                {
                    "corpus": f[1],
                    "arm": f[2],
                    "t": int(f[3]),
                    "round": int(f[4]),
                    "wall_ns": int(f[6]),
                }
            )
    status = "ok" if p.returncode == 0 else f"exit {p.returncode}"
    print(
        f"cell {corpus} t={t}: {status}, {len(rows)} decodes, {time.time() - t0:.1f} s, load1 {load}",
        flush=True,
    )
    return rows, status


def main() -> int:
    out = Path(sys.argv[1]).resolve()
    smoke = "--smoke" in sys.argv[2:]
    crossover = "--crossover" in sys.argv[2:]
    (out / "raw").mkdir(parents=True, exist_ok=False)
    meta = {
        "registration": (CROSSOVER_REGISTRATION if crossover else REGISTRATION),
        "smoke": smoke,
        "seed": SEED,
        "architecture_crossover": crossover,
    }
    try:
        check_baseline_env()
        cores = None
        if not smoke:
            cores = check_machine(out)
        meta["head"] = output("git", "rev-parse", "HEAD")
        meta["dirty"] = bool(output("git", "status", "--porcelain", "--untracked-files=no"))
        meta["rustc"] = output("rustc", "-Vv")
        meta["uname"] = platform.uname()._asdict()
        gov = Path("/sys/devices/system/cpu/cpu0/cpufreq/scaling_governor")
        meta["governor"] = gov.read_text().strip() if gov.exists() else None
        if meta["dirty"] and not smoke:
            raise InvalidRun("the checkout must be clean at the ready pin")

        target = ROOT / "target" / "composition-transfer"
        env = dict(os.environ, CARGO_TARGET_DIR=str(target / "driver"))
        subprocess.run(
            ["cargo", "build", "--release", "--locked"], cwd=HERE / "driver", env=env, check=True
        )
        driver = target / "driver" / "release" / "composition-transfer-driver"
        env = dict(os.environ, CARGO_TARGET_DIR=str(target / "root"))
        subprocess.run(
            ["cargo", "build", "--release", "--locked", "--example", "ab", "--example", "windows"],
            cwd=ROOT,
            env=env,
            check=True,
        )
        ex = target / "root" / "release" / "examples"

        corp = target / f"corpora-{int(time.time())}"
        corp.mkdir(parents=True)
        files: dict[str, Path] = {}
        wd = materialize_wikidata(corp, ROOT, ex / "windows")
        if wd["wall_bz2_sha256"] != WIKIDATA_X4_BZ2_SHA256:
            raise InvalidRun(f"wikidata x4 SHA-256 {wd['wall_bz2_sha256']} differs from registered")
        files["wikidata"] = Path(wd["wall_path"])
        gen = subprocess.run(
            [str(ex / "ab"), "gen", str(corp), "4"], capture_output=True, text=True, check=True
        )
        (out / "generator-stderr.txt").write_text(gen.stderr)
        if "text source: pinned" not in gen.stderr:
            raise InvalidRun("ab gen did not use the pinned bench text")
        for name in ("text", *GUARDS):
            files[name] = corp / f"{name}.bz2"
        regime_dir = corp / "regime"
        regime = subprocess.run(
            [sys.executable, str(ROOT / REGIME_GEN), str(regime_dir)],
            capture_output=True,
            text=True,
            check=True,
        )
        (out / "regime-generator.txt").write_text(regime.stdout + regime.stderr)
        for name in REGIME:
            files[name] = regime_dir / f"{name}.bz2"
        refs = {}
        for name, path in files.items():
            refs[name] = reference(path)
            meta.setdefault("corpora", {})[name] = {
                "bz2_sha256": sha256_file(path),
                "raw_sha256": refs[name][0],
                "raw_bytes": refs[name][1],
            }
        save(out / "meta.json", meta)

        if crossover:
            return run_crossover(driver, out, files, refs, cores, smoke)

        cells = [(c, t, ROUNDS[c]) for c in PRIMARY for t in THREADS]
        cells += [(g, t, GUARD_ROUNDS) for g in (*GUARDS, *REGIME) for t in GUARD_THREADS]
        if smoke:
            cells = [("text", 1, 3), ("text", 4, 3), ("records", 1, 2)]
        rng = random.Random(SEED)
        rng.shuffle(cells)
        rows: list[dict] = []
        crashed: dict = {}
        statuses = {}
        for corpus, t, rounds in cells:
            time.sleep(SETTLE_S)
            got, status = run_cell(
                driver, out, corpus, files[corpus], refs[corpus], t, rounds, rng.randrange(1000)
            )
            rows += got
            statuses[f"{corpus}-t{t}"] = status
            if status != "ok":
                # A parity failure or crash voids every composition whose arms ran in the cell;
                # the stderr names the arm.
                crashed["2391"] = crashed["2392"] = True
        res = analyse(rows, crashed)
        res["statuses"] = statuses
        save(out / "results.json", res)
        lines = [f"{c}: {v}" for c, v in res["verdicts"].items()]
        if smoke:
            lines.insert(0, "SMOKE (not evidence)")
        (out / "outcome.txt").write_text("\n".join(lines) + "\n")
        write_summary(out, res)
        print("\n".join(lines))
        return 0
    except InvalidRun as why:
        (out / "outcome.txt").write_text(f"VOID: {why}\n")
        print(f"VOID: {why}")
        return 1


# Architecture is another forced arm of the existing crossover, not a runtime threshold.
# This diagnostic uses the existing paired estimator; it never authorises adoption.
CROSSOVER_REGISTRATION = "docs/journal/2026-12-03-dense-anchor-crossover.md"
CROSSOVER_THREADS = (1, 2, 3, 4, 5, 6, 7, 8, 10, 12)


def crossover_arms(t):
    return ["ship", "da:" + ("bar" if t == 1 else "ov") + ":V2_a32_k12_dual2inl"]


def crossover_cells(smoke=False):
    if smoke:
        return [("text", 1, "unpinned", 3), ("text", 2, "unpinned", 3)]
    return [
        (c, t, placement, ROUNDS.get(c, GUARD_ROUNDS))
        for c in (*PRIMARY, *GUARDS)
        for t in (CROSSOVER_THREADS if c in PRIMARY else CROSSOVER_THREADS[:8])
        for placement in ("unpinned", "pinned")
        if placement != "pinned" or t <= 10
    ]


def crossover_cell(rows, corpus, t, rounds, status):
    """Require complete paired rounds: never intersect away missing or duplicate evidence."""
    arms = crossover_arms(t)
    by_arm = {a: {} for a in arms}
    valid = status == "ok"
    for row in rows:
        a, r = row["arm"], row["round"]
        if (
            a not in by_arm
            or row["corpus"] != corpus
            or row["t"] != t
            or r in by_arm.get(a, {})
            or row["wall_ns"] <= 0
        ):
            valid = False
            continue
        by_arm[a][r] = row["wall_ns"] / 1e6
    if not valid or any(set(rs) != set(range(rounds)) for rs in by_arm.values()):
        return {"class": "INVALID", "reason": "incomplete, duplicate or failed paired cell"}
    base, cand = ([by_arm[a][r] for r in range(rounds)] for a in arms)
    ci = paired_ratio_ci(cand, base, SEED + t + sum(map(ord, corpus)))
    valid = max(iqr_ratio(base), iqr_ratio(cand)) <= MAX_IQR
    # Unlike the historical transfer decision, report *every* credible primary loss.
    classification = (
        "INVALID"
        if not valid
        else "FASTER"
        if ci["hi"] < 1
        else "SLOWER"
        if ci["lo"] > 1
        else "UNRESOLVED"
    )
    return {
        **ci,
        "class": classification,
        "base_ms": statistics.median(base),
        "cand_ms": statistics.median(cand),
        "base_iqr": iqr_ratio(base),
        "cand_iqr": iqr_ratio(cand),
    }


def run_crossover(driver, out, files, refs, cores, smoke):
    cells = crossover_cells(smoke)
    random.Random(SEED).shuffle(cells)
    results = []
    for corpus, t, placement, rounds in cells:
        cell_out = out / placement
        (cell_out / "raw").mkdir(parents=True, exist_ok=True)
        cpus = [core[0] for core in cores[:t]] if placement == "pinned" else None
        time.sleep(SETTLE_S)
        rows, status = run_cell(
            driver,
            cell_out,
            corpus,
            files[corpus],
            refs[corpus],
            t,
            rounds,
            SEED % 2,
            arms_override=crossover_arms(t),
            cpus=cpus,
            plans=True,
        )
        plan_rows = {}
        raw_path = cell_out / "raw" / f"{corpus}-t{t}.tsv"
        for line in raw_path.read_text().splitlines():
            f = line.split("\t")
            if f[0] == "PLAN" and len(f) >= 8:
                plan_rows[f[2]] = {
                    "workers": int(f[4]),
                    "decoder_threads": int(f[5]),
                    "window": int(f[6]),
                    "built": f[7],
                }
        if set(plan_rows) != set(crossover_arms(t)):
            status = "missing execution plan"
        cell = {
            "corpus": corpus,
            "requested_threads": t,
            "placement": placement,
            "plans": plan_rows,
            "cpus": cpus,
            "arms": crossover_arms(t),
            **crossover_cell(rows, corpus, t, rounds, status),
        }
        results.append(cell)
        save(
            out / "crossover.json",
            {"cells": results, "complete": False, "adoption": "NOT EVALUATED", "smoke": smoke},
        )
    # No single crossing is assumed; retain all cells, including holes/reversals.
    complete = all(c["class"] != "INVALID" for c in results)
    save(
        out / "crossover.json",
        {"cells": results, "complete": complete, "adoption": "NOT EVALUATED", "smoke": smoke},
    )
    lines = [
        "| corpus | requested T | placement | wall ratio [95% CI] | result |",
        "|---|---:|---|---|---|",
    ]
    for c in sorted(results, key=lambda x: (x["corpus"], x["placement"], x["requested_threads"])):
        ratio = f"{c['median']:.4f} [{c['lo']:.4f}, {c['hi']:.4f}]" if "median" in c else "missing"
        lines.append(
            f"| {c['corpus']} | {c['requested_threads']} | {c['placement']} | {ratio} | {c['class']} |"
        )
    (out / "summary.md").write_text("\n".join(lines) + "\n")
    outcome = (
        "SMOKE (not evidence)"
        if smoke
        else "CROSSOVER MEASURED (not adoption)"
        if complete
        else "INCOMPLETE"
    )
    (out / "outcome.txt").write_text(outcome + "\n")
    return 0 if complete else 1


def save(path: Path, obj) -> None:
    path.write_text(json.dumps(obj, indent=2, default=str) + "\n")


def write_summary(out: Path, res: dict) -> None:
    lines = [
        "| contrast | corpus | t | cand ms | base ms | ratio [95% CI] | wins | class |",
        "|---|---|---:|---:|---:|---|---:|---|",
    ]
    for c in res["cells"]:
        mark = "" if c["primary"] else " (s)"
        lines.append(
            f"| {c['contrast']}{mark} | {c['corpus']} | {c['threads']} | {c['cand_med_ms']:.1f} | {c['base_med_ms']:.1f} | "
            f"{c['median']:.3f} [{c['lo']:.3f}, {c['hi']:.3f}] | {c['wins']}/{c['n']} | {c['class']} |"
        )
    (out / "summary.md").write_text("\n".join(lines) + "\n\n" + json.dumps(res["verdicts"]) + "\n")


if __name__ == "__main__":
    sys.exit(main())
