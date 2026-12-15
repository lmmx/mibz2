"""Mount exact external controls. Patch research copies only."""

import argparse
import hashlib
import os
import runpy
import subprocess as sp
from pathlib import Path

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[2]
BASE = "e66ea7e090f32268691a42c7a2068224411ba0c1"
FAST = "0afb91df225e825b255f84c2504c98478089ca02"
C = "937e509647924946088c008c2e602246873554f4"
CP = "research/composition-probes/canonical-octet-spans"
DP = "research/composition-probes/worker-survival-safe-stack"


def retrieve(rev, path):
    return sp.check_output(["git", "show", f"{rev}:{path}"], cwd=ROOT)


def checkout(dest):
    assert __debug__ and (ROOT / "target").resolve() in dest.resolve().parents
    dest.mkdir(parents=True, exist_ok=True)
    archive = sp.check_output(
        ["git", "archive", BASE, "src", "Cargo.toml", "Cargo.lock", "README.md"],
        cwd=ROOT,
    )
    sp.run(["tar", "-x", "-C", dest], input=archive, check=True)
    for f in ("driver.rs", "compare.py"):
        (dest / f).write_bytes(retrieve(C, CP + "/" + f))


def gated(dest):
    d = dest / "external"
    d.mkdir(exist_ok=True)
    for f in ("stage.py", "huff_d11g.rs", "wspell_v4.rs"):
        (d / f).write_bytes(retrieve(FAST, DP + "/" + f))
    runpy.run_path(str(d / "stage.py"))["apply_overlay"](dest)


def overlay(dest, role):
    use_gated = role in ("gated", "joined")
    if use_gated:
        gated(dest)
    if role in ("stock", "gated"):
        return use_gated
    assert role in ("hold", "joined")
    src = dest / "src"
    for path in (src / "huff.rs", src / "block.rs"):
        s = path.read_text()
        for tag in ("EOB_FAST", "SYM256"):
            assert tag + " | zn," in s
            s = s.replace(tag + " | zn,", tag + " | (zn << 6),")
        s = s.replace("skip_short(e & 63);", "skip_short((e >> 6) & 63);")
        if path.name == "huff.rs":
            s = s.replace("skip_short($e & 63);", "skip_short(($e >> 6) & 63);")
            assert s.count("| (sub_used as u32);") == 2
            s = s.replace("| (sub_used as u32);", "| ((sub_used as u32) << 6);")
            for key in ("e", "e_root"):
                assert f"({key} & 0xffff) as usize;" in s
                s = s.replace(
                    f"({key} & 0xffff) as usize;", f"(({key} >> 6) & 1023) as usize;"
                )
            s = s.replace("low 6 bits = `zn`", "bits 6..11 = `zn`").replace(
                "`sub_off` in `0..15`", "`sub_off` in `6..15`"
            )
            l = s.index("            batches!(BATCH_SYMS,")
            h = s.index("        } else {\n            // `SINGLE_STEPS`", l)
            s = s[:l] + (HERE / "batch.rs.in").read_text() + s[h:]
        path.write_text(s)
    return use_gated


def build(dest, role, native=False):
    checkout(dest)
    g = overlay(dest, role)
    with (dest / "src/lib.rs").open("a") as f:
        f.write("\n" + (dest / "driver.rs").read_text())
    cmd = [
        "rustc",
        "--edition=2021",
        "-Copt-level=3",
        "-Ccodegen-units=1",
        "-Ctarget-cpu=haswell",
    ]
    if not native:
        cmd.append("-Cllvm-args=-x86-branches-within-32B-boundaries")
    if g:
        cmd += ["--cfg", 'feature="arm-huff"']
    sp.run(
        [
            *cmd,
            "--cfg",
            'feature="out-scratch-flat"',
            "--crate-name",
            "mibz2",
            "src/lib.rs",
            "-o",
            "probe",
        ],
        cwd=dest,
        env=dict(os.environ, CARGO_PKG_VERSION="0.5.30"),
        check=True,
    )
    print(role, hashlib.sha256((dest / "probe").read_bytes()).hexdigest())


if __name__ == "__main__":
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("dest", type=Path)
    p.add_argument("roles", nargs="+")
    p.add_argument("--native", action="store_true")
    a = p.parse_args()
    for r in a.roles:
        build(a.dest / r, r, a.native)
