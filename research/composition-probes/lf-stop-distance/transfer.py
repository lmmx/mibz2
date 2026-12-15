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
    if role != "distance":
        raise ValueError("unknown role")
    f = src / "bwt.rs"
    s = f.read_text()
    for dst in ("ll", "out"):
        key = f"walk_back_room(&mut self.tt, orig_ptr, {dst}, &mut self.seg);"
        if s.count(key) != 1:
            raise ValueError(f"source changed at {dst}")
        s = s.replace(
            key,
            f"""stop::ramp_walk(
                &mut self.tt,
                orig_ptr,
                {dst},
                &mut self.seg,
                crate::Kernels::detect(),
            );""",
        )
    key = "walk_back_room_with_kernels(&mut self.tt, orig_ptr, out, &mut self.seg, k);"
    if s.count(key) != 2:
        raise ValueError("Runs sites changed")
    # Change Segmented only. Cooperative and exported walk functions are intact.
    s = s.replace(
        key, "stop::ramp_walk(&mut self.tt, orig_ptr, out, &mut self.seg, k);", 1
    )
    f.write_text(s + "\nmod stop;\n")
    module = src / "bwt"
    module.mkdir(exist_ok=True)
    for name in ("stop.rs", "checks.rs"):
        path = module / name if name == "stop.rs" else module / "stop" / name
        path.parent.mkdir(exist_ok=True)
        path.write_bytes(
            sp.check_output(["git", "show", f"{tree}:{PROBE}/{name}"], cwd=ROOT)
        )


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("dest", type=Path)
    parser.add_argument("role", choices=["stock", "distance"])
    opts = parser.parse_args()
    stage(opts.dest, opts.role)
