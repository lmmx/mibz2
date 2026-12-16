"""Build an isolated copy of each arm from named git objects, never the worktree decoder."""

import argparse
import fcntl
import hashlib
import importlib.util
import shutil
import subprocess
from pathlib import Path

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[3]
TARGET = ROOT / "target/placement-audit"
STOCK = "36f630fede3cc69cb7c5995becd1f69a59a372b8"
PR3497 = "d8a9c63b2eb412795eef631e38c6a952fe215246"
PR3485 = "c779ca58b06e8719558da6157c65074bbeeeb51a"
EW = "research/composition-probes/interval-rle1-tilecrc-production"
LEGACY = str(HERE.parent.relative_to(ROOT))
SRC = ["src", "Cargo.toml", "Cargo.lock", "rust-toolchain.toml", "README.md"]


def archive(dest, pin, *paths):
    dest.mkdir(exist_ok=True, parents=True)
    raw = subprocess.check_output(["git", "archive", pin, *paths], cwd=ROOT)
    subprocess.run(["tar", "-x", "-C", dest], input=raw, check=True)


def load(path):
    spec = importlib.util.spec_from_file_location(path.stem, path)
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


def change(path, old, new):
    text = path.read_text()
    if text.count(old) != 1:
        raise ValueError(f"{path}: expected one occurrence of {old!r}")
    path.write_text(text.replace(old, new))


def stage(arm, witness=False, tests=False):
    name = arm + ("-witness" if witness else "") + ("-tests" if tests else "")
    dst = TARGET / name
    if arm in ("legacy", "audit"):
        saved = TARGET / "saved"
        archive(saved, STOCK, *SRC, "tests")
        archive(saved, PR3485, LEGACY)
        private = saved / "target" / name
        load(saved / LEGACY / "stage.py").stage(private, False, True)
        shutil.copytree(private, dst, dirs_exist_ok=True)
    else:
        archive(dst, STOCK, *SRC)
    if tests:
        archive(dst, STOCK, "Cargo.toml", "Cargo.lock", "tests", "examples", "benches",
                "research/composition-probes/cycle-tape-emitter-i9/src",
                "research/composition-probes/a6b-aos6fp-ship-i9/corpora/text.bz2")

    src = dst / "src"
    if arm == "audit":
        (src / "open/audit.rs").write_bytes((HERE / "audit.rs").read_bytes())
        with (src / "open.rs").open("a") as f:
            print("pub(crate) mod audit;", file=f)
        with (src / "lib.rs").open("a") as f:
            print("fn main() { open::audit::run() }", file=f)
        return dst

    if arm in ("ew", "ceiling", "early", "late"):
        orig = {p: p.read_bytes() for p in [src / "lib.rs", src / "placed/contiguous.rs"]}
        archive(dst, PR3497, EW)
        probe = dst / EW
        load(probe / "build_probe.py").apply_overlay(dst, arm_mode="ew", probe_dir=probe)
    if arm == "ceiling":
        old = "    // Consumed edges are dead; discard only the temporary dictionary suffix."
        change(src / "open/interval_rle.rs", old, """
    eprintln!("mass {} {} {} {} {} {}", n, final_n, m, (m / 256 + 98) * 512,
        o.lens.len() * 17 + o.spelling.len(), o.rle_meta.hits.len());
""" + old)
    if arm in ("early", "late"):
        for path, data in orig.items():
            path.write_bytes(data)
        load(HERE / "handoff.py").apply(src, arm, change, witness)
    if not tests and arm != "vm":
        # Identical direct admission on a machine outside the i9 cell.
        change(src / "lib.rs", "    parallel::pool_workers_here(threads, Kernels::detect())?;",
               "    if threads == 0 { return None; }")
    if witness or arm == "ceiling":
        change(src / "lib.rs", "if let Some((out, _)) = decode_parallel_direct(data, threads) {",
               'if let Some((out, workers)) = decode_parallel_direct(data, threads) {\n'
               '        eprintln!("placed {} {} {}", threads, workers, out.len());')
    return dst


def build(arm, witness=False, tests=False, stage_only=False):
    dest = stage(arm, witness, tests)
    if stage_only:
        return
    if tests:
        if arm in ("late", "legacy"):
            # Exercise the actual same assertions without another all-library
            # test instantiation. These two binaries never enter measurement.
            src = dest / "src"
            if arm == "late":
                path = src / "open/ticket.rs"
                change(path, "#[cfg(test)]\nmod tests {", "pub(crate) mod tests {")
                cases = ["full_cycle_reuses_pages_and_stays_inside_the_destination",
                         "rejects_split_cycle_and_short_or_impossible_graphs"]
                for case in cases:
                    change(path, f"    #[test]\n    fn {case}()", f"    pub(crate) fn {case}()")
                body = "".join(f"open::ticket::tests::{case}();" for case in cases)
            else:
                (src / "open/audit.rs").write_bytes((HERE / "audit.rs").read_bytes())
                with (src / "open.rs").open("a") as f:
                    print("pub(crate) mod audit;", file=f)
                body = "open::audit::run();"
            with (src / "lib.rs").open("a") as f:
                print(f"\nfn main() {{ {body} }}", file=f)
            subprocess.run(["rustc", "--edition=2021", "-Copt-level=1", "-Ccodegen-units=1",
                            "--cfg", 'feature="out-scratch-flat"', "src/lib.rs", "-o", "focused"],
                           cwd=dest, check=True)
            subprocess.run([dest / "focused"], cwd=dest, check=True)
            print(arm, "focused assertions passed", flush=True)
        else:
            subprocess.run(["cargo", "test", "--release", "--offline", "--locked",
                            "--lib", "--", "--test-threads=1"], cwd=dest, check=True)
        return
    flags = ["rustc", "--edition=2021", "-Copt-level=3", "-Ccodegen-units=1", "-Clto=fat"]
    lib = ['--cfg', 'feature="out-scratch-flat"', "src/lib.rs"]
    if witness:
        # Keep the unscored route witness cheap under shared VM load.
        # As one executable rustc only needs to instantiate the live paths.
        with (dest / "src/lib.rs").open("a") as out:
            print("\nmod witness {", file=out)
            driver = (HERE / "driver.rs").read_text()
            print(driver.replace("mibz2::", "crate::").replace(
                "fn main() {", "pub(crate) fn main() {"), file=out)
            print("}\nfn main() { witness::main() }", file=out)
        extra = ["--cfg", "legacy"] if arm == "legacy" else []
        cmd = ["rustc", "--edition=2021", "-Copt-level=1", "-Ccodegen-units=1"]
        cmd += extra + lib + ["-o", "decode"]
        h = hashlib.sha256(subprocess.check_output(["rustc", "-Vv"]))
        h.update(repr(cmd).encode())
        for p in sorted((dest / "src").rglob("*.rs")):
            h.update(str(p.relative_to(dest)).encode())
            h.update(hashlib.sha256(p.read_bytes()).digest())
        binary = dest / "decode"
        stamp = dest / "witness.sha"
        if stamp.exists() and binary.exists():
            full = h.copy()
            full.update(binary.read_bytes())
            if full.hexdigest() == stamp.read_text():
                return
        subprocess.run(cmd, cwd=dest, check=True)
        h.update(binary.read_bytes())
        stamp.write_text(h.hexdigest())
        return
    if arm == "audit":
        subprocess.run(flags + lib + ["-o", "audit"], cwd=dest, check=True)
        return
    subprocess.run(flags + lib + ["--crate-name=mibz2", "--crate-type=rlib", "-o", "libmibz2.rlib"],
                   cwd=dest, check=True)
    extra = ["--cfg", "legacy"] if arm == "legacy" else []
    subprocess.run(flags + extra + [str(HERE / "driver.rs"), "--extern", "mibz2=libmibz2.rlib",
                                   "-o", "decode"], cwd=dest, check=True)


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    parser.add_argument("arms", nargs="+",
                        choices="vm stock legacy audit ew ceiling early late".split())
    parser.add_argument("--witness", action="store_true")
    parser.add_argument("--stage-only", action="store_true")
    parser.add_argument("--tests", action="store_true")
    args = parser.parse_args()
    TARGET.mkdir(parents=True, exist_ok=True)
    for a in sorted(args.arms, key=lambda name: args.witness and name == "stock"):
        print("building", a, flush=True)
        with (TARGET / (a + ".build.lock")).open("a") as lock:
            fcntl.flock(lock, fcntl.LOCK_EX)
            build(a, args.witness, args.tests, args.stage_only)
