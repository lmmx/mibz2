"""Prove that the focused AVX2 test detects safe, deterministic decoder mutations."""

import subprocess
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
        assert!(std::is_x86_feature_detected!("avx2"), "requires AVX2");
        Self{avx2:true}
    }
}
"""
# Mutate only semantics. Never publish an uninitialised slot, omit a
# bounds check or call a target-feature function on an unsupported host.
CHANGES = {
    "result-length": ("ll.set_len(n);", "ll.set_len(n.saturating_sub(1));"),
    "patch-rank": ("q.shift(255)", "q.shift(254)"),
    "run-limit": ("weight >= MAX_RUN_WEIGHT", "weight > MAX_RUN_WEIGHT"),
    "head-byte": ("= self.head;", "= self.head ^ 1;"),
    "pack-origin": ("241 + (p[j] ^ 128)", "240 + (p[j] ^ 128)"),
}


def main():
    original = (HERE / "recency.rs").read_text()
    tests = (HERE / "checks.rs").read_text()
    tests = (
        tests[: tests.index("fn next(")]
        + tests[tests.index("fn check_state(") : tests.index("#[test]\n#[cfg_attr")]
    )
    module = original[: original.index("#[cfg(test)]")].replace("//!", "//")
    with tempfile.TemporaryDirectory() as tmp:
        root = Path(tmp)
        path = root / "unit.rs"
        for name, (before, after) in {"clean": (None, None), **CHANGES}.items():
            s = module
            if before is not None:
                assert s.count(before) == 1
                s = s.replace(before, after)
            path.write_text(
                PREFIX + "mod recency {\n" + s + "\n mod checks {\n" + tests + "\n}}\n"
            )
            subprocess.run(
                [
                    "rustc",
                    "--test",
                    "--edition=2021",
                    "-Copt-level=1",
                    "-Cdebug-assertions=yes",
                    "-Coverflow-checks=yes",
                    path,
                    "-o",
                    root / "test",
                ],
                check=True,
            )
            out = subprocess.run(
                [root / "test", "--exact", "recency::checks::small"],
                check=False,
                capture_output=True,
                text=True,
                timeout=10,
            )
            if name == "clean":
                good = out.returncode == 0 and "1 passed" in out.stdout
            else:
                good = (
                    out.returncode == 101
                    and "1 failed" in out.stdout
                    and "assertion" in out.stdout
                )
            if not good:
                raise RuntimeError((name, out.returncode, out.stdout, out.stderr))
            print(name, "passed" if name == "clean" else "detected", flush=True)


if __name__ == "__main__":
    main()
