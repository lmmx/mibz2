"""Run matched warm-input, fresh-reader comparisons on the single approved workstation."""

import csv
import os
from pathlib import Path
import random
import runpy
import shutil
import sys
import tempfile
import time

from source import D, P, compile_pair, module

helper = module("pressure", D / "i9/pressure.py")
check = helper.require
ROUTES = {"text": 56, "wiki": 107, "pattern": 112, "wikidata": 0, "phase": 88}
CELLS = [
    ("text", "w6"),
    ("text", "w10"),
    ("text", "10"),
    ("pattern", "w10"),
    ("phase", "w10"),
    ("wiki", "w10"),
    ("wiki", "w6"),
    ("wikidata", "10"),
    ("wikidata", "w10"),
]
ARMS = ("base", "aa", "strip")
N = 12


def run_scratch(s, smoke):
    """The default arm and both overlays were hashed against the VM binaries' inputs."""
    check(__debug__ and not sys.flags.optimize, "enable Python assertions")
    check(helper.capture("rustc", "-V").startswith("rustc 1.99.1 "), "toolchain")
    check(
        not os.environ.get("RUSTFLAGS") and not os.environ.get("CARGO_ENCODED_RUSTFLAGS"), "flags"
    )
    check(helper.capture("getconf", "CLK_TCK") == "100", "CPU clock")
    asm = compile_pair(s, helper)
    if smoke:
        labels = helper.inputs(s, True)
    else:
        # The original dated e ranges, with checks on both the raw and remuxed streams.
        helper.run("cargo", "build", "--locked", "--release", "--example", "windows")
        labels = corpora(s)
        src = s / "data/wiki.bz2"
        ref = src.with_suffix(".out")
        with ref.open("xb") as f:
            helper.run("lbzip2", "-dc", "-n2", src, stdout=f)
        hashes = {
            name: h
            for h, name in (
                l.split() for l in (D / "results/corpora.sha256").read_text().splitlines()
            )
        }
        for p in (src, ref):
            check(helper.digest(p) == hashes[p.name], "wrong " + p.name)
        labels = (*labels, "wiki")
    return asm, labels


def corpora(s):
    """Use the existing source of the five checksummed inputs, without fetching a PR ref."""
    mirror = s / "corpus" / "fallback-page-links"
    (mirror / "results").mkdir(parents=True)
    shutil.copyfile(D / "results/corpora.sha256", mirror / "results/corpora.sha256")
    windows = Path("enwiki-fallback-route/results/windows.tsv")
    (mirror.parent / windows).parent.mkdir(parents=True)
    shutil.copyfile(D.parent / windows, mirror.parent / windows)
    # This ancestor and #3923's first pin have identical top-level journal
    # Markdown. The compressed input hash is still mandatory.
    raw = (D / "inputs.py").read_text()
    old = "2d864b5a9e87aac31f36efa6333361f2b6b4a94a"
    check(raw.count(old) == 1, "input pin")
    text = raw.replace(old, "072076029f49f391239a95b3cc5a158778cdb207")
    # Network-free on an offline workstation with its twelve raw ranges mounted.
    # The common builder validates every SHA even when a local copy is used.
    text += """
import os
import shutil
copies = Path("corpora/enwiki-20261201")
if copies.exists() or os.environ.get("WORKSTATION_HOUSED") == "1":
    for i in range(12):
        path = copies / f"e{i:02d}"
        shutil.copyfile(path, out / path.name)
windows("wiki", "enwiki-fallback-route/results/windows.tsv")
"""
    (mirror / "inputs.py").write_text(text)
    helper.D = mirror
    return helper.inputs(s, False)


def reader(s, arm, label, w):
    """Measure a complete read with byte comparison and no dropped output."""
    ref = s / "data" / (label + ".out")
    p = helper.run(
        s / ("base" if arm == "aa" else arm),
        ref.with_suffix(".bz2"),
        w,
        str(ref.stat().st_size),
        ref,
        capture_output=True,
        text=True,
    )
    a = list(map(int, p.stdout.split()))
    check(len(a) == 6 and a[2] == ref.stat().st_size, "bad length")
    if w.startswith("w"):
        check(a[1] == int(w[1:]), "wrong number of workers")
    if arm != "strip-check":
        check(not p.stderr, "unexpected diagnostic")
    return a, p.stderr.splitlines()


def verify(s, labels, smoke):
    """Check activation and full output with the differential binary."""
    for label in labels:
        for w in sorted({w for name, w in CELLS if name == label}):
            a, lines = reader(s, "strip-check", label, w)
            want = ({"phase": 2, "text": 0} if smoke else ROUTES)[label]
            check(len(lines) == want and all(l.startswith("OK ") for l in lines), "route " + label)
            print("verified", label, w, a[1], a[2], len(lines), flush=True)
            if smoke:
                for arm in ("base", "strip"):
                    reader(s, arm, label, w)


def collect(s, out):
    """Balance each pair of rounds and keep every process observation."""
    gen = random.Random(154135)
    order = list(ARMS)
    with (out / "paired.tsv").open("x") as f:
        wr = csv.writer(f, delimiter="\t", lineterminator="\n")
        wr.writerow(
            "input request round position arm wall_ns threads bytes ticks faults rss_kib".split()
        )
        for label, w in CELLS:
            for i in range(N):
                if i % 2 == 0:
                    gen.shuffle(order)
                else:
                    order.reverse()
                for j, arm in enumerate(order):
                    time.sleep(1.5)
                    a, _ = reader(s, arm, label, w)
                    wr.writerow([label, w, i, j, arm, *a])
                    f.flush()


def main():
    """Exercise the generated inputs or run the single registered panel."""
    smoke = sys.argv[1:] == ["validate"]
    check(smoke or (len(sys.argv) == 3 and sys.argv[1] == "run"), "validate or run DIR")
    with tempfile.TemporaryDirectory() as path:
        scratch = Path(path)
        asm, labels = run_scratch(scratch, smoke)
        if smoke:
            print(asm)
            verify(scratch, labels, True)
        else:
            out = Path(sys.argv[2])
            (out / "kernels.txt").write_text(asm)
            verify(scratch, labels, False)
            sys.argv = ["unclocked.py", str(scratch)]
            runpy.run_path(str(P / "unclocked.py"))
            collect(scratch, out)


if __name__ == "__main__":
    main()
