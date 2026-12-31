"""A release's resource ledger: the work its code does, counted without a clock (README.md).

Callgrind runs the release's own build on Wikidata x1 and counts, by stage, instructions, data reads
and writes, and the misses of a simulated i9-10900K first and second level (32 KiB of 8 ways, 256 KiB
of 4). At one thread every decoder stage's counts repeat exactly (the driver around them varies by a few
instructions). At ten the route shares blocks out as threads come,
and a block's front can be made in either of two loops, so each count is given as the two runs'
range. `files` names the sources each stage's code came from, which is what `recalibrate.py plan` tests
a later release against. A ledger is counts: it holds no price and no time.
"""

from __future__ import annotations

import collections
import concurrent.futures
import json
import os
import subprocess
from pathlib import Path

import attribute
import measure
import stages

EVENTS = {"instructions": ("Ir",), "reads": ("Dr",), "writes": ("Dw",), "l1_misses": ("D1mr", "D1mw"), "l2_misses": ("DLmr", "DLmw")}
# Two ledgers of one build differ by less: a tenth where threads share the blocks out as they come (the
# scan's loop had 21.9 M and 21.3 M instructions in two runs), nothing where the counts are exact
APART = {True: 0.01, False: 0.10}
AROUND = ("libc", "other_overhead")  # the driver's own clock reads and printing fall here
EXACT = ("instructions", "reads", "writes")
FILE = "x1"
READERS = ("stream", "memory")  # their hash is a decode of its own, so that one is counted and none timed
# Every mode codes the same symbols and inverts the same blocks once: a stage whose reads are this many
# times another mode's says the driver decoded more than once
ONCE = ("induction", 1.5)
CORES = 10


def profile(tree: Path, corpus: Path, mode: str, out: Path) -> tuple[dict[str, dict[str, int]], dict[str, list[str]]]:
    m = measure.PLAN["modes"][mode]
    exe = measure.exe(tree)
    cores = [str(CORES)] if m["threads"] > 1 else []
    r = subprocess.run(
        ["valgrind", "--tool=callgrind", "--dump-instr=yes", "--dump-line=no", "--cache-sim=yes",
         "--I1=32768,8,64", "--D1=32768,8,64", "--LL=262144,4,64", f"--callgrind-out-file={out}",
         str(exe), str(corpus), m["entry"], str(m["threads"]), "0" if m["entry"] in READERS else "1", str(measure.PLAN["files"][FILE]["out"]), *cores],
        capture_output=True, text=True,
    )
    if r.returncode:
        raise SystemExit(f"callgrind failed on {mode}: {r.stderr[-2000:]}")
    if json.loads(r.stdout.splitlines()[-1])["hash"] != measure.PLAN["files"][FILE]["hash"]:
        raise SystemExit(f"{mode}: the output under callgrind is not the pinned one")
    binary = attribute.Binary(exe, tree.resolve())
    events, own, other = attribute.callgrind(out, binary)
    index = {k: [events.index(e) for e in v] for k, v in EVENTS.items()}
    total: dict = collections.defaultdict(collections.Counter)
    for a, cost in own.items():
        for k, at in index.items():
            total[binary.stage_of[a][0]][k] += sum(cost[i] for i in at)
    for obj, cost in other.items():
        if obj.startswith("libc"):
            for k, at in index.items():
                total["libc"][k] += sum(cost[i] for i in at)
    return {s: dict(c) for s, c in total.items()}, attribute.files_by_stage(own, binary)


def make(tag: str, work: Path) -> dict:
    tree = measure.build(tag, work / "ledger-trees", "--cfg recal_machine")
    corpus = measure.corpora(work / "corpora", [FILE])[FILE]
    counts = measure.count(work, {FILE: corpus})
    if counts[FILE] != measure.PLAN["files"][FILE]["counts"]:
        raise SystemExit("the file's counts are not plan.json's")
    jobs = [(m, i) for m in measure.PLAN["modes"] for i in (0, 1)]
    with concurrent.futures.ThreadPoolExecutor(max(1, min(len(jobs), len(os.sched_getaffinity(0))))) as pool:
        got = dict(zip(jobs, pool.map(lambda j: profile(tree, corpus, j[0], work / f"callgrind-{j[0]}-{j[1]}.out"), jobs), strict=True))
    modes = {}
    for m in measure.PLAN["modes"]:
        (a, files), (b, more) = got[m, 0], got[m, 1]
        table = {}
        for s in stages.STAGES + ("unmapped",):
            if s in a or s in b:
                x, y = a.get(s, {}), b.get(s, {})
                table[s] = {k: sorted((x.get(k, 0), y.get(k, 0))) for k in EVENTS}
        decoder = sum(v["instructions"][1] for v in table.values())
        unmapped = table.pop("unmapped", {"instructions": [0, 0]})["instructions"][1]
        if unmapped > stages.UNMAPPED_LIMIT * decoder:
            raise SystemExit(f"{tag} {m}: {100 * unmapped / decoder:.1f}% of the instructions are in code that stages.py has no rule for")
        exact = all(v[k][0] == v[k][1] for s, v in table.items() if s not in AROUND for k in EXACT)
        modes[m] = {"exact": exact, "unmapped_instructions": unmapped, "stages": table,
                    "files": {s: attribute.with_includes(sorted({*files.get(s, []), *more.get(s, [])}), tree) for s in table}}
    if not modes["one"]["exact"]:
        raise SystemExit(f"{tag}: two runs at one thread counted different work")
    stage, limit = ONCE
    reads = {m: v["stages"][stage]["reads"][1] for m, v in modes.items()}
    if max(reads.values()) > limit * min(reads.values()):
        raise SystemExit(f"{tag}: {stage} reads {reads}: a mode decoded the file more than once")
    return {
        "schema": 1, "release": tag, "commit": measure.commit_of(tag), "file": FILE, "input": counts[FILE],
        "tools": {"rustc": measure.sh("rustc", f"+{measure.toolchain_of(tag)}", "-V").strip(), "valgrind": measure.sh("valgrind", "--version").strip()},
        "stages_sha256": measure.sha256(measure.HERE / "stages.py"),
        "modes": modes,
    }


def changed(old: dict, new: dict) -> dict[str, dict[str, list[float]]]:
    """By mode and stage, new over old instructions and first-level misses, where the ranges of the
    instructions are further apart than chance puts them: `APART` of the count."""
    out: dict = {}
    for m, now in new["modes"].items():
        then = old["modes"].get(m, {"stages": {}})["stages"]
        for s in sorted(set(now["stages"]) | set(then)):
            a = then.get(s, {k: [0, 0] for k in EVENTS})
            b = now["stages"].get(s, {k: [0, 0] for k in EVENTS})
            (a0, a1), (b0, b1) = a["instructions"], b["instructions"]
            if max(b0 - a1, a0 - b1) > APART[now["exact"]] * max(a1, b1):
                out.setdefault(m, {})[s] = [sum(b[k]) / sum(a[k]) if sum(a[k]) else None for k in ("instructions", "l1_misses")]
    return out
