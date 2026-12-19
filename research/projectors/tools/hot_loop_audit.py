#!/usr/bin/env python3
"""Assembly check of the shipped decoder's hot loops, on any commit: a per-function table of
stack references (spills), calls inside loops, partial store-forwarding hazards and values
stored and reloaded across iterations, from `projectors core` (static mode: no profile, so
innermost loops and no timing claims).

    hot_loop_audit.py [--rev REV] [--bin BIN] [--list FILE] [--markdown]

With --bin, audits that binary; otherwise builds `examples/bzcat` at REV (default HEAD) in a
throwaway worktree. Research tooling: it gates nothing.
"""

import argparse
import os
import subprocess
import sys
import tempfile
from pathlib import Path

HERE = Path(__file__).resolve().parent
CRATE = HERE.parent
REPO = CRATE.parent.parent


def build(rev):
    wt = Path(tempfile.mkdtemp(prefix="hot-loop-audit-"))
    subprocess.run(["git", "-C", str(REPO), "worktree", "add", "--detach", str(wt / "t"), rev], check=True, capture_output=True)
    env = dict(os.environ, CARGO_TARGET_DIR=str(REPO / "target" / "hot-loop-audit"))
    subprocess.run(["cargo", "build", "--release", "--example", "bzcat"], cwd=wt / "t", check=True, env=env, capture_output=True)
    subprocess.run(["git", "-C", str(REPO), "worktree", "remove", "--force", str(wt / "t")], capture_output=True)
    return str(REPO / "target" / "hot-loop-audit" / "release" / "examples" / "bzcat")


def projector():
    exe = CRATE / "target" / "release" / "projectors"
    subprocess.run(["cargo", "build", "--release", "--quiet"], cwd=CRATE, check=True)
    return str(exe)


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--rev", default="HEAD")
    ap.add_argument("--bin")
    ap.add_argument("--list", default=str(HERE / "hot_loops.txt"))
    ap.add_argument("--markdown", action="store_true")
    a = ap.parse_args()
    binary = a.bin or build(a.rev)
    exe = projector()
    rows = []
    for line in Path(a.list).read_text().splitlines():
        if not line.strip() or line.startswith("#"):
            continue
        stage, sym = line.split("\t", 1)
        r = subprocess.run([exe, "core", "--tsv", "--seq", "8", "--paths", "24", binary, sym], capture_output=True, text=True)
        if r.returncode != 0:
            rows.append((stage, sym, None))
            continue
        loops = [l.split("\t") for l in r.stdout.splitlines()[1:] if l.strip()]
        rows.append((stage, sym, loops))
    hdr = ["stage", "function", "loops", "func_rsp_refs", "loop_rsp_ld", "loop_rsp_st", "loop_calls", "partial_fwd", "reload_cross", "reload_same", "possible_partial"]
    out = []
    for stage, sym, loops in rows:
        if loops is None:
            out.append([stage, sym, "absent"] + ["-"] * 8)
            continue
        # columns of `projectors core --tsv`
        def tot(k):
            return sum(int(l[k]) for l in loops)
        func_rsp = loops[0][13] if loops else "0"
        out.append([stage, sym, str(len(loops)), func_rsp, str(tot(14)), str(tot(15)), str(tot(16)), str(tot(17)), str(tot(18)), str(tot(19)), str(tot(20))])
    if a.markdown:
        print("| " + " | ".join(hdr) + " |")
        print("|" + "---|" * len(hdr))
        for r in out:
            r = r[:]
            r[1] = f"`{r[1]}`"
            print("| " + " | ".join(r) + " |")
    else:
        print("\t".join(hdr))
        for r in out:
            print("\t".join(r))


if __name__ == "__main__":
    sys.exit(main())
