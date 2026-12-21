#!/usr/bin/env python3
"""Dry-run validator for `bench-atlas-stack-i9` (`just validate-bench-atlas-stack-i9`).

Verifies:
1. `bash -n run.sh` passes and `run.sh` satisfies `frontier/OPERATIONS.md` + Standing Rule #4.
2. `prediction.json` contains parents, non-Open statement, counter predictions, and frozen rule.
3. Unmodified `worker_stack_bench` compiles with `--features par-fused,worker-kernel-stack`,
   `--features par-fused,atlas-stack`, and `--features par-fused,worker-kernel-stack,atlas-stack`,
   passes `asm_check.py` (machine-code parity & intended hot loops), passes SHA-256 exactness
   across `10t_par_fused`, `10t_par_fused_inmem`, and `1t_oneshot`, and leaves `git status` intact.
4. `score.py` evaluates synthetic KEEP, UNEXPLAINED (missing/flat/multiplexed counters), HOLD,
   and STOP (breadth regression, no win, missing exactness/asm_check, incomplete cell) datasets.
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
HARNESS = ROOT / "research/composition-probes/worker-kernel-stack/i9/harness/worker_stack_bench.rs"


def run(cmd: list[str], cwd: Path = ROOT, env: dict[str, str] | None = None) -> str:
    p = subprocess.run(cmd, cwd=cwd, env=env, capture_output=True, text=True)
    if p.returncode != 0:
        raise SystemExit(
            f"command failed ({p.returncode}): {' '.join(cmd)}\nstdout:\n{p.stdout}\nstderr:\n{p.stderr}"
        )
    return p.stdout


def git_status() -> str:
    return subprocess.check_output(["git", "status", "--porcelain"], cwd=ROOT, text=True)


def synth_rows(mult_def: float, mult_jcc: float, breadth_mult: float = 1.0) -> tuple[list[str], list[str], list[str]]:
    pf, br, t1 = [], [], []
    for b, m in (("default", mult_def), ("jcc32", mult_jcc)):
        for rd in range(6):
            for arm, f in (("pf_base", 1.10), ("pf_base_atlas", 1.10 * m), ("pf_wk", 1.00), ("pf_wk_atlas", m)):
                for cell in ("10t_par_fused", "10t_par_fused_inmem"):
                    pf.append(
                        json.dumps(
                            {
                                "build": b,
                                "corpus": "wikidata-x4",
                                "cell": cell,
                                "arm": arm,
                                "round": rd,
                                "order_pos": 0,
                                "out_bytes": 838800784,
                                "wall_s": 0.101 * f,
                                "cpu_s": 0.970 * f,
                                "rss_kb": 65000,
                            }
                        )
                    )
            for c in ("text", "runs", "pattern", "records", "random"):
                for arm, f in (("pf_wk", 1.00), ("pf_wk_atlas", breadth_mult)):
                    br.append(
                        json.dumps(
                            {
                                "build": b,
                                "corpus": c,
                                "cell": f"breadth_{c}",
                                "arm": arm,
                                "round": rd,
                                "order_pos": 0,
                                "out_bytes": 1000000,
                                "wall_s": 0.050 * f,
                                "cpu_s": 0.200 * f,
                                "rss_kb": 50000,
                            }
                        )
                    )
            for cell in ("1t_oneshot", "text_1t"):
                for arm, f in (("pf_wk", 1.00), ("pf_wk_atlas", 1.00)):
                    t1.append(
                        json.dumps(
                            {
                                "build": b,
                                "corpus": "text" if cell == "text_1t" else "wikidata-x1",
                                "cell": cell,
                                "arm": arm,
                                "round": rd,
                                "order_pos": 0,
                                "out_bytes": 1000000,
                                "wall_s": 0.050 * f,
                                "cpu_s": 0.050 * f,
                                "rss_kb": 20000,
                            }
                        )
                    )
    return pf, br, t1


def write_synth_perf(fake: Path, *, cyc_ratio: float = 0.965, ins_ratio: float = 0.970, pct: float = 100.0) -> None:
    pdir = fake / "perf_stat"
    pdir.mkdir(exist_ok=True)
    for b in ("default", "jcc32"):
        (pdir / f"{b}__10t_par_fused__pf_wk.csv").write_text(
            f"1000000000,,cycles,1000000,100.00\n"
            f"2000000000,,instructions,1000000,100.00\n"
            f"100000000,,branches,1000000,100.00\n"
            f"1000000,,branch-misses,1000000,100.00\n"
            f"500000,,LLC-load-misses,1000000,100.00\n"
        )
        (pdir / f"{b}__10t_par_fused__pf_wk_atlas.csv").write_text(
            f"{int(1000000000 * cyc_ratio)},,cycles,1000000,{pct:.2f}\n"
            f"{int(2000000000 * ins_ratio)},,instructions,1000000,{pct:.2f}\n"
            f"96000000,,branches,1000000,{pct:.2f}\n"
            f"990000,,branch-misses,1000000,{pct:.2f}\n"
            f"500000,,LLC-load-misses,1000000,{pct:.2f}\n"
        )


def make_synth_dir(
    td_path: Path,
    label: str,
    mult_def: float = 0.965,
    mult_jcc: float = 0.966,
    breadth_mult: float = 1.000,
    *,
    with_exactness: bool = True,
    with_asm: bool = True,
    with_perf: bool = True,
    cyc_ratio: float = 0.965,
    ins_ratio: float = 0.970,
    pct: float = 100.0,
) -> Path:
    fake = td_path / f"score-{label}"
    fake.mkdir()
    pf, br, t1 = synth_rows(mult_def, mult_jcc, breadth_mult)
    (fake / "ab_par_fused.jsonl").write_text("\n".join(pf) + "\n")
    (fake / "ab_breadth.jsonl").write_text("\n".join(br) + "\n")
    (fake / "ab_1t.jsonl").write_text("\n".join(t1) + "\n")
    if with_exactness:
        (fake / "exactness.txt").write_text("OK dummy\nOK malformed:default:foo.bz2 rc=1\n")
    if with_asm:
        (fake / "asm_check.txt").write_text("OK default:pf_wk front_avx2_u8 matches %ymm\n")
    if with_perf:
        write_synth_perf(fake, cyc_ratio=cyc_ratio, ins_ratio=ins_ratio, pct=pct)
    return fake


def main() -> None:
    run_sh = HERE / "run.sh"
    run(["bash", "-n", str(run_sh)])
    src = run_sh.read_text()
    for token in (
        "exec 3>&1 4>&2",
        "exec 1>&3 2>&4",
        "bash bench/bundle.sh",
        "--locked",
        "git status --porcelain --untracked-files=no",
        "target/atlas-stack-i9",
        "asm_check.py",
        "MALFORMED_DIR",
        "# BEGIN_REF_BUILD",
        "# END_REF_BUILD",
    ):
        assert token in src, f"run.sh missing required token: {token}"
    ref_block = src.split("# BEGIN_REF_BUILD\n", 1)[1].split("# END_REF_BUILD", 1)[0]
    assert "| tee" not in ref_block, "run.sh ref-building block must not pipe into tee (subshell drops REF_B_SHA/REF_B_BYTES)"

    pred = json.loads((HERE / "prediction.json").read_text())
    for key in ("parents", "non_open_behaviour", "arms", "predictions", "counter_predictions", "decision_rule"):
        assert key in pred, f"prediction.json missing {key}"
    assert "pf_wk" in pred["parents"] and "pf_base" in pred["parents"]
    assert "pf_wk_atlas_vs_pf_wk" in pred["counter_predictions"]

    status_before = git_status()

    # Smoke-build, asm_check, and exactness check with worker_stack_bench.
    assert HARNESS.is_file(), f"missing harness: {HARNESS}"
    with tempfile.TemporaryDirectory(prefix="validate-atlas-stack-") as td:
        td_path = Path(td)
        wt = td_path / "wt"
        shutil.copytree(
            ROOT,
            wt,
            ignore=shutil.ignore_patterns(
                "target", "target-*", ".git", "corpora", "windows", "__pycache__"
            ),
        )
        shutil.copy2(HARNESS, wt / "examples/worker_stack_bench.rs")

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

        td_target = ROOT / "target/validate-atlas-stack"
        env = dict(os.environ, CARGO_TARGET_DIR=str(td_target))
        saved_bins: dict[str, Path] = {}
        for arm, feats in (
            ("pf_wk", "par-fused,worker-kernel-stack"),
            ("pf_base_atlas", "par-fused,atlas-stack"),
            ("pf_wk_atlas", "par-fused,worker-kernel-stack,atlas-stack"),
        ):
            run(
                [
                    "cargo",
                    "build",
                    "--release",
                    "--locked",
                    "--features",
                    feats,
                    "--example",
                    "worker_stack_bench",
                ],
                cwd=wt,
                env=env,
            )
            exe = td_target / "release/examples/worker_stack_bench"
            saved = td_path / f"bin-{arm}"
            shutil.copy2(exe, saved)
            saved_bins[arm] = saved
            run([sys.executable, str(HERE / "asm_check.py"), str(saved), arm, "default"])
            for mode, thr in (("10t_par_fused", "4"), ("10t_par_fused_inmem", "4"), ("1t_oneshot", "1")):
                out = run(
                    [
                        str(saved),
                        "--mode",
                        mode,
                        "--threads",
                        thr,
                        "--file",
                        str(bz2_path),
                        "--verify-sha",
                        "--expect-bytes",
                        str(len(raw_bytes)),
                        "--expect-sha",
                        ref_sha,
                    ],
                    cwd=wt,
                    env=env,
                )
                rec = json.loads(out)
                assert rec["sha256"] == ref_sha

        # Execute the exact verbatim ref-building block from run.sh so any subshell/unbound-array bug fails CI.
        ref_b = td_path / "ref_test_b"
        ref_gen = td_path / "ref_test_gen"
        ref_o = td_path / "ref_test_o"
        (ref_b / "bins").mkdir(parents=True)
        ref_gen.mkdir(parents=True)
        ref_o.mkdir(parents=True)
        shutil.copy2(saved_bins["pf_wk"], ref_b / "bins/asb-default-pf_base")
        for c in ("text", "runs", "pattern", "records", "random"):
            shutil.copy2(bz2_path, ref_gen / f"{c}.bz2")
        ref_script = (
            "set -euo pipefail\n"
            f'B="{ref_b}"\n'
            f'O="{ref_o}"\n'
            f'GEN_DIR="{ref_gen}"\n'
            "THREADS=4\n"
            "BREADTH_CORPORA=(text runs pattern records random)\n"
            f'REF_X4_SHA="{ref_sha}"\n'
            f'REF_X1_SHA="{ref_sha}"\n'
            "declare -A REF_B_SHA REF_B_BYTES\n"
            f"{ref_block}"
            'for c in "${BREADTH_CORPORA[@]}"; do\n'
            '  printf "REF_CHECK %s %s %s\\n" "$c" "${REF_B_BYTES[$c]}" "${REF_B_SHA[$c]}"\n'
            "done\n"
            'printf "REF_CHECK_TEXT %s %s\\n" "${REF_B_BYTES[text]}" "${REF_B_SHA[text]}"\n'
        )
        ref_out = run(["bash", "-c", ref_script], cwd=wt, env=env)
        for c in ("text", "runs", "pattern", "records", "random"):
            want_line = f"REF_CHECK {c} {len(raw_bytes)} {ref_sha}"
            assert want_line in ref_out, f"missing {want_line!r} in ref-build stdout:\n{ref_out}"
        want_text = f"REF_CHECK_TEXT {len(raw_bytes)} {ref_sha}"
        assert want_text in ref_out, f"missing {want_text!r} in ref-build stdout:\n{ref_out}"
        decoded_ref = (ref_o / "decoded-ref.sha256").read_text().splitlines()
        assert len(decoded_ref) == 7, f"expected 7 lines in decoded-ref.sha256, got {decoded_ref!r}"
        for want_tag in ("decoded-wikidata-x4", "decoded-wikidata-x1", "decoded-text", "decoded-runs", "decoded-pattern", "decoded-records", "decoded-random"):
            assert any(ln == f"{ref_sha}  {want_tag}" for ln in decoded_ref), f"missing {want_tag} in {decoded_ref!r}"
        print("OK ref-building path: all 5 breadth REF_B_SHA/REF_B_BYTES bound in parent shell")

        # Live malformed-input parity check (pf_wk vs pf_wk_atlas) excluding variable panic TIDs.
        mal_dir = ROOT / "research/composition-probes/fused-adaptive-open-stack/data/malformed"
        mal_files = sorted(mal_dir.glob("*.bz2"))
        assert mal_files, f"no malformed files in {mal_dir}"
        for mf in mal_files:
            for mode, thr in (("10t_par_fused", "4"), ("1t_oneshot", "1")):
                sigs = []
                for arm in ("pf_wk", "pf_wk_atlas"):
                    pm = subprocess.run(
                        [str(saved_bins[arm]), "--mode", mode, "--threads", thr, "--file", str(mf), "--verify-sha"],
                        capture_output=True, text=True,
                    )
                    combined = pm.stdout + "\n" + pm.stderr
                    if pm.returncode == 0:
                        d = json.loads(pm.stdout.splitlines()[-1])
                        sigs.append((0, f"OK:{d.get('out_bytes')}:{d.get('sha256')}"))
                    else:
                        line = next((ln.strip() for ln in combined.splitlines() if "failed:" in ln), f"ERR_RC:{pm.returncode}")
                        sigs.append((pm.returncode, line))
                assert sigs[0] == sigs[1], f"malformed mismatch {mf.name} {mode}: {sigs[0]} vs {sigs[1]}"
        print(f"OK malformed parity: {len(mal_files)} files (10t_par_fused & 1t_oneshot)")

        # Unit-test score.py on synthetic KEEP, UNEXPLAINED, HOLD, and STOP cases.
        cases = [
            ("keep", dict(mult_def=0.965, mult_jcc=0.966), "pf_wk_atlas: KEEP"),
            ("unexp_noperf", dict(with_perf=False), "pf_wk_atlas: UNEXPLAINED"),
            ("unexp_flat", dict(cyc_ratio=1.001, ins_ratio=1.001), "pf_wk_atlas: UNEXPLAINED"),
            ("unexp_mux", dict(pct=80.0), "pf_wk_atlas: UNEXPLAINED"),
            ("hold", dict(mult_def=0.965, mult_jcc=0.995), "pf_wk_atlas: HOLD"),
            ("stop_reg", dict(breadth_mult=1.050), "pf_wk_atlas: STOP"),
            ("stop_nowin", dict(mult_def=1.010, mult_jcc=1.020), "pf_wk_atlas: STOP"),
            ("stop_noex", dict(with_exactness=False), "pf_wk_atlas: STOP"),
            ("stop_noasm", dict(with_asm=False), "pf_wk_atlas: STOP"),
        ]
        for label, kw, want in cases:
            fake = make_synth_dir(td_path, label, **kw)
            run([sys.executable, str(HERE / "score.py"), str(fake), "--prediction", str(HERE / "prediction.json")])
            outcome = (fake / "outcome.txt").read_text()
            assert want in outcome, f"{label}: got {outcome!r}, expected {want!r}"
        # Incomplete cell (< min_rounds) -> STOP
        d_inc = make_synth_dir(td_path, "stop_inc")
        kept = [
            ln for ln in (d_inc / "ab_breadth.jsonl").read_text().splitlines()
            if not (json.loads(ln)["build"] == "jcc32" and json.loads(ln)["cell"] == "breadth_runs" and json.loads(ln)["round"] > 1)
        ]
        (d_inc / "ab_breadth.jsonl").write_text("\n".join(kept) + "\n")
        run([sys.executable, str(HERE / "score.py"), str(d_inc), "--prediction", str(HERE / "prediction.json")])
        assert "pf_wk_atlas: STOP" in (d_inc / "outcome.txt").read_text()

    status_after = git_status()
    assert status_before == status_after, f"validate.py mutated git status!\nbefore:\n{status_before}\nafter:\n{status_after}"
    print("validate-bench-atlas-stack-i9: ALL PASS")


if __name__ == "__main__":
    main()
