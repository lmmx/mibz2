#!/usr/bin/env python3
"""Judge the fresh-buffer transfer test of `spell-inline-long` (owner direction, 20 December 2026,
item 4; registration docs/journal/2026-12-20-spell-long-fresh-registration.md).

P6/PB6 (the unified in-loop LONG copy in `spell_settle`, feature `spell-inline-long`) was kept on
the in-memory reader's recycled-buffer route. `decode_parallel` writes every block into a fresh
destination, so its first touch of each page is part of the decode. One `ab run` pairs the
default build (`mibz2-whole`) with the same source built with the flag (`mibz2-whole@<long ab>`),
nothing else different, at one thread count:

    python3 bench/spell_long_fresh.py judge RUNS.jsonl [--threads 10] [--rounds 12] [--json OUT]

Per corpus: the paired geometric-mean wall ratio long/default over rounds, with its two-sided
95% Student-t interval (release_preflight.paired_ratio_ci), and the median peak-RSS ratio.
The frozen verdict reads Wikidata x4 alone:

- TRANSFERS: the interval lies wholly below 1 (the flag is faster on fresh buffers);
- REVERSES: wholly above 1;
- NO TRANSFER: it contains 1.

wikidata-distinct (3,532 different blocks) and wikidata (x1) are reported beside it, each
classified the same way, and never change the verdict. VOID (exit 2): any run error, a
corpus whose outputs differ between runs, or a required corpus with fewer complete paired
rounds than asked. No verdict here promotes the flag to a default: that remains
PERFORMANCE-POLICY §§1-2c on the production gate.
"""

from __future__ import annotations

import argparse
import json
import re
import statistics
import subprocess
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
from release_preflight import paired_ratio_ci  # noqa: E402

ARM = "mibz2-whole"
DECIDING = "wikidata-x4"
CORPORA = (DECIDING, "wikidata-distinct", "wikidata")


def _rows(path: Path) -> tuple[list[dict], int]:
    rows, bad = [], 0
    for line in path.read_text(encoding="utf-8").splitlines():
        if not line.strip():
            continue
        try:
            r = json.loads(line)
        except json.JSONDecodeError:
            bad += 1
            continue
        if isinstance(r, dict):
            rows.append(r)
        else:
            bad += 1
    return rows, bad


def classify(lo: float, hi: float) -> str:
    if hi < 1:
        return "TRANSFERS"
    if lo > 1:
        return "REVERSES"
    return "NO TRANSFER"


def judge(rows: list[dict], threads: int, rounds: int, unreadable: int = 0) -> dict:
    problems: list[str] = []
    if unreadable:
        problems.append(f"{unreadable} unreadable line(s) in the runs")
    errs = [r for r in rows if r.get("err")]
    if errs:
        problems.append(
            f"{len(errs)} run(s) with an error, e.g. {errs[0].get('arm')} {errs[0].get('corpus')}: {errs[0]['err']}"
        )
    longs = sorted({r["arm"] for r in rows if str(r.get("arm", "")).startswith(ARM + "@")})
    if len(longs) != 1:
        problems.append(f"expected one flagged arm {ARM}@<ab>, found {longs or 'none'}")
    long_arm = longs[0] if len(longs) == 1 else None
    cells = {}
    for corpus in CORPORA:
        sel = [
            r
            for r in rows
            if r.get("corpus") == corpus and r.get("threads") == threads and not r.get("err")
        ]
        outs = {(r.get("hash"), r.get("out")) for r in sel}
        if len(outs) > 1:
            problems.append(f"{corpus}: outputs differ between runs ({len(outs)} distinct)")
        by_round: dict[int, dict[str, dict]] = {}
        for r in sel:
            if r.get("arm") in (ARM, long_arm):
                by_round.setdefault(r["round"], {})[r["arm"]] = r
        pairs = [
            (v[long_arm], v[ARM]) for _, v in sorted(by_round.items()) if ARM in v and long_arm in v
        ]
        if len(pairs) < rounds:
            problems.append(
                f"{corpus}: {len(pairs)} complete paired round(s) at {threads}T, {rounds} asked"
            )
            continue
        ratio, lo, hi = paired_ratio_ci(
            [a["wall"] for a, _ in pairs], [b["wall"] for _, b in pairs]
        )
        dwall = statistics.median(b["wall"] for _, b in pairs)
        lwall = statistics.median(a["wall"] for a, _ in pairs)
        out = pairs[0][1]["out"]
        cells[corpus] = {
            "rounds": len(pairs),
            "default_ms": dwall * 1e3,
            "long_ms": lwall * 1e3,
            "default_gbps": out / dwall / 1e9,
            "long_gbps": out / lwall / 1e9,
            "ratio": ratio,
            "lo": lo,
            "hi": hi,
            "class": classify(lo, hi),
            "rss_ratio": statistics.median(a["rss_kb"] for a, _ in pairs)
            / statistics.median(b["rss_kb"] for _, b in pairs),
        }
    if problems:
        verdict = "VOID"
    else:
        verdict = cells[DECIDING]["class"]
    return {
        "verdict": verdict,
        "problems": problems,
        "threads": threads,
        "cells": cells,
        "long_arm": long_arm,
    }


def report(j: dict) -> str:
    lines = [
        f"spell-inline-long on decode_parallel (fresh buffers), {j['threads']} threads: {j['verdict']}"
        f" (decided on {DECIDING} alone)",
        "",
        "| corpus | rounds | default ms (GB/s) | flag ms (GB/s) | flag/default wall [95%] | class | RSS ratio |",
        "|---|---|---|---|---|---|---|",
    ]
    for corpus, c in j["cells"].items():
        lines.append(
            f"| {corpus} | {c['rounds']} | {c['default_ms']:.2f} ({c['default_gbps']:.2f}) |"
            f" {c['long_ms']:.2f} ({c['long_gbps']:.2f}) | {c['ratio']:.4f} [{c['lo']:.4f}, {c['hi']:.4f}] |"
            f" {c['class']} | {c['rss_ratio']:.3f} |"
        )
    lines += [f"- {p}" for p in j["problems"]]
    return "\n".join(lines)


# Machine-code parity (PERFORMANCE-POLICY §4, a research comparison): both builds come from one
# worktree, one toolchain and one command, differing only in `--features spell-inline-long`.
# Confirmed from the disassembly before any result: the mibz2 code of the two builds uses the same
# instruction-set extensions, and the flagged build carries the long-word writer as compiled AVX2
# code (`spell_inline_long_avx2` holding %ymm instructions) while the default build does not.
EXTENSIONS = {
    "avx2": re.compile(r"%ymm"),
    "avx512": re.compile(r"%zmm"),
    "bmi2": re.compile(r"^\s*(shlx|shrx|sarx|bzhi|pdep|pext|rorx|mulx)\b", re.M),
    "bmi1": re.compile(r"^\s*(andn|blsr|blsi|blsmsk|bextr|tzcnt)\b", re.M),
    "pclmulqdq": re.compile(r"^\s*v?pclmul", re.M),
}
WRITER = "mibz2::open::out_tail_tour::spell_inline_long_avx2"


def mibz2_functions(disassembly: str) -> dict[str, str]:
    """`{demangled mibz2:: symbol: its instructions}` from `objdump -d -C --no-show-raw-insn`."""
    out: dict[str, list[str]] = {}
    cur = None
    for line in disassembly.splitlines():
        m = re.match(r"^[0-9a-f]+ <(.*)>:$", line)
        if m:
            cur = out.setdefault(m.group(1), []) if m.group(1).startswith("mibz2::") else None
        elif cur is not None and line.startswith(" "):
            cur.append(line.split(":", 1)[-1])
    return {k: "\n".join(v) for k, v in out.items()}


def machine_code(default: str, long: str) -> list[str]:
    """Problems with the two disassemblies (empty: parity confirmed)."""
    d, g = mibz2_functions(default), mibz2_functions(long)
    problems = []
    for name, rx in EXTENSIONS.items():
        a = any(rx.search(b) for b in d.values())
        b = any(rx.search(b) for b in g.values())
        if a != b:
            problems.append(
                f"{name} is used in the {'default' if a else 'flagged'} build's mibz2 code only"
            )
    if not d or not g:
        problems.append("a build has no mibz2:: symbols in its disassembly")
    if WRITER in d:
        problems.append(f"the default build contains {WRITER}")
    if WRITER not in g:
        problems.append(f"the flagged build has no {WRITER} symbol")
    elif not EXTENSIONS["avx2"].search(g[WRITER]):
        problems.append(f"the flagged build's {WRITER} has no AVX2 (%ymm) instruction")
    return problems


def main() -> int:
    ap = argparse.ArgumentParser(
        description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter
    )
    sub = ap.add_subparsers(dest="cmd", required=True)
    jp = sub.add_parser("judge")
    jp.add_argument("runs", type=Path)
    jp.add_argument("--threads", type=int, default=10)
    jp.add_argument("--rounds", type=int, default=12)
    jp.add_argument("--json", type=Path)
    mp = sub.add_parser("machine-code")
    mp.add_argument("default", type=Path)
    mp.add_argument("long", type=Path)
    mp.add_argument("out", type=Path)
    a = ap.parse_args()
    if a.cmd == "machine-code":
        a.out.mkdir(parents=True, exist_ok=True)
        dis = []
        for label, exe in (("default", a.default), ("long", a.long)):
            text = subprocess.run(
                ["objdump", "-d", "-C", "--no-show-raw-insn", str(exe)],
                check=True,
                capture_output=True,
                text=True,
            ).stdout
            (a.out / f"{label}.objdump.txt").write_text(text, encoding="utf-8")
            dis.append(text)
        problems = machine_code(*dis)
        verdict = "PARITY CONFIRMED" if not problems else "NOT CONFIRMED"
        text = "\n".join([f"machine code: {verdict}", *(f"- {p}" for p in problems)])
        (a.out / "machine-code.txt").write_text(text + "\n", encoding="utf-8")
        print(text)
        return 0 if not problems else 1
    rows, bad = _rows(a.runs)
    j = judge(rows, a.threads, a.rounds, bad)
    print(report(j))
    if a.json:
        a.json.write_text(json.dumps(j, indent=2) + "\n", encoding="utf-8")
    return 2 if j["verdict"] == "VOID" else 0


if __name__ == "__main__":
    sys.exit(main())
