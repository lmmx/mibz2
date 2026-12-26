#!/usr/bin/env python3
"""Identify which writer's attempt actually publishes the final Program."""

import argparse
from collections import Counter, deque
import subprocess
from itertools import product
from pathlib import Path

import inputs
import local
import read_s
import stage

FILES = [*inputs.PRIMARY, *inputs.GUARDS, "density"]


def marks(tree):
    """Insert only standalone safe observations. Deleting them recovers every source byte."""
    src = tree / "src"
    path = src / "placed/contiguous.rs"
    code = path.read_text()
    old = code

    def add(marker, event, before=False):
        nonlocal code
        msg = 'eprintln!("HANDOFF ' + event + ");"
        assert code.count(marker) == 1, marker
        at = code.index(marker)
        line = code.rindex("\n", 0, at) + 1 if before else code.index("\n", at + len(marker)) + 1
        code = code[:line] + msg + "\n" + code[line:]

    add(
        "for (i, (&bit, &level)) in bits.iter().zip(&decode.levels).enumerate() {",
        'block {i} {bit}"',
    )
    add(
        "let ptr = b.orig_ptr;",
        'input {} {} {}", b.syms.bytes.len(), b.syms.pos256.len(), b.max_len',
    )
    add("if b.max_len >= 65_536 {", 'front"')
    add(
        "if let Some(n) = runs::ranks::try_front(&b, &mut self.ranks, &mut s.rle, k) {",
        'queued {n} {} {}", self.ranks.m, self.ranks.runs',
    )
    add(
        "let n = runs::front_compact(&b, &mut s.runs, k).ok()?;",
        'ordinary {n} {}", s.runs.records().len()',
    )
    add("buf.pre.reserve(n.saturating_sub(buf.pre.len()));", 'uncaptured"', True)
    save(path, old, code)

    path = src / "open.rs"
    original = path.read_text()
    at = original.index("    pub(crate) fn try_program(")
    code = original[at:]
    add("let recs = runs.records();", 'try_old"')
    add("let built = self.open.construct_ranks(ranks, work, k.avx2);", 'try_rank"', True)
    save(path, original, original[:at] + code)

    path = src / "open/out_tail_tour/program.rs"
    original = path.read_text()
    start = original.index("    pub(in crate::open) fn capture(")
    end = original.index("    fn record(", start)
    code = original[start:end]
    add(
        "if m < N || m > n || n > 900_000 || root as usize >= m || !(1..=20).contains(&bits) {",
        'wired {n} {m} {root} {bits}"',
        True,
    )
    add(
        "if m < N || m > n || n > 900_000 || root as usize >= m || !(1..=20).contains(&bits) {",
        'shape"',
    )
    add("|| o.lens.len() > stop as usize\n        {", 'capacity"')
    add("let Some(end) = interval_rle::edited_length(o, n, m, root, bits) else {", 'length"')
    add("if end == 0 || end > 2 * n || o.lens.len() > stop as usize {", 'limit"')
    add(
        "self.record(&mut o.edges[..m], root, bits, stop, n, pages, scratch)?;",
        'record {end}"',
        True,
    )
    add("self.len = end;", 'published {end}"')
    save(path, original, original[:start] + code + original[end:])


def save(path, old, new):
    """Verify that the only change was addition of the designated logging lines."""
    assert old != new
    stripped = "".join(
        s for s in new.splitlines(keepends=True) if not s.startswith('eprintln!("HANDOFF ')
    )
    assert stripped == old
    path.write_text(new)


def build(root):
    """Stage and build both arms from the pinned, verified audit recipe."""
    for arm in local.ARMS:
        tree = root / "build" / f"audit-{arm}"
        stage.stage(tree, arm, "audit", stage.BASE)
        marks(tree)


def compile_all(root):
    """Compile separate binaries outside all earlier build directories."""
    out = root / "out"
    out.mkdir()
    for layout, arm in product(local.LAYOUTS, local.ARMS):
        print("build", layout, arm, flush=True)
        local.build(root / "build" / f"audit-{arm}", layout, "audit", out / f"build-{layout}-{arm}")


def trial(scratch, layout, arm):
    """Cross-check unaltered stdout for every block. Keep the order of decisions on stderr."""
    root = scratch / "capture"
    exe = local.driver(root, "audit", arm, layout)
    dest = root / "out" / f"{layout}-{arm}"
    dest.mkdir()
    for item in FILES:
        print("trace", layout, arm, item, flush=True)
        old = scratch / "density" if item == "density" else scratch
        enc = (
            old / "inputs/density.bz2"
            if item == "density"
            else inputs.compressed(stage.ROOT / "corpora", old / "guards", old / "inputs", item)
        )
        raw = old / "inputs" / f"{item}.raw"
        with (dest / item).open("x") as f, (dest / f"{item}.trace").open("x") as g:
            subprocess.run([exe, enc, raw], check=True, stdout=f, stderr=g)
        read_s.match(dest / item, old / "out" / f"blocks-{layout}" / f"{item}-{arm}")


def attempts(commands, row):
    """Recognize the exact control flow on one block, including any second attempt."""
    log = deque(commands)

    def next_is(name):
        return log and log[0][0] == name

    def need(name, n=0):
        tag, v = log.popleft()
        assert tag == name and len(v) == n, (tag, v, name, n)
        return v

    def result(label, n):
        need("try_" + label)
        if not next_is("wired"):
            return "unwired", None
        spec = need("wired", 4)
        assert spec[0] == n
        if next_is("record"):
            (want,) = need("record", 1)
            if not next_is("published"):
                return "record", spec
            assert need("published", 1) == (want,) == (row["len"],)
            return "published", spec
        tag = log[0][0]
        assert tag in ["shape", "capacity", "length", "limit"]
        need(tag)
        return tag, spec

    syms, side, maxlen = need("input", 3)
    assert maxlen == 100000 * row["level"] >= 65536 and 0 <= side <= syms
    rank = old = "-"
    first = second = None
    rn = None
    if next_is("front"):
        need("front")
        rank = "decline"
        if next_is("queued"):
            rn, m, _ = need("queued", 3)
            assert side == 0 and 0 < rn <= maxlen
            rank = "small"
            if rn >= 65536:
                rank, first = result("rank", rn)
                if first is not None:
                    assert first[1] == m == row["links"]
        if rank != "published":
            n, recs = need("ordinary", 2)
            assert 0 < n <= maxlen and recs >= 1
            if rn is not None:
                assert rn == n
            old = "small"
            if n >= 65536:
                old, second = result("old", n)
            if old != "published":
                need("uncaptured")
    assert not log
    assert (first is not None) == bool(row["ranks"])
    assert ("published" in (rank, old)) == (row["route"] == "program")
    return rank, old, first, second, syms


def trace(path):
    """Recover sequential groups. Accept no unrelated messages or missing first block."""
    groups = []
    for line in path.read_text().splitlines():
        tag, event, *args = line.split()
        assert tag == "HANDOFF"
        v = tuple(map(int, args))
        if event == "block":
            i, bit = v
            assert i == len(groups)
            groups.append((bit, []))
        else:
            groups[-1][1].append((event, v))
    return groups


def read(root, item):
    """Cross all four byte audits and traces, retaining the attempted and final routes."""
    out = root / "out"
    reference = out / "default-s" / f"{item}.trace"
    old = root.parent / "density" if item == "density" else root.parent
    for layout, arm in product(local.LAYOUTS, local.ARMS):
        folder = out / f"{layout}-{arm}"
        read_s.match(reference, folder / f"{item}.trace")
        read_s.match(folder / item, old / "out" / f"blocks-{layout}" / f"{item}-{arm}")
    rows = list(read_s.parse_blocks(out / "default-s" / item))
    observations = trace(reference)
    pairs = Counter()
    totals = Counter()
    discarded = Counter()
    ids = []
    for row, (bit, markers) in zip(rows, observations, strict=True):
        assert row["bit"] == bit
        rank, old, first, second, syms = attempts(markers, row)
        pairs[rank, old, row["route"]] += 1
        totals["blocks"] += 1
        totals["symbols"] += syms
        totals["direct_column"] += rank == "-"
        totals["front_declined"] += rank == "decline"
        totals["wired"] += first is not None
        totals["rank_capture"] += rank == "published"
        totals["ordinary_capture"] += old == "published"
        if first is not None and rank != "published":
            assert old != "-"
            ids.append(row["block"])
            discarded["blocks"] += 1
            discarded["symbols"] += syms
            discarded["rows"] += first[0]
            for field in ("len", "links", "bands", "aa", "recovered", "keys", "probes"):
                discarded[field] += row[field]
            discarded["length"] += rank == "length"
            discarded["second_capture_attempt"] += second is not None
            discarded["same_parameters"] += second == first
            discarded["same_failure"] += old == rank
            discarded["rescued"] += old == "published"
    print("trace", item, inputs.digest(reference))
    print("counts", item, *[f"{k}={v}" for k, v in sorted(totals.items())])
    for (rank, ordinary, route), n in sorted(pairs.items()):
        print("paths", item, rank, ordinary, route, n)
    print("discarded", item, *[f"{k}={v}" for k, v in sorted(discarded.items())] or ["none"])
    if ids:
        print("ids", item, *ids)
    return totals, discarded


def verify(root):
    """Test every published prediction. Keep negative evidence in the same record."""
    for item in FILES:
        t, d = read(root, item)

        def decision(name, ok):
            print("decision", item, name, "met" if ok else "miss")

        if item in ("wikidata", "wikidata-x4"):
            copies = 1 if item == "wikidata" else 4
            decision("first", t["rank_capture"] == 232 * copies)
            decision("ordinary", t["ordinary_capture"] == copies)
            decision("discard", d["blocks"] == 0)
        elif item in ("held-256", "wikidata-distinct"):
            decision("discard", d["blocks"] <= 12)
        elif item in inputs.GUARDS:
            decision("discard", d["blocks"] == 0)
        else:
            assert item == "density"
            decision("first", t["rank_capture"] == 40)
            decision("discard", d["blocks"] == 60)
            decision("second", d["second_capture_attempt"] >= 50)
            decision("length", d["length"] >= 30)
        decision("rescued", d["rescued"] == 0)


def main():
    """Use separate staging, compilation, tracing and evidence checks."""
    ap = argparse.ArgumentParser(description=__doc__)
    ap.add_argument("scratch", type=Path)
    ap.add_argument("phase", choices=["stage", "build", "trace", "verify"])
    ap.add_argument("--layouts", nargs="+", choices=local.LAYOUTS, default=local.LAYOUTS)
    ap.add_argument("--arms", nargs="+", choices=local.ARMS, default=local.ARMS)
    args = ap.parse_args()
    scratch = args.scratch.resolve()
    root = scratch / "capture"
    if args.phase == "stage":
        build(root)
    elif args.phase == "build":
        compile_all(root)
    elif args.phase == "trace":
        for layout, arm in product(args.layouts, args.arms):
            trial(scratch, layout, arm)
    else:
        verify(root)


if __name__ == "__main__":
    assert __debug__
    main()
