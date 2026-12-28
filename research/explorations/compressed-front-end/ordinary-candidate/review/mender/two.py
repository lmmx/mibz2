#!/usr/bin/env python3
"""Two copies of a decoder tree in one program: two versions, and the same version from two sources, each with link-time optimisation of
three kinds. Every program must build, and both copies must decode every file alike by the direct route.

usage: two_copies.py TREE WORK FILE.bz2..      WORK: a directory for the copies and the builds, made anew

Names in assembly are global in an object, and with `lto = "fat"` the assembly of all crates is one text, where labels too must differ. A
program may well have two versions of a crate among its dependencies, and the shipped crate builds there."""
import os
import pathlib
import re
import shutil
import subprocess
import sys

MAIN = '''fn main() {
    for f in std::env::args().skip(1) {
        let d = std::fs::read(&f).unwrap();
        let x = a::placed::contiguous::decode_direct_within(&d, 2, usize::MAX, usize::MAX).unwrap();
        let y = b::placed::contiguous::decode_direct_within(&d, 2, usize::MAX, usize::MAX).unwrap();
        assert!(!x.0.is_empty() && x == y && !x.1, "{f}: not the same, or by the fallback");
        println!("{} bytes", x.0.len());
    }
}
'''


def lean(tree, to, version):
    """The tree's library alone, with its features and nothing that it is developed with, so that no registry is asked"""
    text = (tree / "Cargo.toml").read_text()
    features = re.search(r"^\[features\]\n.*?(?=^\[)", text + "\n[", re.M | re.S)[0]
    features = re.sub(r'\[[^\]]*"dep:[^\]]*\]', "[]", features)
    old = re.search(r'^version = "(.*)"', text, re.M)[1]
    to.mkdir(parents=True)
    (to / "Cargo.toml").write_text(f'[package]\nname = "mibz2"\nversion = "{version or old}"\nedition = "2021"\nautobenches = false\nautoexamples = false\nautotests = false\n'
                                   f'[workspace]\n[lib]\ncrate-type = ["rlib"]\n[lints.rust]\nunexpected_cfgs = "allow"\n{features}')
    shutil.copytree(tree / "src", to / "src")


def main():
    tree, work, files = pathlib.Path(sys.argv[1]).resolve(), pathlib.Path(sys.argv[2]).resolve(), [str(pathlib.Path(f).resolve()) for f in sys.argv[3:]]
    assert files, __doc__
    shutil.rmtree(work, ignore_errors=True)
    lean(tree, work / "one", None)
    lean(tree, work / "other", "99.0.0")
    # the second source is a directory that stands for the registry: no repository is made
    lean(tree, work / "vendor/mibz2", None)
    (work / "vendor/mibz2/.cargo-checksum.json").write_text('{"files":{},"package":null}')
    version = re.search(r'^version = "(.*)"', (work / "one/Cargo.toml").read_text(), re.M)[1]
    bad = 0
    for name, second in (("two versions", 'path = "../other"'), ("one version, two sources", f'version = "={version}"')):
        crate = work / name.split()[0]
        crate = crate.with_name(crate.name + "-program")
        (crate / "src").mkdir(parents=True)
        (crate / "src/main.rs").write_text(MAIN)
        (crate / ".cargo").mkdir()
        (crate / ".cargo/config.toml").write_text(f'[source.crates-io]\nreplace-with = "v"\n[source.v]\ndirectory = "{work}/vendor"\n')
        (crate / "Cargo.toml").write_text(f'[package]\nname = "two"\nversion = "0.1.0"\nedition = "2021"\n[workspace]\n[dependencies]\n'
                                          f'a = {{ package = "mibz2", path = "../one" }}\nb = {{ package = "mibz2", {second} }}\n')
        for lto in ("off", "thin", "fat"):
            env = {**os.environ, "CARGO_TARGET_DIR": str(work / "build"), "CARGO_HOME": str(work / "home"), "CARGO_PROFILE_RELEASE_LTO": lto, "CARGO_PROFILE_RELEASE_CODEGEN_UNITS": "16"}
            r = subprocess.run(["nice", "cargo", "build", "--release", "-q", "--offline", "-j", "2"], cwd=crate, env=env, capture_output=True, text=True)
            said = "does not build: " + "; ".join(sorted(set(re.findall(r"symbol '?[^']*'? is already defined|duplicate symbol: \S+", r.stderr)))[:3] or [r.stderr[-300:]])
            if r.returncode == 0:
                r = subprocess.run([work / "build/release/two", *files], capture_output=True, text=True)
                said = "builds, both decode alike" if r.returncode == 0 else r.stderr[-300:]
            bad += r.returncode != 0
            print(f"{name}, lto {lto}: {said}", flush=True)
    sys.exit(bool(bad))


if __name__ == "__main__":
    main()
