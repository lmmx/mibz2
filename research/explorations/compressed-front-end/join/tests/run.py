#!/usr/bin/env python3
"""Compares what two decoder trees make of the same inputs.

usage: run.py build NAME TREE [--census] [--pairs]     builds `compare` with TREE as target/join-build/bin/NAME; --pairs: blocks are
                                               paired in every file, and not only where there are enough of them (`claim.rs`, `enough`)
       run.py inputs                         writes the inputs that are made (small files, mixed levels) to target/join-build/in
       run.py whole A B [THREADS,..]         sound files, A's lines against B's
       run.py damage A B SEED FROM TO        damaged ones
       run.py census NAME what..             A's counts on what: `whole FILE..` or `damage SEED FROM TO`

A and B are names given to `build`. JOIN_BUILD in the environment stands for target/join-build. Nothing here is timed.
"""
import bz2
import os
import pathlib
import random
import re
import subprocess
import sys

HERE = pathlib.Path(__file__).resolve().parent
ROOT = HERE.parents[4]
OUT = pathlib.Path(os.environ.get("JOIN_BUILD", ROOT / "target/join-build"))
IN = OUT / "in"


def build(name, tree, census, pairs=False):
    crate = OUT / "crates" / name
    crate.mkdir(parents=True, exist_ok=True)
    (crate / "Cargo.toml").write_text(f'''[package]
name = "compare"
version = "0.0.0"
edition = "2021"

[[bin]]
name = "compare"
path = "{HERE}/compare/main.rs"

[dependencies]
mibz2 = {{ path = "{pathlib.Path(tree).resolve()}" }}

[lints.rust]
unexpected_cfgs = {{ level = "warn", check-cfg = ["cfg(join_census)", "cfg(join_pairs)"] }}

[profile.release]
debug = 1

[workspace]
''')
    target = OUT / "compare" / name
    env = {**os.environ, "CARGO_TARGET_DIR": str(target)}
    flags = ["--cfg join_census"] * census + ["--cfg join_pairs"] * pairs
    if flags:
        env["RUSTFLAGS"] = " ".join(flags)
    lock = pathlib.Path(tree).resolve() / "Cargo.lock"
    if lock.exists() and not (crate / "Cargo.lock").exists():
        (crate / "Cargo.lock").write_bytes(lock.read_bytes())
    subprocess.run(["nice", "cargo", "build", "--release", "-q", "--offline", "-j", "2"], cwd=crate, env=env, check=True)
    (OUT / "bin").mkdir(exist_ok=True)
    to = OUT / "bin" / name
    to.unlink(missing_ok=True)
    to.write_bytes((target / "release/compare").read_bytes())
    to.chmod(0o755)
    print(to)


def text(rng, n):
    words = ["".join(rng.choice("etaoinshrdlucmf") for _ in range(rng.randint(2, 9))) for _ in range(3000)]
    out, size = [], 0
    while size < n:
        w = rng.choice(words) + rng.choice([" ", " ", " ", ", ", ".\n"])
        out.append(w)
        size += len(w)
    return "".join(out).encode()[:n]


def inputs():
    IN.mkdir(parents=True, exist_ok=True)
    rng = random.Random(5)
    made = {}
    wiki = bz2.BZ2Decompressor().decompress((ROOT / "corpora/wikidata.bz2").read_bytes(), 12_000_000)
    for level in range(1, 10):
        n = level * 100_000
        made[f"text-{level}"] = bz2.compress(text(rng, 2 * n + n // 3), level)
        at = rng.randrange(len(wiki) - 12 * n) if len(wiki) > 12 * n else 0
        made[f"wiki-{level}"] = bz2.compress(wiki[at:at + min(6 * n, 5_000_000)], level)
    for level in (1, 2, 3):
        n = level * 100_000
        # every byte value (symbol 256), few values, long runs
        made[f"noise-{level}"] = bz2.compress(rng.randbytes(3 * n), level)
        made[f"dna-{level}"] = bz2.compress(bytes(rng.choice(b"ACGT\n") for _ in range(3 * n)), level)
        made[f"binary-{level}"] = bz2.compress(b"".join(rng.randbytes(3) + bytes(5) + b"\1\2" * rng.randint(0, 9) for _ in range(n // 6)), level)
        # a writer that flushes: tiny streams between full ones
        t = text(rng, 6 * n)
        made[f"flushed-{level}"] = b"".join(bz2.compress(t[i:i + k], level) for i, k in
                                            ((0, 2 * n), (2 * n, 40), (2 * n + 40, 0), (2 * n + 40, n), (3 * n + 40, 7), (3 * n + 47, 3 * n)))
    for name, d in made.items():
        (IN / f"{name}.bz2").write_bytes(d)
    w = (ROOT / "corpora/wikidata.bz2").read_bytes()
    (IN / "wikidata-x2.bz2").write_bytes(w * 2)
    (IN / "wikidata-x4.bz2").write_bytes(w * 4)
    print(len(made), "small files")


def small():
    return sorted(str(p) for p in IN.glob("*-[1-9].bz2") if not p.name.startswith("mixed"))


def lines(name, args):
    r = subprocess.run(["nice", str(OUT / "bin" / name), *map(str, args)], stdout=subprocess.PIPE, stderr=subprocess.PIPE, text=True)
    if r.returncode:
        sys.exit(f"{name} ended with {r.returncode}: {r.stderr[-2000:]}")
    return r.stdout.splitlines(), r.stderr


def compare(a, b, args):
    x, y = lines(a, args)[0], lines(b, args)[0]
    bad = [(p, q) for p, q in zip(x, y) if p != q]
    kinds = {}
    for p in x:
        rest = p.split(": ", 1)[1]
        kind = re.search(r"kind: (\w+)", rest)
        k = kind[1] if kind else "bytes, by the fallback" if rest.endswith("fallback") else "bytes"
        kinds[k] = kinds.get(k, 0) + 1
    print(f"{len(x)} cases, {len(bad)} differ, {len(x) - len(y)} more lines in {a}; {kinds}")
    for p, q in bad[:10]:
        print(" ", p, "\n ", q)
    sys.exit(bool(bad) or len(x) != len(y))


if __name__ == "__main__":
    a = sys.argv[1:]
    if not a:
        sys.exit(__doc__)
    if a[0] == "build":
        build(a[1], a[2], "--census" in a, "--pairs" in a)
    elif a[0] == "inputs":
        inputs()
    elif a[0] == "mixed":
        print(*lines(a[1], ["compose", IN, *small()])[0], sep="\n")
    elif a[0] == "whole":
        compare(a[1], a[2], ["whole", a[3], *a[4:]])
    elif a[0] == "damage":
        # (the corpora's own blocks come in through the small files, which are cut from them)
        compare(a[1], a[2], ["damage", *a[3:6], *[p for p in small() if int(p[-5]) <= 4]])
    elif a[0] == "census":
        args = a[2:] if a[2] == "whole" else [*a[2:6], *[p for p in small() if int(p[-5]) <= 4]]
        print(lines(a[1], args)[1])
