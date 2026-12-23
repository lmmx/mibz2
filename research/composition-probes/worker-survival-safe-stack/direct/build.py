"""Isolated builds. The control uses unmodified shipped sources."""
from geometry import HERE, ROOT, TMP, stage
import argparse
import os
from pathlib import Path
import subprocess as sp
import sys

sys.path.insert(0, str(HERE.parent))
import stage as previous  # noqa: E402


def replace(path, before, after):
    s = path.read_text()
    if s.count(before) != 1:
        raise RuntimeError(f"expected one anchor in {path}: {before[:80]}")
    path.write_text(s.replace(before, after))


def wide(dst):
    tour = dst / "src/open/out_tail_tour.rs"
    replace(tour, "let ok = self.spell_out_u16_v2::<FLAT_LONG>(",
            "let ok = self.spell_out_wide_u16(")
    with tour.open("a") as out:
        out.write((HERE.parent / "wspell_v4.rs").read_text().replace(
            '#[cfg(feature = "arm-wspell")]\n', ''))


def build(arm, mode, audit=False, tests=False, stage_tests=False):
    tests = tests or stage_tests
    label = arm + "-" + mode + ("-audit" if audit else "-tests" if tests else "")
    dst = TMP / label
    stage(dst)
    features = ["out-scratch-flat"]
    if arm in ("B", "C"):
        # Import only I. No entropy, reader or allocator overlays.
        work = TMP / (label + "-induction")
        stage(work)
        previous.apply_overlay(work)
        osf = Path("src/open/endpoint/out_scratch_flat.rs")
        (dst / osf).write_bytes((work / osf).read_bytes())
        replace(dst / "Cargo.toml", "[features]\n", "[features]\narm-ind = []\n")
        features.append("arm-ind")
    if arm == "W":
        wide(dst)
    elif arm != "S":
        from address import edit
        edit(dst, arm, audit)
    if audit:
        if arm in ("S", "W"):
            tour = dst / "src/open/out_tail_tour.rs"
            replace(tour, "        let back_top = n - tape_bytes;",
                    """        let back_top = n - tape_bytes;
        eprintln!("tape {n} {m} {tape_bytes}");""")
            if arm == "W":
                replace(tour, "        w.finish()", """        let codes = w.finish();
        eprintln!("copy {n} {} {}", edges_buf.len(), 4 * codes.div_ceil(2));
        codes""")
            else:
                replace(tour, "        pos\n    }", """        eprintln!("copy {n} {} {}", edges_buf.len(), 4 * pos);
        pos
    }""")
        replace(dst / "src/placed/contiguous/budget.rs", "    Some((dst, shape.workers))",
                '    eprintln!("direct {} {}", shape.workers, len);\n    Some((dst, shape.workers))')
        replace(dst / "src/open.rs",
                "    fn walk(&mut self, n: usize, m: usize, mark: u32, bits: u32, out: &mut Vec<u8>) {",
                """    fn walk(&mut self, n: usize, m: usize, mark: u32, bits: u32, out: &mut Vec<u8>) {
        if n >= 65536 { eprintln!("open {n} {m}"); }""")
    flags = previous.JCC_FLAGS if mode == "jcc32" else []
    if tests:
        if arm == "C":
            with (dst / "src/open/out_tail_tour.rs").open("a") as source:
                source.write((HERE / "project_tests.rs").read_text())
        if stage_tests:
            return
        env = {**os.environ, "RUSTFLAGS": " ".join(flags)}
        sp.run(["cargo", "test", "--offline", "--locked", "--lib",
                "--target-dir", TMP / "test-target", "--features", ",".join(features), "--", "--test-threads=2"], cwd=dst,
               env=env, check=True)
        return
    common = ["rustc", "--edition=2021", "-Copt-level=1" if audit else "-Copt-level=3", "-Ccodegen-units=1",
              "-Cdebuginfo=0", *flags]
    rlib = dst / "libmibz2.rlib"
    cmd = [*common, "--crate-type=rlib", "--crate-name", "mibz2", "src/lib.rs", "-o", rlib]
    for f in features:
        cmd += ["--cfg", f'feature="{f}"']
    sp.run(cmd, cwd=dst, check=True, env={**os.environ, "CARGO_PKG_VERSION": "0.5.31"})
    sp.run([*common, *([] if audit else ["-Clto=fat"]), "--extern", f"mibz2={rlib}",
            str(HERE/"driver.rs"), "-o", dst / "worker"], cwd=dst, check=True)
    print(label, flush=True)


if __name__ == "__main__":
    p = argparse.ArgumentParser()
    p.add_argument("arms", nargs="+")
    p.add_argument("--mode", choices=["base", "jcc32"], default="base")
    p.add_argument("--audit", action="store_true")
    p.add_argument("--tests", action="store_true")
    p.add_argument("--stage-tests", action="store_true")
    args = p.parse_args()
    for a in args.arms:
        build(a, args.mode, args.audit, args.tests, args.stage_tests)
