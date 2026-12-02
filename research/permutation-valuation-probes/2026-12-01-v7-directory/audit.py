#!/usr/bin/env python3
"""Independently audit immutable v7 repeats; this never runs a benchmark."""
import csv
import hashlib
import re
import statistics
import subprocess
from collections import defaultdict
from pathlib import Path

ROOT = Path(__file__).resolve().parents[3]
PIN = "10a0022c9179be1fb8b0400874b05d2e4ce780ea"
PROTOCOL = "4dfb4171c4843a224295f4aaf1a39b897127c31b"
IMPLEMENTATION = "0ed03c95d90edf36c3a5ee492519d8a379a9c647"
SOURCE = "research/permutation-constructor-probes/band-bipartite-f1a"


def git(*args):
    return subprocess.check_output(["git", *args], cwd=ROOT)


def source(path, pin=PIN):
    return git("show", f"{pin}:{SOURCE}/{path}")


assert source("protocol-v7.md") == source("protocol-v7.md", PROTOCOL)
subprocess.run(["git", "merge-base", "--is-ancestor", PROTOCOL, IMPLEMENTATION],
               cwd=ROOT, check=True)
assert not git("diff", IMPLEMENTATION, PIN, "--", f"{SOURCE}/src")
print("Protocol unchanged; protocol precedes implementation; source tree unchanged.")
print("Protocol SHA256:", hashlib.sha256(source("protocol-v7.md")).hexdigest())
phase_pass = cost_pass = scratch_pass = total_primary = total_rows = 0
for build in ("baseline", "native"):
    raw = source(f"data/v7/{build}.txt")
    print(f"{build} SHA256: {hashlib.sha256(raw).hexdigest()}")
    cells = defaultdict(dict)
    for row in csv.reader(raw.decode().splitlines()):
        if not row or row[0] != "RAW":
            continue
        _, label, mode, arm, repeat, *values = row
        fields = list(map(int, values))
        assert len(fields) == 9 and min(fields) >= 0
        key = (label, mode, arm)
        assert int(repeat) not in cells[key]
        # qdec (index 8) is already charged inside a constructor phase.
        cells[key][int(repeat)] = (fields[2] + fields[3], sum(fields[:7]),
                                   fields[7], sum(fields[:8]))
        total_rows += 1
    summaries = {}
    for section in raw.decode().split("=== ")[1:]:
        label, mode = re.match(r"(.+) \[(WARM|EVICT64)\]", section).groups()
        before_phases = section.split("RAW_HEADER", 1)[0]
        for line in before_phases.splitlines()[2:]:
            fields = re.sub(r"\(\s*([\d.]+)\.\.\s*([\d.]+)\)",
                            r"(\1..\2)", line).split()
            if not fields or not fields[0].startswith(("v6_", "v7_", "ctrl_")):
                continue
            arm = fields[0]
            summaries[label, mode, arm] = fields
            repeats = cells[label, mode, arm]
            assert set(repeats) == set(range(7 if "HELDOUT" in label else 5))
            med = [statistics.median(v[i] for v in repeats.values()) / 1e6
                   for i in range(4)]
            # Check all displayed C, E and paired C+E totals against raw data.
            assert all(abs(float(fields[j]) - med[i]) <= .00501
                       for j, i in ((1, 1), (2, 2), (3, 3)))
    assert len(cells) == len(summaries) == 50
    for (label, mode, arm), values in sorted(cells.items()):
        if "HELDOUT" not in label or arm not in ("v7_B2_compact", "v7_B4_lit_only"):
            continue
        old_arm = arm.replace("v7_", "v6_", 1)
        old = cells[label, mode, old_arm]
        med = [statistics.median(v[i] for v in values.values()) for i in range(4)]
        base = [statistics.median(v[i] for v in old.values()) for i in range(4)]
        current_metrics = summaries[label, mode, arm]
        old_metrics = summaries[label, mode, old_arm]
        # Visits, literal fraction, representation, edge bytes and one-use count agree.
        assert current_metrics[7:12] == old_metrics[7:12]
        p = med[0] * 100 <= base[0] * 95
        c = med[3] * 100 <= base[3] * 102
        s = float(current_metrics[12]) < float(old_metrics[12])
        phase_pass += p
        cost_pass += c
        scratch_pass += s
        total_primary += 1
        print(f"{build} {mode} {arm}: phase ratio={med[0]/base[0]:.6f}; "
              f"C+E ratio={med[3]/base[3]:.6f}; gates={p}/{c}/{s}; "
              f"scratch KiB={old_metrics[12]}->{current_metrics[12]}")
    parity = source(f"data/v7/parity-{build}.txt").decode()
    assert list(map(int, re.findall(r"parity: (\d+)", parity))) == [4310, 80, 80, 80]
print(f"Raw rows={total_rows}; displayed timing rows=100; primary cells={total_primary}")
print(f"Phase gate={phase_pass}/8; full-cost gate={cost_pass}/8; scratch gate={scratch_pass}/8")
assert (total_rows, total_primary, phase_pass, cost_pass, scratch_pass) == (580, 8, 1, 5, 8)
print("NO ESTABLISHED BENEFIT; scoped STOP preserved. No price or record established.")
