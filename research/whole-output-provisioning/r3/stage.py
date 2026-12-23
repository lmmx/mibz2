#!/usr/bin/env python3
"""Stage a pin's source for the reuse and growth studies: `stage.py DEST PIN`.

`git archive PIN` plus `src/room.rs`, `src/placed/contiguous.rs` with `kept.rs` appended, one
accessor in `budget.rs`, a route marker in `decode_parallel_direct`, and three examples. Nothing
inside the shipped route's own functions changes. The `api` arm is production's `decode_parallel` with
that marker and a forced worker count that only a VM sets, each read or written once a call. Every
patch must match exactly once. The checkout's own src/ is untouched.
"""

import shutil
import subprocess
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
INPUTS = ["Cargo.toml", "Cargo.lock", "rust-toolchain.toml", "README.md"]
INPUTS += ["src", "examples", "tests", "benches"]


def once(path: Path, old: str, new: str) -> None:
    text = path.read_text()
    n = text.count(old)
    if n != 1:
        sys.exit(f"stage: {path}: expected 1 match, found {n}: {old[:70]!r}")
    path.write_text(text.replace(old, new))


def main() -> None:
    dest, pin = Path(sys.argv[1]), sys.argv[2]
    if dest.exists():
        sys.exit(f"stage: {dest} exists")
    dest.mkdir(parents=True)
    root = subprocess.check_output(
        ["git", "-C", str(HERE), "rev-parse", "--show-toplevel"], text=True
    ).strip()
    tar = subprocess.check_output(["git", "archive", pin, *INPUTS], cwd=root)
    subprocess.run(["tar", "-x", "-C", str(dest)], input=tar, check=True)
    src = dest / "src"
    once(src / "lib.rs", "pub mod bits;\n", "#[doc(hidden)]\npub mod room;\npub mod bits;\n")
    once(
        src / "lib.rs",
        "    let workers = parallel::whole_output_workers_here(threads, Kernels::detect())?;\n"
        "    placed::contiguous::budget::attempt_budget(data, workers, placed::contiguous::MAX_OUTPUT)\n",
        "    let workers = match room::forced() {\n"
        "        Some(n) => n,\n"
        "        None => parallel::whole_output_workers_here(threads, Kernels::detect())?,\n"
        "    };\n"
        "    let out =\n"
        "        placed::contiguous::budget::attempt_budget(data, workers, placed::contiguous::MAX_OUTPUT);\n"
        "    room::DIRECT.store(out.is_some(), std::sync::atomic::Ordering::Relaxed);\n"
        "    out\n",
    )
    with (src / "placed" / "contiguous.rs").open("a") as f:
        f.write((HERE / "kept.rs").read_text())
    with (src / "placed" / "contiguous" / "budget.rs").open("a") as f:
        f.write(
            "\npub(super) fn shape(d: &[u8], b: &[u64], l: &[u32], w: usize) -> Option<(usize, usize)> {\n"
            "    budget(d, b, l, w).map(|s| (s.capacity, s.workers))\n}\n"
        )
    shutil.copy(HERE / "room.rs", src / "room.rs")
    for name in ("probe.rs", "checks.rs", "pieces.rs"):
        shutil.copy(HERE / name, dest / "examples" / name)


if __name__ == "__main__":
    main()
