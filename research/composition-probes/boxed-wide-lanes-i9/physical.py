#!/usr/bin/env python3
"""Frozen physical i9 screen of eight forward Open lanes on the shipped boxed slabs.

Investigation `decoder-composition--boxed-wide-lanes-i9`. Registration: README.md beside this
file (frozen before any i9 data). Recipe: `just bench-boxed-wide-lanes` (physical.sh). All three
arms are built from the recipe's own checkout: `base` with default features (four lanes, the
shipped walk), `cand` with `--features open-lanes8` (eight lanes over the same 16 anchors and the
same boxed 4 KiB slabs, the per-lane step compiled as the shipped loop) and `candu` with
`open-lanes8 open-lanes-unrolled` (the step written out once per lane). Each sample is one fresh
`examples/a6b_endpoint_run` process: a timed whole decode, then a second decode hashed by
sha256sum. Diagnostic only: no production change,
adoption or release gate.

    python3 physical.py run OUT_DIR [--vm] [--rounds N]
    python3 physical.py score OUT_DIR
"""

from __future__ import annotations

import argparse
import bz2
import hashlib
import json
import math
import os
import shutil
import statistics
import subprocess
import sys
import tempfile
from pathlib import Path
from typing import Any

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[2]
sys.path.insert(0, str(ROOT / "bench"))

from mtf_fold import paired_ratio_ci  # noqa: E402

# arm -> cargo features: the shipped four-lane walk; eight lanes as the shipped loop compiles them
# (the per-lane step a rolled loop); eight lanes with the step written out once per lane
FEATURES = {"base": "", "cand": "open-lanes8", "candu": "open-lanes8 open-lanes-unrolled"}
ARMS = tuple(FEATURES)
CANDIDATES = ("cand", "candu")
# Williams design for three arms: each arm first, second and third, and each ordered pair
# adjacent, equally often over every six rounds
ORDERS = (
    ("base", "cand", "candu"),
    ("cand", "candu", "base"),
    ("candu", "base", "cand"),
    ("base", "candu", "cand"),
    ("cand", "base", "candu"),
    ("candu", "cand", "base"),
)
# (corpus, workers): primary, whole-machine secondary, non-Wikidata guard
CELLS = (("wikidata", 1), ("wikidata", 10), ("text", 1))
VM_CELLS = (("wikidata", 1), ("text", 1))
ROUNDS = 18
TIMEOUT_S = 180.0
TOOLCHAIN = "rustc 1.99.1 "
MACHINE = "i9-10900K"

# Frozen decision rule (README, "Decision rule"); ratios are cand / base wall seconds.
GO_R1_HI = 0.98
GO_R10_HI = 1.00
GO_TEXT_HI = 1.01
STOP_R1_LO = 0.99
STOP_R10_LO = 1.00
STOP_TEXT_LO = 1.02
RSS_MAX_KIB = 512


class InvalidRun(RuntimeError):
    """A frozen precondition failed: VOID, nothing is scored."""


class ByteMismatch(RuntimeError):
    """An arm produced output other than the reference: FAIL."""


def output(*cmd: str, cwd: Path = ROOT) -> str:
    """Run a command and return its stripped standard output."""
    return subprocess.check_output(cmd, cwd=cwd, text=True).strip()


def sha256(path: Path, opener=open) -> str:
    """The SHA-256 of a file's bytes, through `opener` (e.g. `bz2.open` for decoded bytes)."""
    with opener(path, "rb") as f:
        return hashlib.file_digest(f, "sha256").hexdigest()


def save(path: Path, value: Any) -> None:
    """Write `value` as indented JSON."""
    path.write_text(json.dumps(value, indent=2, allow_nan=False) + "\n", encoding="utf-8")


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


def build(build_root: Path) -> dict[str, dict[str, Path]]:
    """Both arms' `a6b_endpoint_run` (and base's `ab`, `windows` helpers), isolated targets."""
    env = {k: v for k, v in os.environ.items() if k not in ("CARGO_TARGET_DIR", "RUSTFLAGS")}
    bins: dict[str, dict[str, Path]] = {}
    for arm in ARMS:
        target = build_root / f"target-{arm}"
        examples = ["a6b_endpoint_run"] + (["ab", "windows"] if arm == "base" else [])
        args = ["cargo", "build", "--release", "--locked", "--target-dir", str(target)]
        if FEATURES[arm]:
            args += ["--features", FEATURES[arm]]
        for name in examples:
            args += ["--example", name]
        subprocess.run(args, cwd=ROOT, check=True, env=env)
        bins[arm] = {}
        for name in examples:
            dest = build_root / f"{arm}-{name}"
            shutil.copy2(target / "release" / "examples" / name, dest)
            bins[arm][name] = dest
    digests = {sha256(bins[a]["a6b_endpoint_run"]) for a in ARMS}
    if len(digests) != len(ARMS):
        raise InvalidRun("two arms built identical binaries")
    return bins


def corpora(tmp: Path, bins: dict[str, dict[str, Path]]) -> dict[str, Path]:
    """Wikidata x4 (bench/wikidata.json, SHA-256 checked) and the crate's text corpus."""
    spec = json.loads((ROOT / "bench/wikidata.json").read_text(encoding="utf-8"))
    sample = next(
        (
            p
            for p in (ROOT / "corpora/wikidata-sample.bz2", ROOT / "corpora/wikidata.bz2")
            if p.exists() and sha256(p) == spec["corpus_sha256"]
        ),
        None,
    )
    if sample is None:
        import wikidata

        windows = tmp / "windows"
        windows.mkdir()
        remote = output("git", "remote", "get-url", "origin")
        data = tmp / "bench-data"
        subprocess.run(["git", "init", "--quiet", str(data)], check=True)
        subprocess.run(
            ["git", "fetch", "--quiet", "--no-tags", "--depth=1", remote, "bench-data"],
            cwd=data,
            check=True,
        )
        for w in spec["windows"]:
            name = w["name"] + ".bin"
            (windows / name).write_bytes(
                subprocess.check_output(
                    ["git", "show", f"FETCH_HEAD:{spec['windows_dir']}/{name}"], cwd=data
                )
            )
        sample = tmp / "wikidata.bz2"
        wikidata.build(spec, windows, str(bins["base"]["windows"]), sample)
    if sha256(sample) != spec["corpus_sha256"]:
        raise InvalidRun("unexpected Wikidata input hash")
    x4 = tmp / "wikidata-x4.bz2"
    with x4.open("wb") as dest:
        for _ in range(4):
            with sample.open("rb") as src:
                shutil.copyfileobj(src, dest)
    gen = tmp / "corpora"
    subprocess.run([str(bins["base"]["ab"]), "gen", str(gen), "16"], check=True)
    return {"wikidata": x4, "text": gen / "text.bz2"}


def sample(binary: Path, path: Path, k: int) -> dict[str, Any]:
    """One fresh process: wall, bytes, peak RSS and SHA-256 of a second decode."""
    proc = subprocess.run(
        [str(binary), str(path), str(k)], timeout=TIMEOUT_S, text=True, capture_output=True
    )
    if proc.returncode != 0:
        msg = proc.stderr.strip()[-2000:]
        if "CRC mismatch" in msg:
            raise ByteMismatch(msg)
        raise InvalidRun(f"sample failed ({proc.returncode}): {msg}")
    try:
        row = json.loads(proc.stdout)
    except json.JSONDecodeError as exc:
        raise InvalidRun(f"malformed sample output: {exc}") from exc
    if not isinstance(row, dict) or not isinstance(row.get("wall_s"), (int, float)):
        raise InvalidRun(f"malformed sample row: {row!r}")
    return row


def schedule(cells: tuple[tuple[str, int], ...], rounds: int) -> list[dict[str, Any]]:
    """Complete rounds in the Williams orders, every cell each round."""
    return [
        {"round": r, "order": list(ORDERS[r % len(ORDERS)]), "cells": cells} for r in range(rounds)
    ]


def run(out: Path, *, vm: bool, rounds: int) -> int:
    """Run the frozen attempt (or a VM screen) into `out` and score it."""
    out.mkdir(parents=True, exist_ok=True)
    cells = VM_CELLS if vm else CELLS
    lscpu = output("lscpu")
    (out / "lscpu.txt").write_text(lscpu + "\n", encoding="utf-8")
    if not vm:
        if MACHINE not in lscpu:
            raise InvalidRun(f"registered machine is the {MACHINE}")
        if output("git", "status", "--porcelain", "--untracked-files=no"):
            raise InvalidRun("recipe checkout has tracked changes")
        if len(os.sched_getaffinity(0)) != 20:
            raise InvalidRun("all twenty workstation CPUs must be available")
    if not output("rustc", "-V").startswith(TOOLCHAIN):
        raise InvalidRun(f"registered toolchain is {TOOLCHAIN.strip()}")
    (out / "commits.txt").write_text(
        f"head {output('git', 'rev-parse', 'HEAD')}\n"
        + "".join(f"{a} features [{f}]\n" for a, f in FEATURES.items()),
        encoding="utf-8",
    )
    shutil.copy2(HERE / "README.md", out / "registration.md")
    with tempfile.TemporaryDirectory(prefix="boxed-wide-lanes-") as td:
        tmp = Path(td)
        bins = build(tmp)
        save(
            out / "binaries.json",
            {a: {k: sha256(p) for k, p in b.items()} for a, b in bins.items()},
        )
        files = corpora(tmp, bins)
        want = {name: sha256(path, bz2.open) for name, path in files.items()}
        save(
            out / "inputs.json",
            {n: {"compressed": sha256(p), "decoded": want[n]} for n, p in files.items()},
        )
        plan = schedule(cells, rounds)
        save(out / "plan.json", {"vm": vm, "rounds": rounds, "cells": cells, "schedule": plan})
        temp0 = package_temp_c()
        with (out / "rows.jsonl").open("w", encoding="utf-8") as f:
            for step in plan:
                for corpus, k in step["cells"]:
                    for arm in step["order"]:
                        row = sample(bins[arm]["a6b_endpoint_run"], files[corpus], k)
                        if row.get("sha256") != want[corpus] or row.get("k") != k:
                            raise ByteMismatch(f"{arm} {corpus}/{k}: {row!r}")
                        row.update(
                            round=step["round"], arm=arm, corpus=corpus, temp_c=package_temp_c()
                        )
                        f.write(json.dumps(row) + "\n")
                        f.flush()
        save(out / "thermal.json", {"start_c": temp0, "end_c": package_temp_c()})
    return score(out)


def summarise(rows: list[dict[str, Any]], cells, rounds: int, arm: str = "cand") -> dict[str, Any]:
    """Per cell: medians, paired `arm`/base ratio with its 95% interval, and RSS delta."""
    cellsum: dict[str, Any] = {}
    for corpus, k in cells:
        key = f"{corpus}/{k}"
        by = {
            a: {
                r["round"]: r
                for r in rows
                if r["arm"] == a and r["corpus"] == corpus and r["k"] == k
            }
            for a in ("base", arm)
        }
        rs = sorted(set(by["base"]) & set(by[arm]))
        if len(rs) != rounds:
            raise InvalidRun(f"{arm} {key}: {len(rs)} complete pairs, {rounds} registered")
        cand = [by[arm][r]["wall_s"] for r in rs]
        base = [by["base"][r]["wall_s"] for r in rs]
        g, lo, hi = paired_ratio_ci(cand, base)
        rss = statistics.median(by[arm][r]["maxrss_kib"] - by["base"][r]["maxrss_kib"] for r in rs)
        cellsum[key] = {
            "pairs": len(rs),
            "base_median_s": statistics.median(base),
            "cand_median_s": statistics.median(cand),
            "ratio": g,
            "lo": lo,
            "hi": hi,
            "median_rss_delta_kib": rss,
        }
    return cellsum


def verdict(cs: dict[str, Any], *, vm: bool) -> str:
    """One candidate under the frozen rule (README). A VM screen never yields GO or STOP."""
    if any(not math.isfinite(c["ratio"]) for c in cs.values()):
        return "VOID (non-finite ratio)"
    if vm:
        return "SCREEN (VM: no verdict)"
    r1, r10, rt = cs["wikidata/1"], cs["wikidata/10"], cs["text/1"]
    if r1["lo"] >= STOP_R1_LO or r10["lo"] > STOP_R10_LO or rt["lo"] > STOP_TEXT_LO:
        return "STOP"
    if (
        r1["hi"] < GO_R1_HI
        and r10["hi"] <= GO_R10_HI
        and rt["hi"] <= GO_TEXT_HI
        and r1["median_rss_delta_kib"] <= RSS_MAX_KIB
    ):
        return "GO"
    return "INCONCLUSIVE"


def combine(per_arm: dict[str, str]) -> str:
    """The investigation's verdict: GO if any candidate GOes, STOP if every one STOPs."""
    vs = list(per_arm.values())
    for prefix in ("VOID", "SCREEN"):
        hit = next((v for v in vs if v.startswith(prefix)), None)
        if hit:
            return hit
    if "GO" in vs:
        return "GO"
    if all(v == "STOP" for v in vs):
        return "STOP"
    return "INCONCLUSIVE"


def score(out: Path) -> int:
    """Score `out`'s rows under the frozen rule into summary.json and outcome.txt."""
    plan = json.loads((out / "plan.json").read_text(encoding="utf-8"))
    rows = [
        json.loads(line) for line in (out / "rows.jsonl").read_text(encoding="utf-8").splitlines()
    ]
    cells = [tuple(c) for c in plan["cells"]]
    thermal_path = out / "thermal.json"
    thermal = json.loads(thermal_path.read_text()) if thermal_path.exists() else None
    arms = {a: summarise(rows, cells, plan["rounds"], a) for a in CANDIDATES}
    per_arm = {a: verdict(cs, vm=plan["vm"]) for a, cs in arms.items()}
    v = combine(per_arm)
    save(
        out / "summary.json",
        {"arms": arms, "per_arm": per_arm, "verdict": v, "thermal": thermal},
    )
    lines = [v]
    for a, cs in arms.items():
        lines.append(f"{a} ({FEATURES[a]}): {per_arm[a]}")
        lines += [
            f"  {k}: {a}/base {c['ratio']:.4f} [{c['lo']:.4f}, {c['hi']:.4f}] "
            f"base {c['base_median_s']:.4f}s {a} {c['cand_median_s']:.4f}s "
            f"rss {c['median_rss_delta_kib']:+.0f} KiB"
            for k, c in cs.items()
        ]
    (out / "outcome.txt").write_text("\n".join(lines) + "\n", encoding="utf-8")
    print("\n".join(lines))
    return 0


def main(argv: list[str] | None = None) -> int:
    """Command-line entry point."""
    ap = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    sub = ap.add_subparsers(dest="cmd", required=True)
    r = sub.add_parser("run")
    r.add_argument("out", type=Path)
    r.add_argument("--vm", action="store_true", help="screen off the i9: no verdict")
    r.add_argument("--rounds", type=int, default=ROUNDS)
    s = sub.add_parser("score")
    s.add_argument("out", type=Path)
    a = ap.parse_args(argv)
    if a.cmd == "run":
        if not a.vm and a.rounds != ROUNDS:
            raise SystemExit(f"the i9 run is frozen at {ROUNDS} rounds")
        try:
            return run(a.out, vm=a.vm, rounds=a.rounds)
        except InvalidRun as exc:
            (a.out / "outcome.txt").write_text(f"VOID ({exc})\n", encoding="utf-8")
            print(f"VOID ({exc})", file=sys.stderr)
            return 2
        except ByteMismatch as exc:
            (a.out / "outcome.txt").write_text(f"FAIL (output mismatch: {exc})\n", encoding="utf-8")
            print(f"FAIL ({exc})", file=sys.stderr)
            return 3
    return score(a.out)


if __name__ == "__main__":
    raise SystemExit(main())
