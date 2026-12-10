#!/usr/bin/env python3
"""Reproduce count attribution and paired elapsed diagnostics from retained raw evidence."""

import collections
import gzip
import importlib.util
import json
import math
import re
import statistics
import subprocess
import tempfile
from pathlib import Path

HERE = Path(__file__).resolve().parent
spec = importlib.util.spec_from_file_location("counts", HERE / "parse_callgrind.py")
counts = importlib.util.module_from_spec(spec)
spec.loader.exec_module(counts)
PINS = {
    "base": "265fda0fa1b6011afbb741360404b22ff3601e32",
    "candidate": "e347d8d4238e04210591acbfff691d804696d365",
}


def costs():
    """Group full-debug self costs by their pinned endpoint source function."""
    all_costs = {}
    for arm, pin in PINS.items():
        with tempfile.NamedTemporaryFile() as f:
            f.write(gzip.open(HERE / "results" / f"{arm}-full.callgrind.gz", "rb").read())
            f.flush()
            data = counts.parse(f.name)
        src = subprocess.check_output(
            ["git", "show", f"{pin}:src/open/endpoint.rs"], text=True
        ).splitlines()
        functions = []
        for i, line in enumerate(src):
            m = re.match(r"\s*(?:pub\([^)]*\) )?fn (\w+)", line)
            if m:
                functions.append((i + 1, m.group(1)))
        groups = collections.defaultdict(lambda: [0] * 3)
        for row in data["rows"]:
            if row["file"].endswith("/src/open/endpoint.rs"):
                n = row["line"]
                name = next((f for p, f in reversed(functions) if p <= n), "line_zero")
                for i, c in enumerate(row["cost"][:3]):
                    groups[name][i] += c
        all_costs[arm] = {"totals": data["totals"], "endpoint_source_self_costs": dict(groups)}
    return {
        "events": ["Ir", "Dr", "Dw", "I1mr", "D1mr", "D1mw", "ILmr", "DLmr", "DLmw"],
        "pins": PINS,
        "arms": all_costs,
        "limits": "Source attribution is not a phase timer. Shared helpers, stdlib lines and line-zero code cannot be assigned uniquely to a phase. Wiring lies outside induced_with.",
    }


def times():
    """Summarize the frozen paired rounds without dropping any observations."""
    rows = [json.loads(s) for s in (HERE / "results/phase-times.jsonl").read_text().splitlines()]
    rows = [r for r in rows if not r["warmup"]]
    assert len(rows) == 24 and len({(r["round"], r["arm"]) for r in rows}) == 24
    by = {(r["round"], r["arm"]): r for r in rows}
    output = {}
    for field in [
        "setup_ns",
        "elimination_ns",
        "bottom_ns",
        "dictionary_bands_ns",
        "wiring_ns",
        "induced_ns",
        "constructor_and_wire_ns",
        "decode_ms",
    ]:
        scale = 1 if field == "decode_ms" else 1e-6
        a = [by[(r, "base")][field] * scale for r in range(12)]
        b = [by[(r, "candidate")][field] * scale for r in range(12)]
        d = [y - x for x, y in zip(a, b)]
        logs = [math.log(y / x) for x, y in zip(a, b)]
        t = 2.2009851601
        margin = t * statistics.stdev(d) / math.sqrt(12)
        lm = t * statistics.stdev(logs) / math.sqrt(12)
        avg = statistics.mean(logs)
        output[field] = {
            "baseline_mean_ms": statistics.mean(a),
            "candidate_mean_ms": statistics.mean(b),
            "difference_ms": statistics.mean(d),
            "difference_95ci_ms": [statistics.mean(d) - margin, statistics.mean(d) + margin],
            "geometric_ratio": math.exp(avg),
            "ratio_95ci": [math.exp(avg - lm), math.exp(avg + lm)],
        }
    return {
        "pairs": 12,
        "method": "paired differences and log ratios, Student t df=11; single-thread shared-host exploratory elapsed intervals; lower-work STOP remains unchanged",
        "phases": output,
    }


if __name__ == "__main__":
    result = {"counts": costs()}
    if (HERE / "results/phase-times.jsonl").exists():
        result["times"] = times()
    print(json.dumps(result, indent=2))
