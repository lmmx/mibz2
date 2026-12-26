#!/usr/bin/env python3
"""Build, identify, disassemble and validate six launchers' compiled children. No runs."""

import argparse
import contextlib
import hashlib
import io
import json
from pathlib import Path
import shutil
import subprocess as sp
import sys

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parent))
import codegen
import meter_stage
import stage
from local import JCC, rust

ROOT = stage.ROOT
RUST = "rustc 1.99.1 (58cf8f9c3 2026-10-13)"
# arm, overlay, code layout, collect ledger
ARMS = {
    "base": ("base", "default", False),
    "s": ("s", "default", False),
    "meter": ("base", "default", True),
    "meter-s": ("s", "default", True),
    "s32": ("s", "jcc32", False),
    "base32": ("base", "jcc32", False),
}
PAIRS = (("base", "s"), ("base32", "s32"), ("meter", "meter-s"))


def current():
    return sp.check_output(["git", "rev-parse", "HEAD"], cwd=ROOT, text=True).strip()


def cache(pin):
    return ROOT / "target" / f"handoff-{pin}"


def digest(path):
    d = hashlib.sha256()
    with path.open("rb") as f:
        while b := f.read(1 << 20):
            d.update(b)
    return d.hexdigest()


def require(condition, msg):
    if not condition:
        raise ValueError(str(msg))


def check_source(pin):
    require(current() == pin, "checkout changed")
    compiler = sp.check_output(
        ["rustc", "--version"], cwd=ROOT, env=rust("default"), text=True
    ).strip()
    require(compiler == RUST, compiler)


def compile_arm(work, dest, arm):
    overlay, layout, diagnostic = ARMS[arm]
    tree = work / arm
    # Verifies every build tree against the exact baseline object IDs before patching.
    # The checkout supplies the registered procedure. Both decoder trees
    # come from the same immutable role, even after a default-branch change.
    stage.stage(tree, overlay, "bare", stage.BASE)
    if diagnostic:
        meter_stage.ledger(tree)
    meter_stage.child(tree, diagnostic)
    examples = ["ab"] + (["cut", "windows"] if arm == "base" else [])
    target = tree / "build"
    args = ["cargo", "build", "--release", "--locked", "--quiet", "--target-dir", str(target)]
    for name in examples:
        args += ["--example", name]
    sp.run(args, cwd=tree, env=rust(layout), check=True)
    for name in examples:
        shutil.copy2(target / "release" / "examples" / name, dest / (arm if name == "ab" else name))


def inspect(dest, left, right, pin):
    buf = io.StringIO()
    with contextlib.redirect_stdout(buf):
        codegen.pair(dest / left, dest / right, False)
    summary = buf.getvalue()
    print(summary, end="")
    lines = summary.splitlines()
    loc = lines.index("s bare")
    for name in ("aa", "avx", "wire", "portable", "bits", "front", "spell", "chase"):
        require(f"same-opcodes {name}" in lines, (left, right, "unexpected code delta", name))
    for arm, output in ((left, lines[1:loc]), (right, lines[loc + 1 :])):
        role, layout, diagnostic = ARMS[arm]
        binary = digest(dest / arm)
        require(output[0].split()[2] == binary, "wrong binary digest")
        data = {
            "arm": arm,
            "decoder_base": stage.BASE,
            "source": stage.INPUTS["src"],
            "role": role,
            "pin": pin,
            "rustc": RUST,
            "layout": layout,
            "rustflags": JCC if layout == "jcc32" else "",
            "diagnostic": diagnostic,
            "sha256": binary,
            "code": [l for l in output if not l.startswith(("same-opcodes", "inspect-delta"))],
        }
        (dest / f"{arm}.json").write_text(
            json.dumps(data, sort_keys=True, separators=(",", ":")) + "\n"
        )


def verify(dest):
    expected = set(ARMS) | {a + ".json" for a in ARMS} | {"windows", "cut"}
    manifest = json.loads((dest / "sealed.json").read_text())
    require(set(manifest) == expected, "incomplete cache")
    require(len({manifest[a] for a in ARMS}) == len(ARMS), "identical executables")
    for name, sha in manifest.items():
        require(digest(dest / name) == sha, name)
    for arm in ARMS:
        record = json.loads((dest / f"{arm}.json").read_text())
        require(record["sha256"] == manifest[arm], arm)
        result = sp.check_output(
            [dest / arm, "validate", "--arms", "mibz2-whole"], cwd=ROOT, text=True
        )
        require(result.strip() == "ab validate/1 parallel", (arm, result))


def prepare(pin):
    check_source(pin)
    directory = cache(pin)
    if directory.exists():
        verify(directory)
        return
    directory.parent.mkdir(exist_ok=True)
    # Stable paths also when a fresh staging area is used for a later batch.
    # Abort on collision. Only clean up the directory this process created.
    work = directory.with_name(directory.name + ".build")
    work.mkdir()
    try:
        dest = work / "ready"
        dest.mkdir()
        for left, right in PAIRS:
            for arm in (left, right):
                compile_arm(work, dest, arm)
            inspect(dest, left, right, pin)
        check_source(pin)
        manifest = {p.name: digest(p) for p in sorted(dest.iterdir())}
        (dest / "sealed.json").write_text(json.dumps(manifest, sort_keys=True, indent=2) + "\n")
        verify(dest)
        dest.rename(directory)
    finally:
        shutil.rmtree(work)


if __name__ == "__main__":
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("pin")
    a = p.parse_args()
    prepare(a.pin)
