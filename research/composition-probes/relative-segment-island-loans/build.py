"""Build and run isolated exactness tests and paired benchmarks outside repository `src/`."""

import shutil
import subprocess
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[2]
BUILD = ROOT / "target" / "rel-seg-loans" / "build"
BIN = ROOT / "target" / "rel-seg-loans" / "bin"

COMMON_FLAGS = [
    "--edition=2021",
    "-Copt-level=3",
    "-Ccodegen-units=1",
    "-Ctarget-cpu=native",
]


def call(args):
    """Run a subprocess command, echoing it first."""
    print("+", " ".join(map(str, args)), flush=True)
    subprocess.run(args, check=True)


def prepare_overlay() -> Path:
    """Copy `src/` into a scratch build directory and attach the zero-unsafe research modules."""
    src = BUILD / "src"
    if src.exists():
        shutil.rmtree(src)
    BUILD.mkdir(parents=True, exist_ok=True)
    BIN.mkdir(parents=True, exist_ok=True)
    shutil.copytree(ROOT / "src", src)

    # Copy our zero-unsafe modules into scratch `src/open/`
    for name in ("coalesce.rs", "crc_combine.rs", "rel_lanes.rs"):
        shutil.copy(HERE / name, src / "open" / name)

    # Expose `pub mod open;` in scratch `src/lib.rs` (only in scratch copy!)
    lib_rs = src / "lib.rs"
    text = lib_rs.read_text(encoding="utf-8")
    target = "mod open;"
    assert text.count(target) == 1, f"expected 1 '{target}' in src/lib.rs"
    lib_rs.write_text(text.replace(target, "pub mod open;"), encoding="utf-8")

    # Append scratch-only `rel_hook.rs` to scratch `src/open.rs`
    open_rs = src / "open.rs"
    open_rs.write_text(
        open_rs.read_text(encoding="utf-8")
        + "\n"
        + (HERE / "rel_hook.rs").read_text(encoding="utf-8"),
        encoding="utf-8",
    )
    return src


def build_all() -> tuple[Path, Path]:
    """Compile the scratch `libmibz2.rlib`, exactness test binary, and benchmark driver."""
    src = prepare_overlay()
    rlib = BIN / "libmibz2.rlib"
    call(
        [
            "rustc",
            "--crate-name=mibz2",
            "--crate-type=rlib",
            *COMMON_FLAGS,
            src / "lib.rs",
            "-o",
            rlib,
        ]
    )

    test_bin = BIN / "test_exact"
    call(
        [
            "rustc",
            "--crate-name=test_exact",
            *COMMON_FLAGS,
            HERE / "test_exact.rs",
            "--extern",
            f"mibz2={rlib}",
            "-L",
            f"dependency={BIN}",
            "-o",
            test_bin,
        ]
    )

    driver_bin = BIN / "driver"
    call(
        [
            "rustc",
            "--crate-name=driver",
            *COMMON_FLAGS,
            HERE / "driver.rs",
            "--extern",
            f"mibz2={rlib}",
            "-L",
            f"dependency={BIN}",
            "-o",
            driver_bin,
        ]
    )
    return test_bin, driver_bin


def main():
    """Build, run exactness tests, and optionally execute the benchmark driver."""
    test_bin, driver_bin = build_all()
    if "--build-only" in sys.argv:
        return
    call([test_bin])
    if "--test-only" in sys.argv:
        return
    corpus = ROOT / "target" / "wikidata.bz2"
    if not corpus.exists():
        corpus = ROOT / "corpora" / "wikidata.bz2"
    extra = [a for a in sys.argv[1:] if a in ("--rescue", "--fast")]
    call([driver_bin, corpus, *extra])


if __name__ == "__main__":
    main()
