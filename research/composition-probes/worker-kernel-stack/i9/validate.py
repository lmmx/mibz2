#!/usr/bin/env python3
"""Dry-run validator for `bench-worker-kernel-stack-i9` (`just validate-bench-worker-kernel-stack-i9`).

Verifies:
1. `bash -n run.sh` passes cleanly.
2. `prediction.json` matches `research/cost-map/plan.py` across `default` and `jcc32` builds.
3. Unmodified `worker_stack_bench` compiles with `--features par-fused` and
   `--features par-fused,worker-kernel-stack` and passes SHA-256 exactness across
   `10t_par_fused`, `10t_par_fused_inmem`, `1t_fused`, and `1t_oneshot` on a multi-block stream.
4. `score.py` cleanly scores synthetic multi-build JSONL output against `prediction.json`.
"""

from __future__ import annotations

import hashlib
import json
import os
import shutil
import subprocess
import sys
import tempfile
from pathlib import Path

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[3]
COST_MAP = ROOT / "research/cost-map"
sys.path.insert(0, str(COST_MAP))
from plan import CostPlanner, IdeaSpec  # noqa: E402


def run(cmd: list[str], cwd: Path = ROOT, env: dict[str, str] | None = None) -> str:
    """Execute a subprocess command and return stdout, aborting on nonzero exit."""
    p = subprocess.run(cmd, cwd=cwd, env=env, capture_output=True, text=True)
    if p.returncode != 0:
        raise SystemExit(
            f"command failed ({p.returncode}): {' '.join(cmd)}\nstdout:\n{p.stdout}\nstderr:\n{p.stderr}"
        )
    return p.stdout


def main() -> None:
    """Run the CLI entry point."""
    # 1. Shell syntax check on run.sh
    run(["bash", "-n", str(HERE / "run.sh")])

    # 2. Check prediction.json matches plan.py
    pred = json.loads((HERE / "prediction.json").read_text())
    # prediction.json was frozen before #3799 added the composition-overlap term,
    # so reproduce its additive planner baseline with composition_overlap=False.
    check_specs = {
        "pf_base": IdeaSpec(name="pf_base", composition_overlap=False),
        "pf_v6b": IdeaSpec(
            name="pf_v6b",
            impls={"elimination": "V6_in_ctx", "elim_construct": "V6b"},
            composition_overlap=False,
        ),
        "pf_p6": IdeaSpec(name="pf_p6", impls={"spelling": "P6"}, composition_overlap=False),
        "pf_v6b_p6": IdeaSpec(
            name="pf_v6b_p6",
            impls={"elimination": "V6_in_ctx", "elim_construct": "V6b", "spelling": "P6"},
            composition_overlap=False,
        ),
        "pf_v6b_p6_pass1_hyp": IdeaSpec(
            name="pf_v6b_p6_pass1_hyp",
            impls={"elimination": "V6_in_ctx", "elim_construct": "V6b", "spelling": "P6"},
            price_deltas={"pass1": "0.77x"},
            composition_overlap=False,
        ),
        "pf_r7a": IdeaSpec(
            name="pf_r7a", price_deltas={"wiring": "0.65x"}, composition_overlap=False
        ),
        "pf_r7b": IdeaSpec(
            name="pf_r7b", price_deltas={"chase_or_walk": "0.80x"}, composition_overlap=False
        ),
        "pf_stack": IdeaSpec(
            name="pf_stack",
            impls={"elimination": "V6_in_ctx", "elim_construct": "V6b", "spelling": "P6"},
            price_deltas={"wiring": "0.65x", "chase_or_walk": "0.80x"},
            composition_overlap=False,
        ),
    }
    for build in ("default", "jcc32"):
        planner = CostPlanner(build=build)
        for name, spec in check_specs.items():
            r = planner.predict(spec, mode="10t_par_fused")
            want = r["predicted"]["wall_ms"]
            got = pred["builds"][build]["10t_par_fused"][name]["wall_ms"]
            assert abs(want - got) < 0.05, (
                f"{build}/{name}: prediction.json {got} != plan.py {want}"
            )

    # 3. Build & smoke-test worker_stack_bench on par-fused and par-fused,worker-kernel-stack
    with tempfile.TemporaryDirectory(prefix="validate-wks-") as td:
        td_path = Path(td)
        wt = td_path / "wt"
        shutil.copytree(
            ROOT,
            wt,
            ignore=shutil.ignore_patterns(
                "target", "target-wks*", ".git", "corpora", "windows", "__pycache__"
            ),
        )
        shutil.copy2(HERE / "harness/worker_stack_bench.rs", wt / "examples/worker_stack_bench.rs")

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

        td_target = ROOT / "target/validate-worker-kernel-stack"
        env = dict(os.environ, CARGO_TARGET_DIR=str(td_target))
        for feats in ("par-fused", "par-fused,worker-kernel-stack"):
            run(
                [
                    "cargo",
                    "build",
                    "-q",
                    "--features",
                    feats,
                    "--example",
                    "worker_stack_bench",
                ],
                cwd=wt,
                env=env,
            )
            exe = td_target / "debug/examples/worker_stack_bench"
            for mode, thr in (
                ("10t_par_fused", 2),
                ("10t_par_fused_inmem", 2),
                ("1t_fused", 1),
                ("1t_oneshot", 1),
            ):
                extra = ["--force-pool"] if "inmem" in mode else []
                out = run(
                    [
                        str(exe),
                        "--mode",
                        mode,
                        "--threads",
                        str(thr),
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

        # 4. Smoke-test score.py end-to-end
        fake_o = td_path / "fake_run"
        fake_o.mkdir()
        pf_lines = []
        t1_lines = []
        for b in ("default", "jcc32"):
            for rd in range(3):
                for arm, mult in (
                    ("pf_base", 1.00),
                    ("pf_v6b", 0.985),
                    ("pf_p6", 0.978),
                    ("pf_v6b_p6", 0.962),
                    ("pf_r7a", 0.984),
                    ("pf_r7b", 0.975),
                    ("pf_stack", 0.920),
                ):
                    pf_lines.append(
                        json.dumps(
                            {
                                "build": b,
                                "corpus": "wikidata-x4",
                                "cell": "10t_par_fused",
                                "arm": arm,
                                "round": rd,
                                "order_pos": 0,
                                "out_bytes": 838800784,
                                "wall_s": 0.109 * mult,
                                "cpu_s": 1.05 * mult,
                                "rss_kb": 88000,
                            }
                        )
                    )
                    t1_lines.append(
                        json.dumps(
                            {
                                "build": b,
                                "corpus": "text",
                                "cell": "text_1t",
                                "arm": arm,
                                "round": rd,
                                "order_pos": 0,
                                "out_bytes": 7937675,
                                "wall_s": 0.050,
                                "cpu_s": 0.050,
                                "rss_kb": 20000,
                            }
                        )
                    )
        (fake_o / "ab_par_fused.jsonl").write_text("\n".join(pf_lines) + "\n")
        (fake_o / "ab_1t.jsonl").write_text("\n".join(t1_lines) + "\n")
        run(
            [
                sys.executable,
                str(HERE / "score.py"),
                str(fake_o),
                "--prediction",
                str(HERE / "prediction.json"),
            ]
        )
        assert (fake_o / "report.md").is_file()
        assert (fake_o / "summary.json").is_file()
        assert "pf_stack: KEEP" in (fake_o / "outcome.txt").read_text()

    print("validate-bench-worker-kernel-stack-i9: ALL PASS")


if __name__ == "__main__":
    main()
