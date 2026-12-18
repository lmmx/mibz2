"""Build an isolated crate from one git tree. Only the candidate links the new module."""

import argparse
import subprocess as sp
from pathlib import Path

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[2]
PROBE = HERE.relative_to(ROOT)
FILES = (
    "Cargo.toml",
    "Cargo.lock",
    "rust-toolchain.toml",
    "README.md",
    "src",
    "examples",
    "tests",
    "benches",
    "research/composition-probes/cycle-tape-emitter-i9/src",
)


def stage(dest, role, tree="HEAD"):
    dest = dest.resolve()
    if (ROOT / "target").resolve() not in dest.parents:
        raise ValueError("use a fresh target subdirectory")
    dest.mkdir(parents=True)
    archive = sp.check_output(["git", "archive", tree, *FILES], cwd=ROOT)
    sp.run(["tar", "-x", "-C", dest], input=archive, check=True)
    if role == "stock":
        return
    src = dest / "src"
    f = src / "mtf.rs"
    s = f.read_text()
    key = "            // SAFETY: `k.avx2` is set only when AVX2 was detected (a `Kernels` invariant).\n            return unsafe { mtf_avx2_compact(b, bytes, pos256, ll, counts) };"
    if s.count(key) != 1:
        raise ValueError("decoder has changed")
    s = s.replace(
        key,
        """            if recency::prefer(bytes) {
                // SAFETY: as for mtf_avx2_compact, Kernels certifies AVX2.
                return unsafe {
                    recency::fill(&b.seq_to_unseq, b.max_len, bytes, pos256, ll, counts)
                };
            }
"""
        + key,
    )
    f.write_text(s + '\n#[cfg(target_arch = "x86_64")]\nmod recency;\n')
    module = src / "mtf"
    module.mkdir(exist_ok=True)
    for name in ("recency.rs", "checks.rs"):
        path = module / name if name == "recency.rs" else module / "recency" / name
        path.parent.mkdir(exist_ok=True)
        path.write_bytes(
            sp.check_output(["git", "show", f"{tree}:{PROBE}/{name}"], cwd=ROOT)
        )


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("dest", type=Path)
    parser.add_argument("role", choices=["stock", "recency"])
    opts = parser.parse_args()
    stage(opts.dest, opts.role)
