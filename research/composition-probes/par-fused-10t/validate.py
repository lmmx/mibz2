#!/usr/bin/env python3
"""Dry-run validator for `bench-par-fused-i9` (`just validate-bench-par-fused-i9`).

Verifies:
1. `test_readback_plan.py` passes (planner comparison, >2pp residual diagnosis, lever re-prediction).
2. `prediction.json` matches `research/cost-map/plan.py` for `10t_par_fused` (`default` and `jcc32`).
3. Unmodified `par_fused_bench` compiles with `--features par-fused` and passes byte-exact + SHA-256
   parity across `10t_stream`, `10t_direct`, `10t_inmem`, `10t_par_fused`, and `10t_par_fused_inmem`
   on a multi-block synthetic stream.
4. `patch_stage.py` cleanly instruments a throwaway copy of the tree and compiles `stage_counters_pf`,
   producing valid stage-counter JSON for `10t_stream`, `10t_direct`, and `10t_par_fused`.
"""

from __future__ import annotations

import hashlib
import json
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[2]
COST_MAP = ROOT / "research/cost-map"
sys.path.insert(0, str(COST_MAP))
from plan import CostPlanner, IdeaSpec  # noqa: E402


def run(cmd: list[str], cwd: Path = ROOT, env: dict[str, str] | None = None) -> str:
    """Run a subprocess command and return stdout, aborting loudly on nonzero exit."""
    p = subprocess.run(cmd, cwd=cwd, env=env, capture_output=True, text=True)
    if p.returncode != 0:
        raise SystemExit(
            f"command failed ({p.returncode}): {' '.join(cmd)}\nstdout:\n{p.stdout}\nstderr:\n{p.stderr}"
        )
    return p.stdout


def main() -> None:
    """Execute the complete bench-par-fused-i9 dry-run validation suite."""
    # 1. Unit tests for readback_plan.py
    run([sys.executable, str(HERE / "test_readback_plan.py")])

    # 2. Check prediction.json matches plan.py
    pred = json.loads((HERE / "prediction.json").read_text())
    for build in ("default", "jcc32"):
        planner = CostPlanner(build=build)
        r = planner.predict(IdeaSpec(name="10t_par_fused"), mode="10t_par_fused")
        want = r["predicted"]["wall_ms"]
        got = pred["builds"][build]["10t_par_fused"]["wall_ms"]
        assert abs(want - got) < 0.05, f"{build}: prediction.json {got} != plan.py {want}"

    # 3. Build & smoke test par_fused_bench and patched stage_counters_pf in a temporary worktree
    with tempfile.TemporaryDirectory(prefix="validate-par-fused-") as td:
        td_path = Path(td)
        wt = td_path / "wt"
        # Copy tracked + local files needed for cargo build (works cleanly on dirty/uncommitted trees too)
        shutil.copytree(
            ROOT,
            wt,
            ignore=shutil.ignore_patterns("target", ".git", "corpora", "windows", "__pycache__"),
        )
        shutil.copy2(HERE / "harness/par_fused_bench.rs", wt / "examples/par_fused_bench.rs")

        # Synthesize a multi-block .bz2 corpus (mixed text + runs, ~350 KiB -> 4 blocks at -1)
        raw = bytearray()
        for i in range(6000):
            raw.extend(
                f'{{"id":"Q{i}","n":{i * 7 % 977},"s":"alpha beta gamma {i % 29}"}}\n'.encode()
            )
        raw.extend(b"Z" * 16_000)
        raw_bytes = bytes(raw)
        ref_sha = hashlib.sha256(raw_bytes).hexdigest()
        bz2_path = td_path / "smoke.bz2"
        p = subprocess.run(["bzip2", "-c", "-1"], input=raw_bytes, capture_output=True, check=True)
        bz2_path.write_bytes(p.stdout)

        # Build unmodified candidate par_fused_bench (dev profile for fast CI dry run)
        td_target = ROOT / "target/validate-par-fused"
        env = dict(**__import__("os").environ, CARGO_TARGET_DIR=str(td_target))
        run(
            ["cargo", "build", "-q", "--features", "par-fused", "--example", "par_fused_bench"],
            cwd=wt,
            env=env,
        )
        bench_bin = td_target / "debug/examples/par_fused_bench"

        for mode in (
            "10t_stream",
            "10t_direct",
            "10t_inmem",
            "10t_par_fused",
            "10t_par_fused_inmem",
        ):
            extra = ["--force-pool"] if "inmem" in mode else []
            out = run(
                [
                    str(bench_bin),
                    "--mode",
                    mode,
                    "--threads",
                    "2",
                    "--file",
                    str(bz2_path),
                    "--verify-sha",
                    "--expect-bytes",
                    str(len(raw_bytes)),
                    "--expect-sha",
                    ref_sha,
                    *extra,
                ]
            )
            rec = json.loads(out.strip())
            assert rec["sha256"] == ref_sha, rec
            assert rec["out_bytes"] == len(raw_bytes), rec

        # 4. Patch the temporary copy with stage counters and smoke-test stage_counters_pf
        run([sys.executable, str(HERE / "harness/patch_stage.py"), str(wt)])
        run(
            [
                "cargo",
                "build",
                "-q",
                "--features",
                "par-fused,stage-counters",
                "--example",
                "stage_counters_pf",
            ],
            cwd=wt,
            env=env,
        )
        pmu_json = td_path / "pmu_plan.json"
        pmu_tsv = td_path / "pmu_plan.tsv"
        run(
            [
                sys.executable,
                str(ROOT / "research/explorations/stage-counters-i9/discover_pmu.py"),
                "--json-out",
                str(pmu_json),
                "--tsv-out",
                str(pmu_tsv),
            ]
        )
        sc_bin = td_target / "debug/examples/stage_counters_pf"
        sc_env = dict(**env, MIBZ2_STAGE_PLAN=str(pmu_tsv), MIBZ2_STAGE_PASS="wall")
        for mode in ("10t_stream", "10t_direct", "10t_par_fused"):
            out = run(
                [
                    str(sc_bin),
                    "--mode",
                    mode,
                    "--threads",
                    "2",
                    "--file",
                    str(bz2_path),
                    "--reps",
                    "2",
                    "--verify-first",
                    "--expect-bytes",
                    str(len(raw_bytes)),
                    "--expect-sha",
                    ref_sha,
                ],
                env=sc_env,
            )
            lines = [json.loads(ln) for ln in out.strip().splitlines()]
            assert len(lines) == 2
            assert lines[0]["sha256"] == ref_sha
            roles = lines[0]["perf"]["roles"]
            assert roles, f"no roles recorded for {mode}: {lines[0]['perf']}"
            stages_seen = {
                st
                for role_rec in roles.values()
                for st, rec in role_rec["stages"].items()
                if rec.get("entries", 0) > 0
            }
            if mode == "10t_par_fused":
                assert "magic_scan" in stages_seen, stages_seen
                assert "huffman_scan" in stages_seen, stages_seen
                assert "mtf_rle2" in stages_seen, stages_seen

    print("validate-bench-par-fused-i9: ALL PASS")


if __name__ == "__main__":
    main()
