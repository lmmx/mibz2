"""Build an isolated crate from one git tree. Only the candidate links the new module."""

import argparse
import hashlib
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
    # The private allocation model is compiled only for tests or --features trace.
    # Check both endpoints, including old lines without context in the patch.
    trace = src / "trace.rs"
    before = "6407515442a47b58c20772b3a1655e9ca035ddd0493c1afe3f5f216cabd4ea31"
    after = "9c38fc0c35c0ca2f0a55ac3b48073782625aa3704e49797e7b8bfa61420f63b4"
    if hashlib.sha256(trace.read_bytes()).hexdigest() != before:
        raise ValueError("trace source changed")
    sp.run(
        ["patch", "--batch", "--fuzz=0", "-p1", "src/trace.rs"],
        input=sp.check_output(
            ["git", "show", f"{tree}:{PROBE}/ledger.patch"], cwd=ROOT
        ),
        stdout=sp.DEVNULL,
        cwd=dest,
        check=True,
    )
    if hashlib.sha256(trace.read_bytes()).hexdigest() != after:
        raise ValueError("wrong staged ledger")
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
