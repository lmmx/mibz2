"""Local preflight linking the measured ordinary API rlibs into the pinned ab example.

Only validate compiled arm support. These inexpensive drivers never provide timings.
"""
import argparse
import os
import subprocess

from screen import file_pin
from stage import OUT, ROOT

EXAMPLE = ROOT / "target/fixtures"
DEPS = EXAMPLE / "target/release/deps"


def single(crate):
    dep, = DEPS.glob(f"lib{crate}-*.rlib")
    return str(dep)


def validate(arm):
    ab = OUT / "validate" / (arm + "-ab")
    ab.parent.mkdir(exist_ok=True)
    branch = OUT / (arm + "-api-plain")
    direct = OUT / (arm + "-direct-plain")
    executable_sha = file_pin(branch / "run")
    expected = {p.relative_to(direct): p.read_bytes() for p in (direct / "src").rglob("*.rs")}
    actual = {p.relative_to(branch): p.read_bytes() for p in (branch / "src").rglob("*.rs")}
    admission = b"    parallel::pool_workers_here(threads, Kernels::detect())?;\n"
    lib = next(p for p in actual if str(p) == "src/lib.rs")
    assert actual[lib].count(admission) == 1
    actual[lib] = actual[lib].replace(admission, b"")
    assert expected == actual, f"unexpected API/direct differences in {arm}"
    rlib = branch / "libmibz2.rlib"
    subprocess.run([
        "rustc", "--edition=2021", "-Copt-level=0", "-Ccodegen-units=16",
        '--cfg=feature="out-scratch-flat"', "-L", f"dependency={DEPS}",
        "--extern", f"mibz2={rlib}", "--extern", f"bzip2={single('bzip2')}",
        "--extern", f"pbz2={single('pbz2')}", str(EXAMPLE / "examples/ab.rs"), "-o", ab,
    ], env=dict(os.environ, CARGO_MANIFEST_DIR=str(EXAMPLE)), check=True)
    result = subprocess.check_output([ab, "validate", "--arms", "mibz2-whole"], text=True)
    assert result.strip() == "ab validate/1 parallel", result
    print(arm, file_pin(rlib), executable_sha, file_pin(ab), result.strip(),
          sep="\t", flush=True)


if __name__ == "__main__":
    ap = argparse.ArgumentParser()
    ap.add_argument("arms", nargs="+", choices=["stock", "nib", "b3", "pq"])
    args = ap.parse_args()
    print("arm\trlib_sha256\tapi_sha256\tcheck_driver_sha256\tresponse", flush=True)
    for name in args.arms:
        validate(name)
