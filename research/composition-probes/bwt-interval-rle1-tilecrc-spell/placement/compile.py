"""Compile isolated release executables, leaving all root decoder sources untouched."""
import argparse
from hashlib import sha256
import importlib.util
import os
from pathlib import Path
import shutil
import subprocess as sp

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[3]
PIN = "36f630fede3cc69cb7c5995becd1f69a59a372b8"
OUT = ROOT / "target" / "interval-placement"
STAGE = OUT / "bounded"
ARMS = ("S", "B", "E", "Q", "T")


def module(path):
    spec = importlib.util.spec_from_file_location(path.stem, path)
    obj = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(obj)
    return obj


# Import the pinned overlays as transformations of an otherwise identical tree.
prior = module(HERE.parent / "build.py")
b3 = module(HERE.parents[1] / "cross-stage-whole-output-survival/stage.py")


def change(p, old, new):
    p.write_text(prior.replace_once(p.read_text(), old, new, str(p)))


def suffix(path, content):
    with path.open("a") as f:
        f.write("\n" + content + "\n")


def stage(arm, observe=False):
    assert arm in ARMS
    # The release controls were frozen before the queue refinement.
    # Keep their original build directories and their executable hashes.
    root = OUT if arm in ("S", "B") and not observe else STAGE
    dst = root / (arm + ("-audit" if observe else ""))
    if dst.is_symlink():
        raise ValueError(dst)
    prior.copy_base_crate(dst)
    src = dst / "src"
    if arm == "B":
        b3.patch_c_and_e(src, with_c=False, with_e=True)
    if arm in ("E", "Q", "T"):
        prior.apply_overlay(dst)
        # Keep #3481's band/word instrumentation. Do not patch the public
        # reader or its fallback to run an experimental TLS-based decoder.
        shutil.copy2(ROOT / "src/lib.rs", src / "lib.rs")
        module(HERE / "lower.py").apply(src, arm, change, suffix)
    if observe:
        module(HERE / "allocation.py").apply(src, arm, change, suffix)
    # A single witness on successful return, outside all block loops.
    end = "    Some((dst, shape.workers))"
    change(src / "placed/contiguous/budget.rs", end,
           """    #[cfg(placement_probe)]
    {
        use crate::placement_probe::{WORKERS, BUDGET};
        WORKERS.store(shape.workers, std::sync::atomic::Ordering::Relaxed);
        BUDGET.store(shape.capacity, std::sync::atomic::Ordering::Relaxed);
    }
""" + end)
    suffix(src / "lib.rs", '#[cfg(placement_probe)]\ninclude!("driver_placement.rs");')
    shutil.copy2(HERE / "driver.rs", src / "driver_placement.rs")
    return dst


def compile_arm(arm, observe, quick):
    dst = stage(arm, observe)
    exe = dst.parent / (arm + ("-audit" if observe else "") + ("-dev" if quick else "") + ".exe")
    cmd = ["rustc", "--edition=2021", "--crate-name", "mibz2", "--cfg", 'feature="out-scratch-flat"',
           "--cfg", "placement_probe", "-Adead_code", "-Aunused_imports", "-Aunused_variables"]
    if arm in ("E", "Q", "T"):
        cmd += ["--cfg", "arm_ew_full"]
    if arm == "T":
        cmd += ["--cfg", "tile_buffer"]
    if arm == "E":
        cmd += ["--cfg", "materialize"]
    if observe:
        cmd += ["--cfg", "placement_audit"]
    if quick:
        cmd += ["-Copt-level=2", "-Cdebug-assertions=yes"]
    else:
        cmd += ["-Copt-level=3", "-Clto=fat", "-Ccodegen-units=1", "-Cdebuginfo=line-tables-only"]
    cmd += ["src/lib.rs", "-o", str(exe)]
    sp.run(cmd, cwd=dst, check=True, env={**os.environ, "CARGO_PKG_VERSION": "0.5.31"})
    print(exe.name, sha256(exe.read_bytes()).hexdigest(), flush=True)


if __name__ == "__main__":
    p = argparse.ArgumentParser()
    p.add_argument("--quick", action="store_true")
    p.add_argument("--audit", action="store_true")
    p.add_argument("arms", nargs="+", choices=ARMS)
    args = p.parse_args()
    sp.run(["git", "diff", "--exit-code", PIN, "--", "src", "Cargo.toml", "Cargo.lock"], cwd=ROOT, check=True)
    assert "rustc 1.99.1" in sp.check_output(["rustc", "--version"], text=True)
    for a in args.arms:
        compile_arm(a, args.audit, args.quick)
