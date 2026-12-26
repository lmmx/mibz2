"""Stage a clean decoder in scratch. Never time it here."""
import argparse
import json
import os
import shutil
from codegen import DRIVER
from lab import (BASE, CARGO_FILES, FLAGS, HERE, HOME, RUST, append, digest, edit, read, run,
                 unpack)

NAMES = {"control": 0, "J129": 128, "W65": 64}
SAFE = "96b02de82ddbe1b636e6170c21be622223aea188ef2e139be0a5b219ec215323"
AOT = "-C target-feature=+avx2,+pclmulqdq,+sse4.1,+ssse3"
LOCK = f"""[[package]]
name = "safe_arch"
version = "0.7.4"
source = "registry+https://github.com/rust-lang/crates.io-index"
checksum = "{SAFE}"

"""


def dependency(src):
    edit(src / "Cargo.toml", "[dependencies]\n",
         '[dependencies]\nsafe_arch = { version = "=0.7.4", default-features = false }\n')
    edit(src / "Cargo.toml", "[features]\n", "[features]\nsq-count = []\n")
    edit(src / "Cargo.lock", ' "pbz2",\n "pyo3",\n]', ' "pbz2",\n "pyo3",\n "safe_arch",\n]')
    old = '[[package]]\nname = "shlex"'
    edit(src / "Cargo.lock", old, LOCK + old)


def patch(src, arm):
    dependency(src)
    head = NAMES[arm]
    if not head:
        return
    d = src / "src/open/out_tail_tour/program"
    (d / "settled").mkdir(parents=True, exist_ok=True)
    prog = d.with_suffix(".rs")
    edit(prog, "const TILE: usize = 32 << 10;", "const TILE: usize = 32 << 10;\nmod settled;")
    edit(prog, "    pub(crate) len: usize,", "    pub(crate) len: usize,\n    sq_ready: bool,")
    edit(prog, "        self.len = 0;", "        self.len = 0;\n        self.sq_ready = false;")
    edit(prog, "        Some(end)\n    }",
         """        self.sq_ready = cfg!(feature = "spell-inline-long")
            && o.elim_avx2 && settled::prepare(self, Kernels::detect());
        Some(end)
    }""")
    edit(prog, "        self.emit(scratch, dst, kernels)",
         """        if self.sq_ready && kernels.avx2() && kernels.clmul() {
            return settled::emit(self, scratch, dst, kernels);
        }
        self.emit(scratch, dst, kernels)""")
    (d / "settled.rs").write_text((HERE/"settled.rs").read_text().replace("SQ_HEAD", str(head)))
    shutil.copyfile(HERE/"fold.rs", d/"settled/fold.rs")
    for file in (d/"settled.rs", d/"settled/fold.rs"):
        assert "unsafe {" not in file.read_text() and "#![forbid(unsafe_code)]" in file.read_text()


def tree(arm, purpose, portable=False):
    return HOME / f"v1-{purpose}-{'portable-' if portable else ''}{arm}"


def prepare(arm, purpose, portable=False):
    src = tree(arm, purpose, portable)
    unpack(src, BASE, *CARGO_FILES)
    patch(src, arm)
    if purpose == "verify":
        append(src / "src/lib.rs", "pub(crate) mod sq;")
        stats = (HERE/"stats.rs").read_text()
        (src/"src/sq.rs").write_text(stats[:stats.index("pub fn fold(")] + stats[stats.index("pub fn end()"):])
        append(src/"src/placed/contiguous.rs", (HERE/"verify.rs").read_text())
        if arm != "control":
            append(src/"src/open/out_tail_tour/program/settled.rs", (HERE/"edges.rs").read_text())
            append(src/"src/open/out_tail_tour/program.rs",
                   "pub(crate) fn sq_edges() { settled::sq_edges(); }")
            append(src/"src/open.rs", "pub(crate) fn sq_edges() { out_tail_tour::program::sq_edges(); }")
        else:
            append(src/"src/open.rs", "pub(crate) fn sq_edges() {}")
    (src/"src/bin").mkdir(exist_ok=True)
    program = (DRIVER if purpose == "code" else
               "#![forbid(unsafe_code)]\nfn main(){mibz2::placed::contiguous::sq_verify()}\n")
    (src/"src/bin/sq_driver.rs").write_text(program)
    return src


def compile_arm(src, layout, paired, observe):
    assert "commit-hash: " + RUST in read("rustc", "-Vv", cwd=src)
    flags = (FLAGS[layout] + (" " + AOT if paired else "")).strip()
    out = src / ("target-" + ("aot-" if paired else "portable-") + layout)
    env = dict(os.environ, RUSTFLAGS=flags, CARGO_TARGET_DIR=str(out))
    env.pop("CARGO_ENCODED_RUSTFLAGS", None)
    args = ["cargo", "build", "--release", "--offline", "--locked", "--bin", "sq_driver"]
    if observe:
        args.extend(["--features", "sq-count"])
    run(*args, cwd=src, env=env)
    exe = out / "release/sq_driver"
    print(json.dumps(dict(src=src.name, flags=flags, layout=layout, rustc=RUST, observe=observe,
                          binary=digest(exe), lock=digest(src/"Cargo.lock"))), flush=True)
    return exe


def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("purpose", choices=["code", "verify"])
    p.add_argument("--arm", nargs="+", choices=NAMES, default=list(NAMES))
    p.add_argument("--layout", nargs="+", choices=FLAGS, default=list(FLAGS))
    p.add_argument("--portable", action="store_true")
    p.add_argument("--prepare", action="store_true")
    args = p.parse_args()
    for arm in args.arm:
        src = prepare(arm, args.purpose, args.portable)
        if not args.prepare:
            for layout in args.layout:
                compile_arm(src, layout, not args.portable, args.purpose == "verify")


if __name__ == "__main__":
    main()
