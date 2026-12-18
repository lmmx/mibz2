"""Compile isolated release and audit executables for #3481 controlled follow-up.
Zero edits to root src/, Cargo.toml, or Cargo.lock."""
import argparse
from hashlib import sha256
import importlib.util
import os
from pathlib import Path
import shutil
import subprocess as sp

HERE = Path(__file__).resolve().parent
PLACEMENT = HERE.parent / "placement"
ROOT = HERE.parents[3]
PIN = "36f630fede3cc69cb7c5995becd1f69a59a372b8"
OUT = ROOT / "target" / "interval-followup"
DATA = ROOT / "target" / "interval-placement" / "data"
ARMS = ("S", "B", "F", "Q", "Q2", "Q3")
DS_PROBE = ROOT / "research" / "composition-probes" / "direct-spell-fused-clmul-settlement"


def module(path):
    spec = importlib.util.spec_from_file_location(path.stem, path)
    obj = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(obj)
    return obj


prior = module(HERE.parent / "build.py")
b3 = module(HERE.parents[1] / "cross-stage-whole-output-survival/stage.py")


def change(p, old, new):
    p.write_text(prior.replace_once(p.read_text(), old, new, str(p)))


def suffix(path, content):
    with path.open("a") as f:
        f.write("\n" + content + "\n")


def stage(arm, observe=False, with_tests=False):
    assert arm in ARMS
    tag = arm + ("-audit" if observe else "") + ("-test" if with_tests else "")
    dst = OUT / tag
    if dst.is_symlink():
        raise ValueError(dst)
    prior.copy_base_crate(dst)
    src = dst / "src"

    if arm == "B":
        b3.patch_c_and_e(src, with_c=False, with_e=True)
    elif arm == "F":
        sp.run(
            ["git", "apply", str(DS_PROBE / "candidate.patch")],
            cwd=dst,
            check=True,
            env={
                "PATH": os.environ["PATH"],
                "GIT_CEILING_DIRECTORIES": str(dst.parent),
            },
        )
        shutil.copy2(DS_PROBE / "tests.rs", src / "open/direct_spell_tests.rs")
    elif arm == "Q":
        prior.apply_overlay(dst)
        shutil.copy2(ROOT / "src/lib.rs", src / "lib.rs")
        module(PLACEMENT / "lower.py").apply(src, "Q", change, suffix)
        if observe:
            # Count every construct_capped call in unchanged Q to expose double constructions on guards.
            change(
                src / "open.rs",
                "    fn construct_capped<const INDUCE: bool, const QUEUE: bool>(",
                """    fn construct_capped<const INDUCE: bool, const QUEUE: bool>(
        &mut self,
        records: &[u16],
        injective: bool,
        n: u32,
        p: u32,
        limit: u32,
        cap: Cap,
        out: &mut Vec<u8>,
    ) -> Option<(Counts, u32, u32)> {
        #[cfg(placement_audit)]
        crate::placement_probe::OPEN_CONSTRUCTS.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        self.construct_capped_inner::<INDUCE, QUEUE>(records, injective, n, p, limit, cap, out)
    }
    fn construct_capped_inner<const INDUCE: bool, const QUEUE: bool>(""",
            )
    elif arm in ("Q2", "Q3"):
        prior.apply_overlay(dst)
        shutil.copy2(ROOT / "src/lib.rs", src / "lib.rs")
        module(HERE / "lower.py").apply(src, arm, change, suffix)

    if observe:
        # Join-ledger instrumentation on contiguous.rs (compatible with S/B/F/Q/Q2/Q3).
        alloc_mod = module(PLACEMENT / "allocation.py")
        alloc_arm = "Q" if arm in ("Q", "Q2", "Q3") else arm
        alloc_mod.apply(src, alloc_arm, change, suffix)

    end = "    Some((dst, shape.workers))"
    change(
        src / "placed/contiguous/budget.rs",
        end,
        """    #[cfg(placement_probe)]
    {
        use crate::placement_probe::{WORKERS, BUDGET};
        WORKERS.store(shape.workers, std::sync::atomic::Ordering::Relaxed);
        BUDGET.store(shape.capacity, std::sync::atomic::Ordering::Relaxed);
    }
"""
        + end,
    )
    if not with_tests:
        suffix(src / "lib.rs", '#[cfg(placement_probe)]\ninclude!("driver_followup.rs");')
        shutil.copy2(HERE / "driver.rs", src / "driver_followup.rs")
    else:
        # Copy integration tests for cargo test verification
        shutil.copytree(ROOT / "tests", dst / "tests")
    return dst


def compile_arm(arm, observe=False, quick=False):
    dst = stage(arm, observe=observe, with_tests=False)
    exe = OUT / (arm + ("-audit" if observe else "") + ("-dev" if quick else "") + ".exe")
    cmd = [
        "rustc",
        "--edition=2021",
        "--crate-name",
        "mibz2",
        "--cfg",
        'feature="out-scratch-flat"',
        "--cfg",
        "placement_probe",
        "-Adead_code",
        "-Aunused_imports",
        "-Aunused_variables",
    ]
    if arm == "F":
        cmd += ["--cfg", "arm_fused_3491"]
    if arm in ("Q", "Q2", "Q3"):
        cmd += ["--cfg", "arm_ew_full"]
    if arm == "Q2":
        cmd += ["--cfg", "q2_local"]
    if arm == "Q3":
        cmd += ["--cfg", "q3_early"]
    if observe:
        cmd += ["--cfg", "placement_audit"]
    if quick:
        cmd += ["-Copt-level=2", "-Cdebug-assertions=yes"]
    else:
        cmd += [
            "-Copt-level=3",
            "-Clto=fat",
            "-Ccodegen-units=1",
            "-Cdebuginfo=line-tables-only",
        ]
    cmd += ["src/lib.rs", "-o", str(exe)]
    sp.run(cmd, cwd=dst, check=True, env={**os.environ, "CARGO_PKG_VERSION": "0.5.31"})
    h = sha256(exe.read_bytes()).hexdigest()
    print(f"{exe.name} {h}", flush=True)
    return exe, h


def main():
    p = argparse.ArgumentParser()
    p.add_argument("--quick", action="store_true")
    p.add_argument("--audit", action="store_true")
    p.add_argument("--stage-test", action="store_true")
    p.add_argument("arms", nargs="+", choices=ARMS)
    args = p.parse_args()
    sp.run(
        ["git", "diff", "--exit-code", PIN, "--", "src", "Cargo.toml", "Cargo.lock"],
        cwd=ROOT,
        check=True,
    )
    assert "rustc 1.99.1" in sp.check_output(["rustc", "--version"], text=True)
    for a in args.arms:
        if args.stage_test:
            dst = stage(a, observe=False, with_tests=True)
            print(f"staged-test {a} {dst}", flush=True)
        else:
            compile_arm(a, observe=args.audit, quick=args.quick)


if __name__ == "__main__":
    main()
