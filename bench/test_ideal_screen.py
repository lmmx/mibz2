#!/usr/bin/env python3
"""Unit and shallow-clone tests for `bench/ideal_screen.py` and `.just/bench.just`'s `bench-ideal-screen`."""

from __future__ import annotations

import bz2
import hashlib
import json
import os
import shutil
import stat
import subprocess
import sys
import tarfile
import tempfile
import unittest
from pathlib import Path

BENCH_DIR = Path(__file__).resolve().parent
ROOT = BENCH_DIR.parent
if str(BENCH_DIR) not in sys.path:
    sys.path.insert(0, str(BENCH_DIR))

import ideal_screen as mod  # noqa: E402


FAKE_LSCPU_I9 = """\
Architecture:          x86_64
Model name:            Intel(R) Core(TM) i9-10900K CPU @ 3.70GHz
CPU(s):                20
"""

FAKE_LSCPU_E_I9 = (
    "CPU NODE SOCKET CORE L1d:L1i:L2:L3 ONLINE\n"
    + "\n".join(
        f"{cpu:3d}    0      0 {core:4d} 0:0:0:0       yes"
        for core in range(10)
        for cpu in (core, core + 10)
    )
    + "\n"
)

FAKE_LSCPU_VM = """\
Architecture:          x86_64
Model name:            Intel(R) Xeon(R) CPU E5-2699 v3 @ 2.30GHz
CPU(s):                4
"""

FAKE_LSCPU_E_VM = (
    "CPU NODE SOCKET CORE L1d:L1i:L2:L3 ONLINE\n"
    "  0    0      0    0 0:0:0:0       yes\n"
    "  1    0      0    1 1:1:1:0       yes\n"
    "  2    0      0    2 2:2:2:0       yes\n"
    "  3    0      0    3 3:3:3:0       yes\n"
)


def _git(cwd: Path, *args: str) -> str:
    env = {
        **os.environ,
        "GIT_AUTHOR_NAME": "Test",
        "GIT_AUTHOR_EMAIL": "test@example.com",
        "GIT_COMMITTER_NAME": "Test",
        "GIT_COMMITTER_EMAIL": "test@example.com",
    }
    return subprocess.check_output(["git", *args], cwd=cwd, env=env, text=True).strip()


def _write_fake_child_binaries(
    bin_dir: Path, *, expected_sha: str, out_bytes: int, fail_arm: str | None = None
) -> tuple[Path, Path]:
    """Create tiny distinct fake `ideal-screen` and `ideal-screen-real-control` scripts."""
    screen = bin_dir / "fake-ideal-screen"
    real = bin_dir / "fake-real-control"

    screen_src = f"""#!/usr/bin/env python3
import json, sys
corpus, threads, arm, expected = sys.argv[1], int(sys.argv[2]), sys.argv[3], sys.argv[4]
if {fail_arm!r} and arm == {fail_arm!r}:
    sys.stderr.write("injected failure\\n")
    sys.exit(2)
blocks = 5
admitted, refused, w_lanes, w_fb = 3, 2, 3, 0
is_c = "C" in arm
smr = [[0, blocks] if p in arm else [blocks, 0] for p in "SMR"]
row = {{
    "arm": arm,
    "termination": "success",
    "wall": 0.010 if not is_c else 0.008,
    "out": {out_bytes},
    "hash": {expected_sha!r},
    "blocks": blocks,
    "threads": threads,
    "window": 32,
    "lazy": True,
    "service": False,
    "pipelined": False,
    "real_replay_smr": smr,
    "copied_bytes": 0 if "D" in arm else {out_bytes},
    "discarded_bytes": {out_bytes} if "D" in arm else 0,
    "lock_acquires_scm": [0, 0, 0],
    "frozen_lock_free_scm": [True, True, True],
    "store_bytes_scmr": [1000, 2000, 3000, 4000],
    "store_distinct_scmr": [3, 3, 3, 3],
    "c_record": {{
        "admitted": admitted,
        "refused": refused,
        "walk_lanes": w_lanes,
        "walk_fallback": w_fb,
    }},
    "c_timed": {{
        "constructed": 0 if is_c else admitted + refused,
        "replayed": admitted if is_c else 0,
        "refused_replayed": refused if is_c else 0,
        "construct_admitted": 0 if is_c else admitted,
        "construct_refused": 0 if is_c else refused,
        "construct_admitted_ns": 0 if is_c else 5000000,
        "construct_refused_ns": 0 if is_c else 100000,
        "walk_lanes": 0 if is_c else w_lanes,
        "walk_fallback": 0 if is_c else w_fb,
        "walk_ns": 0 if is_c else 3000000,
        "walk_lanes_ns": 0 if is_c else 3000000,
        "walk_fallback_ns": 0,
        "replay_lanes": w_lanes if is_c else 0,
        "replay_fallback": w_fb if is_c else 0,
        "replay_edge_copy_ns": 50000 if is_c else 0,
        "replay_edge_copy_bytes": 4096 if is_c else 0,
        "replay_walk_ns": 3000000 if is_c else 0,
    }},
}}
print(json.dumps(row))
"""
    real_src = f"""#!/usr/bin/env python3
import json, sys
corpus, threads, expected = sys.argv[1], int(sys.argv[2]), sys.argv[3]
row = {{
    "arm": "real-default",
    "termination": "success",
    "wall": 0.010,
    "out": {out_bytes},
    "copied_bytes": {out_bytes},
    "hash": {expected_sha!r},
    "threads": threads,
    "window": 32,
    "lazy": True,
    "service": False,
    "pipelined": False,
}}
print(json.dumps(row))
"""
    screen.write_text(screen_src, encoding="utf-8")
    real.write_text(real_src, encoding="utf-8")
    screen.chmod(screen.stat().st_mode | stat.S_IXUSR)
    real.chmod(real.stat().st_mode | stat.S_IXUSR)
    return screen, real


class TestIdealScreenRecipe(unittest.TestCase):
    def test_baseline_env_check(self) -> None:
        mod.check_baseline_env({"PATH": "/usr/bin"})
        for var in mod.BASELINE_FORBIDDEN_ENV_VARS:
            with self.assertRaises(mod.InvalidRun):
                mod.check_baseline_env({var: "-C target-cpu=native"})

    def test_host_check_enforces_i9_and_perf(self) -> None:
        with tempfile.TemporaryDirectory() as td:
            out = Path(td)
            info = mod.check_host(
                out,
                require_i9=True,
                require_perf=True,
                lscpu_txt=FAKE_LSCPU_I9,
                lscpu_e_txt=FAKE_LSCPU_E_I9,
                allowed_cpus=set(range(20)),
                perf_path="/usr/bin/perf",
            )
            self.assertEqual(info["n_cores"], 10)
            self.assertEqual(info["n_cpus"], 20)
            self.assertTrue((out / "lscpu.txt").is_file())
            self.assertTrue((out / "host.json").is_file())

            with self.assertRaises(mod.InvalidRun):
                mod.check_host(
                    out,
                    require_i9=True,
                    require_perf=False,
                    lscpu_txt=FAKE_LSCPU_VM,
                    lscpu_e_txt=FAKE_LSCPU_E_VM,
                    allowed_cpus=set(range(4)),
                    perf_path="/usr/bin/perf",
                )

            with self.assertRaises(mod.InvalidRun):
                mod.check_host(
                    out,
                    require_i9=True,
                    require_perf=False,
                    lscpu_txt=FAKE_LSCPU_I9,
                    lscpu_e_txt=FAKE_LSCPU_E_I9,
                    allowed_cpus=set(range(10)),
                    perf_path="/usr/bin/perf",
                )

            with self.assertRaises(mod.InvalidRun):
                mod.check_host(
                    out,
                    require_i9=True,
                    require_perf=True,
                    lscpu_txt=FAKE_LSCPU_I9,
                    lscpu_e_txt=FAKE_LSCPU_E_I9,
                    allowed_cpus=set(range(20)),
                    perf_path="",
                )

    def test_format_outcome_variants(self) -> None:
        self.assertEqual(
            mod.format_outcome(
                {
                    "verdict": "VALID",
                    "receipt_eligible": True,
                    "oracle_checks": "pass",
                    "paired_controls": "pass",
                    "cache_controls": "pass",
                }
            ),
            "VALID (receipt_eligible=true; oracle=pass, paired=pass, cache=pass)",
        )
        self.assertEqual(
            mod.format_outcome(
                {
                    "verdict": "VALID",
                    "receipt_eligible": False,
                    "oracle_checks": "pass",
                    "paired_controls": "review-required",
                    "cache_controls": "pass",
                }
            ),
            "VALID (receipt_eligible=false; oracle=pass, paired=review-required, cache=pass)",
        )
        self.assertEqual(
            mod.format_outcome({"verdict": "VOID", "void_reasons": ["r1", "r2"]}),
            "VOID: r1; r2",
        )
        self.assertEqual(
            mod.format_outcome({"verdict": "VALID"}, smoke=True),
            "SMOKE (VALID; not the registered run)",
        )

    def test_recipe_present_in_justfile(self) -> None:
        text = (ROOT / ".just/bench.just").read_text(encoding="utf-8")
        self.assertIn("bench-ideal-screen:", text)
        self.assertIn('python3 bench/ideal_screen.py run "$out"', text)
        self.assertIn('bash bench/bundle.sh "$out"', text)
        self.assertIn('exec > >(tee -a "$out/console.log") 2>&1', text)

    def test_materialize_wikidata_x4_shallow_bench_data_fallback(self) -> None:
        """Private shallow bench-data fetch works on a `--depth 1` checkout without mutating it."""
        with tempfile.TemporaryDirectory() as td:
            base = Path(td)
            origin = base / "origin.git"
            _git(base, "init", "-q", "--bare", "-b", "master", str(origin))

            seed = base / "seed"
            _git(base, "clone", "-q", str(origin), str(seed))
            (seed / "bench").mkdir()
            payload = bz2.compress(b"hello wikidata window\n" * 50)
            win_sha = hashlib.sha256(payload).hexdigest()
            spec = {
                "windows_dir": "windows/test",
                "corpus_sha256": win_sha,
                "windows": [
                    {
                        "name": "w00",
                        "sha256": win_sha,
                        "blocks": 1,
                        "stream_bytes": len(payload),
                        "decoded_bytes": len(b"hello wikidata window\n" * 50),
                    }
                ],
            }
            (seed / "bench/wikidata.json").write_text(json.dumps(spec) + "\n", encoding="utf-8")
            _git(seed, "add", "-A")
            _git(seed, "commit", "-q", "-m", "master spec")
            _git(seed, "push", "-q", "origin", "HEAD:master")

            _git(seed, "checkout", "-q", "--orphan", "bench-data")
            _git(seed, "rm", "-rfq", ".")
            (seed / "windows/test").mkdir(parents=True)
            (seed / "windows/test/w00.bin").write_bytes(payload)
            _git(seed, "add", "-A")
            _git(seed, "commit", "-q", "-m", "bench-data window")
            _git(seed, "push", "-q", "origin", "HEAD:bench-data")

            shallow = base / "shallow"
            _git(
                base,
                "clone",
                "-q",
                "--depth",
                "1",
                "--branch",
                "master",
                f"file://{origin}",
                str(shallow),
            )
            self.assertEqual(_git(shallow, "rev-parse", "--is-shallow-repository"), "true")

            fake_win = base / "fake-windows"
            fake_win.write_text(
                "#!/usr/bin/env python3\n"
                "import pathlib, shutil, sys\n"
                "out_dir = pathlib.Path(sys.argv[1])\n"
                "for src in sys.argv[2:]:\n"
                "    p = pathlib.Path(src)\n"
                "    shutil.copyfile(p, out_dir / f'{p.stem}.blocks.bz2')\n",
                encoding="utf-8",
            )
            fake_win.chmod(fake_win.stat().st_mode | stat.S_IXUSR)

            work_tmp = base / "tmp"
            work_tmp.mkdir()
            old_xdg = os.environ.get("XDG_CACHE_HOME")
            os.environ["XDG_CACHE_HOME"] = str(base / "empty-cache")
            try:
                x4 = mod.materialize_wikidata_x4(
                    work_tmp, root=shallow, windows_exe=fake_win, verify_x4_sha=False
                )
            finally:
                if old_xdg is None:
                    os.environ.pop("XDG_CACHE_HOME", None)
                else:
                    os.environ["XDG_CACHE_HOME"] = old_xdg

            self.assertEqual(x4.read_bytes(), payload * 4)
            # Shallow checkout stays clean and never acquires a remote-tracking bench-data ref.
            self.assertEqual(_git(shallow, "status", "--porcelain"), "")
            self.assertEqual(_git(shallow, "branch", "-r"), "origin/master")

    def test_shallow_clone_end_to_end_and_void_outcome_bundling(self) -> None:
        """Smoke run in a real `--depth 1` clone writes valid artifacts, clean status, and small bundle;
        a failed arm still scores VOID into outcome.txt instead of leaving it empty for INCOMPLETE."""
        with tempfile.TemporaryDirectory() as td:
            base = Path(td)
            shallow = base / "shallow"
            _git(base, "clone", "-q", "--depth", "1", f"file://{ROOT}", str(shallow))
            self.assertEqual(_git(shallow, "rev-parse", "--is-shallow-repository"), "true")

            chk = mod.check_checkout(
                shallow,
                require_clean=True,
                expected_fingerprint=mod.EXPECTED_PERFORMANCE_FINGERPRINT,
            )
            self.assertFalse(chk["dirty"])
            self.assertTrue(chk["shallow"])
            self.assertEqual(chk["performance_fingerprint"], mod.EXPECTED_PERFORMANCE_FINGERPRINT)

            # Compute exact digest for the deterministic smoke corpus.
            probe_tmp = base / "probe"
            probe_tmp.mkdir()
            smoke_corpus = mod.materialize_smoke_corpus(probe_tmp)
            ref = mod.reference_decompress(smoke_corpus)

            bin_dir = base / "bins"
            bin_dir.mkdir()
            screen_ok, real_ok = _write_fake_child_binaries(
                bin_dir, expected_sha=ref["sha256"], out_bytes=ref["out"]
            )

            out_ok = base / "out-ok"
            res_ok = mod.run(
                out_ok,
                root=shallow,
                smoke=True,
                use_perf=False,
                threads=8,
                rounds=8,
                prebuilt_screen=screen_ok,
                prebuilt_real=real_ok,
            )
            self.assertEqual(res_ok["verdict"], "VALID")
            self.assertEqual(
                (out_ok / "outcome.txt").read_text(encoding="utf-8").strip(),
                "SMOKE (VALID; not the registered run)",
            )
            self.assertEqual(
                (out_ok / "commit.txt").read_text(encoding="utf-8").strip(), chk["head"]
            )
            plan = json.loads((out_ok / "plan.json").read_text(encoding="utf-8"))
            self.assertEqual(plan["factors"], ["S", "C", "M", "R", "D"])
            self.assertEqual(len(plan["arms"]), 17)
            self.assertEqual(plan["git"]["dirty"], False)
            self.assertEqual(
                plan["git"]["performance_fingerprint"], mod.EXPECTED_PERFORMANCE_FINGERPRINT
            )
            self.assertEqual(_git(shallow, "status", "--porcelain"), "")

            # Bundle must succeed, stay tiny (no corpus inside), and include commit.txt + score.json.
            subprocess.run(["bash", "bench/bundle.sh", str(out_ok)], cwd=shallow, check=True)
            tarball = base / "out-ok.tar.gz"
            self.assertTrue(tarball.is_file())
            self.assertLess(tarball.stat().st_size, 1_000_000)
            with tarfile.open(tarball, "r:gz") as tf:
                names = set(tf.getnames())
            self.assertIn("out-ok/commit.txt", names)
            self.assertIn("out-ok/score.json", names)
            self.assertIn("out-ok/outcome.txt", names)
            self.assertFalse(any(n.endswith(".bz2") for n in names))

            # Scored VOID run (child failure on arm 'C') still writes VOID to outcome.txt.
            bin_fail = base / "bins-fail"
            bin_fail.mkdir()
            screen_bad, real_bad = _write_fake_child_binaries(
                bin_fail, expected_sha=ref["sha256"], out_bytes=ref["out"], fail_arm="C"
            )
            out_bad = base / "out-bad"
            res_bad = mod.run(
                out_bad,
                root=shallow,
                smoke=True,
                use_perf=False,
                threads=8,
                rounds=8,
                prebuilt_screen=screen_bad,
                prebuilt_real=real_bad,
            )
            self.assertEqual(res_bad["verdict"], "VOID")
            self.assertIn("SMOKE (VOID;", (out_bad / "outcome.txt").read_text(encoding="utf-8"))
            self.assertTrue((out_bad / "score.json").is_file())


if __name__ == "__main__":
    unittest.main()
