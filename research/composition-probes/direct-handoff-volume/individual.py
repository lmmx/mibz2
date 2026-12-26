#!/usr/bin/env python3
"""Split the existing wire count at function returns without restarting the guest."""

import argparse
import csv
import io
import re
import subprocess
from collections import Counter, defaultdict
from contextlib import redirect_stdout
from fractions import Fraction as F
from itertools import product
from pathlib import Path
from statistics import median

import density
import density_cost
import inputs
import ledger
import local
import profile_self
import read_s
import stage
from observer import ordered

ITEMS = ["density-H", "density-L", "density-M", "wikidata", "held-256"]


def toy(root):
    """The repeated wildcard fails to split the toy. Verify both termination records."""
    folder = root / "toy"
    reference = None
    for name, n in [("before", 0), ("after", 3)]:
        parts = sorted(folder.glob(f"{name}.[0-9]*"))
        assert len(parts) == n
        total = Counter()
        for i, file in enumerate([*parts, folder / name], 1):
            log = file.read_text().splitlines()
            assert f"part: {i}" in log
            expected = "--dump-after=profile_toy::handoff_wire" if i <= n else "Program termination"
            assert f"desc: Trigger: {expected}" in log
            (events,) = [read_s.vector(l.split()[1:]) for l in log if l.startswith("summary:")]
            (counts,) = [read_s.vector(l.split()[1:]) for l in log if l.startswith("totals:")]
            assert counts == events
            assert bool(events["Ir"]) == (i <= n or n == 0)
            if n and i > n:
                assert not any(events.values())
            print("toy", name, i, *[events[k] for k in read_s.EVENTS])
            total.update(events)
        trace = (folder / (name + ".log")).read_text()
        assert read_s.vector(re.search(r"Collected : ([0-9 ]+)", trace)[1].split()) == total
        if reference is not None:
            assert total == reference
        reference = total


def paths(root, name):
    """Read exactly the files used in the original single-worker collections."""
    data = root / "density" if name.startswith("density-") else root
    src = (
        data / "inputs" / (name + ".bz2")
        if data != root
        else inputs.compressed(stage.ROOT / "corpora", root / "guards", root / "inputs", name)
    )
    return src, data / "inputs" / (name + ".raw"), data / "out"


def collect(root, debug, phase):
    """Dump one part when the existing writer bracket returns. Verify the full stream."""
    split = phase != "collect"
    destname = {"collect": "individual", "parts": "parts", "restore": "restore"}[phase]
    source = root / "density" if phase == "restore" else root
    for name, layout, arm in product(
        ITEMS[:3] if phase == "restore" else ITEMS, local.LAYOUTS, local.ARMS
    ):
        print("profile", name, layout, arm, flush=True)
        src, raw, _ = paths(root, name)
        dest = root / destname / f"{name}-{layout}-{arm}"
        dest.mkdir(parents=True)
        cmd = ["valgrind"]
        if debug:
            cmd.append(f"--extra-debuginfo-path={debug}")
        cmd += [
            "--tool=callgrind",
            "--branch-sim=yes",
            "--collect-atstart=no",
            "--toggle-collect=*handoff_wire*",
            "--dump-after=*::handoff_wire" if split else "--dump-after=*handoff_wire*",
            f"--callgrind-out-file={dest / 'ir'}",
            f"--log-file={dest / 'trace'}",
            "--error-exitcode=77",
            local.driver(source, "prof", arm, layout),
            src,
            str(raw.stat().st_size),
        ]
        with subprocess.Popen(cmd, stdout=subprocess.PIPE) as p:
            check = subprocess.run(["cmp", "-", raw], stdin=p.stdout)
            p.stdout.close()
            status = p.wait()
            assert status == 0 and check.returncode == 0
        (dest / "output.sha").write_text(inputs.digest(raw) + "\n")


def part(file, number, arm, terminal=False):
    """Check a Callgrind part, allowing disabled edge traversals with zero event weight."""
    lines = file.read_text().splitlines()
    assert "creator: callgrind-3.24.0" in lines
    assert "positions: line" in lines and f"part: {number}" in lines
    assert "events: " + " ".join(read_s.EVENTS) in lines
    vals = []
    for field in ("summary:", "totals:"):
        (row,) = [l for l in lines if l.startswith(field)]
        vals.append(read_s.vector(row.split()[1:]))
    assert vals[0] == vals[1]
    summary = vals[0]
    if terminal:
        assert "desc: Trigger: Program termination" in lines and not any(summary.values())
        return
    assert "desc: Trigger: --dump-after=<mibz2::open::Kernel>::handoff_wire" in lines
    symbols = {}
    for line in lines:
        if m := re.match(r"c?fn=\((\d+)\) (.+)$", line):
            ident, name = m.groups()
            assert symbols.setdefault(ident, name) == name
    keys = (read_s.BOUNDARY, read_s.WIRE, read_s.OLD, read_s.PLAIN, read_s.SPARSE)
    active, unused = (read_s.OLD, read_s.PLAIN) if arm == "base" else (read_s.PLAIN, read_s.OLD)
    spans = defaultdict(Counter)
    calls = Counter()
    for i, line in enumerate(lines):
        if not (m := re.match(r"cfn=\((\d+)\)", line)):
            continue
        name = symbols[m[1]]
        for key in keys:
            if name.endswith(key):
                assert lines[i + 1].startswith("calls=")
                calls[key] += int(lines[i + 1].split()[0][6:])
                spans[key].update(read_s.vector(lines[i + 2].split()[1:]))
    assert calls[read_s.BOUNDARY] == calls[read_s.WIRE] == 1
    assert spans[read_s.BOUNDARY] == summary
    assert read_s.cost(spans[unused]) == 0 and calls[active] >= 1
    assert calls[read_s.SPARSE] == int(arm == "s")
    assert 0 < read_s.cost(spans[active]) <= read_s.cost(spans[read_s.WIRE])
    recovery = spans[read_s.SPARSE]
    assert read_s.cost(spans[read_s.WIRE]) + read_s.cost(recovery) <= read_s.cost(summary)
    return summary, recovery


def original_rows(root, name):
    """The one-worker driver takes plans in source order. Require one paired row per wire."""
    data, _, out = paths(root, name)
    key = "density" if name.startswith("density-") else name
    raw = list(read_s.parse_blocks(out / f"blocks-default/{key}-s"))
    rows = [r for r in raw if r["recovered"] and (name == key or density_cost.group(r) == name[-1])]
    n = {"wikidata": 232, "held-256": 193}[name] if key == name else density_cost.SIZES[name[-1]]
    assert len(rows) == n
    return rows


def activity(path):
    """Report inclusive allocation activity measured under the wire bracket."""
    lines = (path / "ir").read_text().splitlines()
    (call,) = [l for l in lines if l.startswith("cmd: ")]
    symbols = {}
    for line in lines:
        if m := re.match(r"c?fn=\((\d+)\) (.+)$", line):
            symbols[m[1]] = m[2]
    alloc = Counter()
    for i, line in enumerate(lines):
        m = re.match(r"cfn=\((\d+)\)", line)
        if m and symbols[m[1]].endswith("::finish_grow"):
            assert lines[i + 1].startswith("calls=")
            alloc.update(read_s.vector(lines[i + 2].split()[1:]))
    return call, alloc


def reconcile(folder, arm, n, command, target):
    """Each section must publish exactly the original or explicitly diagnosed alternate argv."""
    assert (folder / "output.sha").read_text().strip() == target
    assert {f.name for f in folder.glob("ir.*")} == {f"ir.{i}" for i in range(1, n + 1)}
    parts = []
    for i in range(1, n + 1):
        file = folder / f"ir.{i}"
        assert command in file.read_text().splitlines()
        parts.append(part(file, i, arm))
    part(folder / "ir", n + 1, arm, True)
    sums = []
    for j in (0, 1):
        total = Counter()
        for p in parts:
            total.update(p[j])
        sums.append(total)
    logged = read_s.vector(
        re.search(r"Collected : ([0-9 ]+)", (folder / "trace").read_text())[1].split()
    )
    assert logged == sums[0]
    return parts, tuple(sums)


def delta(v, w):
    """Original minus the shorter path, including any negative changes."""
    return tuple(v[k] - w[k] for k in read_s.EVENTS)


def events(root, name, layout, arm, n):
    """Never substitute a nearly equal profile for the matched invocation."""
    label = f"{name}-{layout}-{arm}"
    src, raw, out = paths(root, name)
    target = inputs.digest(raw)
    earlier = root / "individual" / label
    assert (earlier / "output.sha").read_text().strip() == target
    assert not list(earlier.glob("ir.*"))
    original = out / f"count-{layout}-{arm}-{name}"
    assert inputs.digest(original / "raw") == target
    with redirect_stdout(io.StringIO()):
        full = read_s.counters(original, arm, n)
        other = read_s.counters(earlier, arm, n)
    old, alloc = activity(original)
    short, second = activity(earlier)
    a = local.driver(out.parent, "prof", arm, layout)
    b = local.driver(root, "prof", arm, layout)
    assert a.samefile(b)
    source = Path(old.split()[2])
    assert source.samefile(src)
    assert old.split() == ["cmd:", str(a), str(source), str(raw.stat().st_size)]
    assert short.split() == ["cmd:", str(b), str(src), str(raw.stat().st_size)]
    d = delta(full[0], other[0])
    g = delta(alloc, second)
    print("argv", label, len(str(a)), len(str(b)), *d, "grow", *g, "allocator", d[:2] == g[:2])
    split = root / "parts" / label
    result, parts = reconcile(split, arm, n, short, target)
    if name.startswith("density-"):
        assert source == src and short != old and other == parts
        result, parts = reconcile(root / "restore" / label, arm, n, old, target)
        assert parts == full
    else:
        density.test(label + " argv", short == old)
        first = profile_self.self_events(original)
        for tag, dest, ref in [("alternate", earlier, other), ("split", split, parts)]:
            line = label + " " + tag
            last = profile_self.self_events(dest)
            assert first[0] == full[0] and last[0] == ref[0]
            locations, change = profile_self.explain(line, first, last)
            print("recovery", line, *delta(full[1], ref[1]))
            density.test(line + " exact", full == ref)
            density.test(line + " instruction", locations["Ir"] == 0)
            density.test(line + " misses", abs(change["Bcm"]) <= 4 and locations["Bcm"] <= 4)
    status = "reconciled" if parts == full else "diagnostic"
    print(status, label, n, *[parts[0][k] for k in read_s.EVENTS])
    return result


def justify_order():
    """A one-worker plan queue never assigns i+1 before i, even after output growth."""
    code = ledger.blob(stage.BASE, "src/placed/contiguous.rs").decode()
    ordered(
        code,
        "fn take(&self) -> Option<Work",
        "st.next < st.pending.len()",
        "let n = st.next;",
        "st.next += 1;",
        "Work::Plan(n,",
        "Work::Plan(i, mut buf)",
        "decoder.plan(data, bits[i], levels[i]",
    )
    ordered(
        (stage.HERE / "profile.rs").read_text(),
        "decode_direct_within(&data, 1,",
        "assert!(!refused);",
    )


def compare(name, rows, layout, base, trial, writer):
    """Retain every pair and report distributions and both sides of the saving."""
    label = f"{name} {layout}"
    for row, (b, _), (s, r) in zip(rows, base, trial, strict=True):
        writer.writerow(
            [
                name,
                layout,
                row["block"],
                row["route"],
                row["links"],
                row["bands"],
                row["aa"],
                row["keys"],
                row["baseline_keys"],
                *(v[k] for v in (b, s, r) for k in read_s.EVENTS),
            ]
        )
    out = {}
    for score, metric in [("Ir", lambda v: v["Ir"]), ("U", read_s.cost)]:
        pairs = [
            (r["block"], metric(b), metric(s))
            for r, (b, _), (s, _) in zip(rows, base, trial, strict=True)
        ]
        ratios = [F(y, x) for _, x, y in pairs]
        credit = [x - y for _, x, y in pairs]
        worse = {i for i, x, y in pairs if y >= x}
        worst = max(ratios)
        ids = [i for i, x, y in pairs if F(y, x) == worst]
        gain = sum(max(x, 0) for x in credit)
        debit = sum(max(-x, 0) for x in credit)
        net = sum(credit)
        assert gain - debit == net and net > 0
        top = F(sum(sorted(credit, reverse=True)[:10]), net)
        cheap = sum(r < F(85, 100) for r in ratios)
        print(
            "score",
            label,
            score,
            len(pairs),
            len(worse),
            gain,
            debit,
            net,
            *(f"{float(x):.8f}" for x in [min(ratios), median(ratios), worst, top]),
            cheap,
            "worst",
            *ids,
        )
        for i, x, y in pairs:
            if i in worse:
                print("nondecrease", label, score, i, x, y, y - x)
        tag = label + " " + score + " "
        if name == "density-H":
            density.test(tag + "ceiling", worst < F(13, 10))
            if score == "Ir":
                density.test(tag + "loss", worse)
        if name in ("density-L", "wikidata", "held-256"):
            density.test(tag + "no_loss", not worse)
        if score == "U" and name in ("wikidata", "held-256"):
            density.test(tag + "below_85", 10 * cheap >= 9 * len(ratios))
            density.test(tag + "concentration", top < F(1, 5))
        out[score] = worse
    return out


def verify(root, names):
    """Collect after verification of every arm, both argv cases and all event totals."""
    toy(root)
    justify_order()
    dest = root / "individual"
    filename = "paired.tsv" if names == ITEMS else "partial.tsv"
    with (dest / filename).open("w") as f:
        w = csv.writer(f, delimiter="\t", lineterminator="\n")
        w.writerow(
            [
                "input",
                "layout",
                "block",
                "route",
                "links",
                "bands",
                "aa",
                "keys",
                "baseline_keys",
                *(f"{v}_{k}" for v in ("base", "s", "recovery") for k in read_s.EVENTS),
            ]
        )
        print(
            "argv label original_length short_length",
            *read_s.EVENTS,
            "grow",
            *read_s.EVENTS,
            "allocator",
        )
        print(
            "score input layout field blocks nondecreases positive_savings increases net_saving min_ratio median_ratio max_ratio top10_fraction below_85 worst_blocks"
        )
        for name in names:
            rows = original_rows(root, name)
            decisions = []
            for layout in local.LAYOUTS:
                base, trial = [events(root, name, layout, a, len(rows)) for a in local.ARMS]
                decisions.append(compare(name, rows, layout, base, trial, w))
            for field in ("Ir", "U"):
                first, last = (d[field] for d in decisions)
                print(
                    "layouts",
                    name,
                    field,
                    "union",
                    len(first | last),
                    "intersection",
                    len(first & last),
                )
                if name == "density-H" and field == "U":
                    density.test(name + " charged_loss", first | last)
    print(filename, inputs.digest(dest / filename))


def main():
    """Collect from the staged trees after all original profiles are present."""
    ap = argparse.ArgumentParser(description=__doc__)
    ap.add_argument("scratch", type=Path)
    ap.add_argument("phase", choices=["collect", "parts", "restore", "check"])
    ap.add_argument("--debug", type=Path)
    ap.add_argument("--items", nargs="+", choices=ITEMS, default=ITEMS)
    a = ap.parse_args()
    root = a.scratch.resolve()
    if a.phase != "check":
        collect(root, a.debug, a.phase)
    else:
        verify(root, a.items)


if __name__ == "__main__":
    assert __debug__
    main()
