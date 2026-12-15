"""Negative controls for chronological select. Mutate only defined behaviour."""

import subprocess as sp
import tempfile
from pathlib import Path

HERE = Path(__file__).resolve().parent
PREFIX = """
#[derive(Debug, PartialEq)]
enum ErrorKind {BlockTooLong,RunTooLong,Internal(String)}
const MAX_RUN_WEIGHT:u32=2*1024*1024;
struct Kernels {avx2:bool}
impl Kernels {
    fn detect()->Self {
        assert!(std::is_x86_feature_detected!("avx2") &&
            std::is_x86_feature_detected!("bmi2"),"requires AVX2 and BMI2");
        Self{avx2:true}
    }
}
"""
# Shorten only an already initialised slice. Keep every checked access,
# the CPU gate and all allocation bounds, including for wrong ordinals.
CHANGES = {
    "result-length": ("ll.set_len(n);", "ll.set_len(n.saturating_sub(1));"),
    "patch-rank": ("q.shift(&mut data, 255)", "q.shift(&mut data, 254)"),
    "run-limit": ("weight >= MAX_RUN_WEIGHT", "weight > MAX_RUN_WEIGHT"),
    "head-byte": ("= self.head;", "= self.head ^ 1;"),
    "pack-origin": ("let mut at = 1;", "let mut at = 0;"),
    "ordinal": ("1u64 << suffix", "1u64 << ((suffix + 1) & 63)"),
    "live": ("= mask ^ taken;", "= mask;"),
    "new-end": ("p[0] = 128;", "p[0] = 129;"),
}


def main():
    base = (HERE / "split.rs").read_text().replace("//!", "//")
    unit = (HERE / "checks.rs").read_text()
    unit = (
        unit[: unit.index("#[test]\nfn routing")]
        + unit[unit.index("fn check_state(") : unit.index("#[test]\n#[cfg_attr")]
    )
    with tempfile.TemporaryDirectory() as tmp:
        f = Path(tmp) / "unit.rs"
        binary = f.with_suffix("")
        for name, (old, new) in {"clean": (None, None), **CHANGES}.items():
            code = base
            if old is not None:
                assert code.count(old) == 1, old
                code = code.replace(old, new)
            f.write_text(
                PREFIX + "mod dates {\n" + code + "\n mod checks {\n" + unit + "\n}}\n"
            )
            sp.run(
                [
                    "rustc",
                    "--test",
                    "--edition=2021",
                    "-Copt-level=2",
                    "-Cdebug-assertions=yes",
                    f,
                    "-o",
                    binary,
                ],
                check=True,
            )
            run = sp.run(
                [binary, "--exact", "dates::checks::small"],
                text=True,
                capture_output=True,
                timeout=30,
                check=False,
            )
            ok = (
                (run.returncode == 0 and "1 passed" in run.stdout)
                if old is None
                else (
                    run.returncode == 101
                    and "1 failed" in run.stdout
                    and "assertion" in run.stdout
                )
            )
            if not ok:
                raise RuntimeError((name, run.stdout, run.stderr))
            print(name, "passed" if old is None else "detected", flush=True)


if __name__ == "__main__":
    main()
