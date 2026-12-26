#!/usr/bin/env python3
"""Reproduce the local code-generation, exactness and work checks. No timers."""
import argparse
import contextlib
import os
from pathlib import Path
import subprocess as sp

import codegen
import inputs
import stage

LAYOUTS = ["default", "jcc32"]
ARMS = ["base", "s"]
COUNTED = ["wikidata", "held-256"]
KINDS = {"bare": "public", "prof": "profile", "audit": "audit"}
JCC = "-C llvm-args=-x86-align-branch-boundary=32 -C llvm-args=-x86-align-branch=fused+jcc+jmp"


def rust(layout):
    env = {**os.environ, "RUSTUP_TOOLCHAIN": "1.99.1"}
    for k in ["RUSTFLAGS", "CARGO_ENCODED_RUSTFLAGS", "CARGO_TARGET_DIR", "CARGO_BUILD_TARGET_DIR"]:
        env.pop(k, None)
    if layout == "jcc32":
        env["RUSTFLAGS"] = JCC
    return env


def build(tree, layout, kind, log, test=False):
    with log.open("x") as f:
        cmd = ["cargo", "test" if test else "build", "--locked", "--offline", "--release",
               "--target-dir", f"target-{layout}", "-j", "1"]
        if test:
            cmd += ["--lib", "--", "--test-threads=2"]
        else:
            cmd += ["--example", "handoff"]
            if kind == "bare":
                cmd += ["--example", "ab"]
        sp.run(cmd, cwd=tree, stdout=f, stderr=sp.STDOUT, env=rust(layout), check=True)


def driver(root, kind, arm, layout, exe="handoff"):
    return root / "build" / f"{kind}-{arm}" / f"target-{layout}" / "release" / "examples" / exe


def disassemble(root, layout, kind):
    out = root / "out" / f"dis-{kind}-{layout}"
    out.mkdir()
    exe = "ab" if kind == "bare" else "handoff"
    paths = [driver(root, kind, a, layout, exe) for a in ARMS]
    with (out / "summary").open("x") as f, contextlib.redirect_stdout(f):
        codegen.pair(*paths, kind == "prof", out)


def collect(root, layout, arm, item, src, raw, debug):
    path = root / "out" / f"count-{layout}-{arm}-{item}"
    path.mkdir()
    valgrind = ["valgrind"]
    if debug:
        valgrind += [f"--extra-debuginfo-path={debug}"]
    cmd = valgrind + [
        "--tool=callgrind", "--branch-sim=yes", "--collect-atstart=no",
        "--toggle-collect=*handoff_wire*", f"--callgrind-out-file={path/'ir'}",
        f"--log-file={path/'trace'}", "--error-exitcode=77",
        driver(root, "prof", arm, layout), src, str(raw.stat().st_size)]
    with (path / "raw").open("xb") as f:
        sp.run(cmd, stdout=f, check=True)
    sp.run(["cmp", path / "raw", raw], check=True)
    if "handoff_wire" not in (path / "ir").read_text():
        raise RuntimeError(f"missing dynamic route in {path}")


def audit(root, layout, arm, item, src, raw):
    logs = root / "out" / f"blocks-{layout}"
    logs.mkdir(exist_ok=True)
    with (logs / f"{item}-{arm}").open("x") as f:
        sp.run([driver(root, "audit", arm, layout), src, raw], stdout=f, check=True)


def valid(root, layout, arm, item, src, raw):
    logs = root / "out" / f"valid-{layout}"
    logs.mkdir(exist_ok=True)
    modes = ["10", "force"]
    if item in inputs.PRIMARY:
        modes = ["1", "8", "10", "20", "force"]
    if item == "wikidata":
        modes += ["grow", "limit"]
    with (logs / f"{item}-{arm}").open("x") as f:
        sp.run([driver(root, "bare", arm, layout), "valid", src, raw, *modes],
               stdout=f, check=True)


def mutants(root, layout, arm):
    logs = root / "out" / f"errors-{layout}"
    logs.mkdir(exist_ok=True)
    with (logs / arm).open("x") as f:
        sp.run([driver(root, "bare", arm, layout), "mutants", root/"inputs"/"cases.bin",
                logs/f"{arm}.raw"], stdout=f, check=True)


def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("root", type=Path, help="private scratch with inputs/ and guards/")
    p.add_argument("phase", choices=["stage", "build", "dis", "lib", "audit", "mutants",
                                     "valid", "count"])
    p.add_argument("--layouts", nargs="+", choices=LAYOUTS, default=LAYOUTS)
    p.add_argument("--arms", nargs="+", choices=ARMS, default=ARMS)
    p.add_argument("--kinds", nargs="+", choices=list(KINDS), default=list(KINDS))
    p.add_argument("--items", nargs="+", choices=inputs.PRIMARY + inputs.GUARDS)
    p.add_argument("--corpora", type=Path, default=stage.ROOT / "corpora")
    p.add_argument("--debug", type=Path, help="optional extra Valgrind debuginfo path")
    a = p.parse_args()
    root = a.root.resolve()
    out = root / "out"
    out.mkdir(parents=True, exist_ok=True)
    if a.phase == "stage":
        for kind in a.kinds:
            for arm in a.arms:
                stage.stage(root/"build"/f"{kind}-{arm}", arm, KINDS[kind], stage.BASE)
        return
    for layout in a.layouts:
        if a.phase == "dis":
            for kind in a.kinds:
                if kind in ("bare", "prof"):
                    disassemble(root, layout, kind)
            continue
        for arm in a.arms:
            print(layout, arm, a.phase, flush=True)
            if a.phase == "build":
                for kind in a.kinds:
                    build(root/"build"/f"{kind}-{arm}", layout, kind,
                          out/f"{kind}-build-{layout}-{arm}")
            elif a.phase == "lib":
                build(root/"build"/f"bare-{arm}", layout, "bare",
                      out/f"lib-{layout}-{arm}", test=True)
            elif a.phase == "mutants":
                mutants(root, layout, arm)
            else:
                names = COUNTED if a.phase == "count" else inputs.PRIMARY + inputs.GUARDS
                for item in a.items or names:
                    if item not in names:
                        raise ValueError(item)
                    print(layout, arm, item, flush=True)
                    src = inputs.compressed(a.corpora, root/"guards", root/"inputs", item)
                    raw = root/"inputs"/f"{item}.raw"
                    if a.phase == "count":
                        collect(root, layout, arm, item, src, raw, a.debug)
                    elif a.phase == "audit":
                        audit(root, layout, arm, item, src, raw)
                    else:
                        valid(root, layout, arm, item, src, raw)


if __name__ == "__main__":
    main()
