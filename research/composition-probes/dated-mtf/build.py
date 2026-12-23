"""Stage six complete release readers. No changes to a checkout's decoder."""

import argparse
import hashlib
import runpy
import subprocess as sp
import tempfile
from pathlib import Path

from stage import ROOT, R, previous

D = "ab466814429387e501ae7802f442d758f9ad4a51"
LF = "6672431cec8cfab90df8cbe67ec9a8d4b002f10a"
LP = "research/composition-probes/lf-stop-distance"
DP = "research/composition-probes/dated-mtf"
ARMS = ("stock", "recency", "dates", "distance", "recency-lf", "dates-lf")


def git(*args):
    return sp.check_output(["git", *args], cwd=ROOT)


def old_walk(dest, use_lf):
    # Load the frozen staging operation.
    # Supply its root and relative path explicitly since this script
    # uses a clean temporary directory and no floating research refs.
    with tempfile.TemporaryDirectory() as tmp:
        script = Path(tmp) / "lf" / "source" / "probe" / "transfer.py"
        script.parent.mkdir(parents=True)
        script.write_bytes(git("show", f"{LF}:{LP}/transfer.py"))
        env = runpy.run_path(str(script))
        stage = env["stage"]
        stage.__globals__.update(ROOT=ROOT, PROBE=Path(LP))
        for pin in (R, D):
            git("diff", "--quiet", pin, LF, "--", *env["FILES"])
        stage(dest, "distance" if use_lf else "stock", LF)


def build(base, arm):
    dest = (base / arm).resolve()
    if arm not in ARMS:
        raise ValueError("unknown arm")
    old_walk(dest, arm == "distance" or arm.endswith("-lf"))
    if arm in ("stock", "distance"):
        return
    mode = arm.split("-")[0]
    mod = dest / "src/mtf"
    mod.mkdir(exist_ok=True)
    f = dest / "src/mtf.rs"
    key = "            // SAFETY: `k.avx2` is set only when AVX2 was detected (a `Kernels` invariant).\n            return unsafe { mtf_avx2_compact(b, bytes, pos256, ll, counts) };"
    s = f.read_text()
    if s.count(key) != 1:
        raise ValueError("changed MTF caller")
    if mode == "recency":
        code = previous("recency.rs")
        (mod / mode).mkdir()
        (mod / mode / "checks.rs").write_text(previous("checks.rs"))
        extra = ""
        safety = "as for mtf_avx2_compact, Kernels certifies AVX2."
    else:
        code = git("show", f"{D}:{DP}/split.rs").decode()
        code += (
            "\n"
            + previous("recency.rs")
            .split("use std::arch::x86_64::*;\n\n")[1]
            .split("#[repr")[0]
        )
        code += "#[cfg(test)]\nmod checks;\n"
        extra = ' && std::is_x86_feature_detected!("bmi2")'
        safety = "Kernels certifies AVX2 and BMI2 was just detected."
        (mod / mode).mkdir()
        checks = Path(__file__).with_name("checks.rs")
        (mod / mode / "checks.rs").write_text(
            checks.read_text() if checks.exists() else ""
        )
    (mod / f"{mode}.rs").write_text(code)
    s = s.replace(
        key,
        f"""            if {mode}::prefer(bytes){extra} {{
                // SAFETY: {safety}
                return unsafe {{
                    {mode}::fill(&b.seq_to_unseq, b.max_len, bytes, pos256, ll, counts)
                }};
            }}
"""
        + key,
    )
    f.write_text(s + f'\n#[cfg(target_arch = "x86_64")]\nmod {mode};\n')


if __name__ == "__main__":
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument("base", type=Path)
    cli.add_argument("arm", choices=ARMS)
    cli.add_argument("--build", action="store_true")
    opts = cli.parse_args()
    build(opts.base, opts.arm)
    if opts.build:
        dest = (opts.base / opts.arm).resolve()
        sp.run(
            ["cargo", "build", "--release", "--locked", "--example", "ab"],
            cwd=dest,
            check=True,
        )
        print(
            opts.arm,
            hashlib.sha256(
                (dest / "target/release/examples/ab").read_bytes()
            ).hexdigest(),
        )
