#!/usr/bin/env python3
"""Judge a paired per-API release comparison (owner direction, 20 December 2026).

The §3.5 preflight times only the streaming reader. This judges every public decode API of a
release candidate against the last release, each API on its own, from one `ab run` in which
every arm is paired with the same arm built from the base release (`ARM@<base ab>`):

    python3 bench/release_apis.py judge RUNS.jsonl [--threads 10] [--rounds 12] [--json OUT]
        [--require-gain ARM[,ARM...]]

Each API is judged twice with `release_preflight.judge_runs`, the §3.5 rule unchanged
(PERFORMANCE-POLICY §2 rules 2-4: any Wikidata loss is a regression; a text loss is weighed by
the delegated envelope; secondary corpora by the 5%/10% trade-off rule; peak RSS by rule 4):

- on Wikidata x1, text and the secondary corpora;
- on Wikidata x4 alone, relabelled `wikidata`, so an x4 loss is a primary regression too, never
  a secondary trade-off.

PASS needs every API valid and passing in both, and every run of a corpus, of every arm and
build, the same output (byte parity). Every registered corpus (Wikidata x1 and x4, text, records,
random, pattern, onebyte, runs) is required for every API at the registered thread count, with
at least the registered rounds complete in both builds (owner amendment, 20 December 2026). Anything missing, incomplete or unreadable is VOID, never
a pass. The table reports each API's medians in both builds, so the release notes can say which
API gained what.

`--require-gain` (owner direction for 0.5.35, 21 December 2026;
docs/journal/2026-12-21-release-0535-apis-registration.md) adds one condition and changes nothing
else: each named arm's Wikidata x4 paired wall ratio must lie wholly below 1 (upper 95% bound
< 1). A valid run that otherwise passes but lacks a required gain is a FAIL, never a VOID, and
names the arm (`gain_failures`).

`--only` (0.5.43, docs/journal/2027-01-01-release-0543-inmem-registration.md) judges the named
arms alone, for a run that times only them. Each is judged by the same rule.
"""

from __future__ import annotations

import argparse
import json
import statistics
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import release_preflight  # noqa: E402

# (label, ab arm): the public API each arm calls (examples/ab.rs)
APIS: tuple[tuple[str, str], ...] = (
    ("decode_parallel (fresh buffer, whole output)", "mibz2-whole"),
    ("BzReader::parallel_in_memory, read", "mibz2-inmem"),
    ("BzReader::parallel_in_memory, lent (fill_buf)", "mibz2-inmem-lent"),
    ("BzReader::parallel (streaming), read", "mibz2"),
    ("BzReader::parallel (streaming), lent (fill_buf)", "mibz2-mem-lent"),
    ("file to file: streaming reader", "mibz2-file"),
    ("file to file: in-memory reader", "mibz2-file-inmem"),
    ("file to file: decode_parallel", "mibz2-file-whole"),
)
X4 = "wikidata-x4"
# Every registered corpus (docs/journal/2026-12-20-release-0534-apis-registration.md), required
# for every API at every registered thread count (owner amendment, 20 December 2026): a missing
# or incomplete cell anywhere makes the whole run VOID, never a pass.
REQUIRED_CORPORA = ("wikidata", X4, "text", "records", "random", "pattern", "onebyte", "runs")


def completeness(rows: list[dict], arm: str, base_arm: str | None, threads: tuple[int, ...],
                 rounds: int) -> list[str]:
    """Each (corpus, thread count) cell of one API: at least `rounds` rounds in which both the
    candidate and its base ran without an error; a problem line for each cell that falls short."""
    out = []
    for corpus in REQUIRED_CORPORA:
        for t in threads:
            done: dict[object, set] = {}
            for r in rows:
                if r.get("corpus") == corpus and r.get("threads") == t and not r.get("err") \
                        and r.get("arm") in (arm, base_arm):
                    done.setdefault(r.get("round"), set()).add(r["arm"])
            paired = sum(1 for v in done.values() if v == {arm, base_arm})
            if paired < rounds:
                out.append(f"{arm}: {corpus} at {t}T has {paired} complete paired round(s) of {rounds}")
    return out


def _rows(path: Path) -> tuple[list[dict], list[int]]:
    rows, bad = [], []
    for i, line in enumerate(path.read_text(encoding="utf-8").splitlines(), 1):
        if not line.strip():
            continue
        try:
            r = json.loads(line)
        except json.JSONDecodeError:
            bad.append(i)
            continue
        if isinstance(r, dict):
            rows.append(r)
        else:
            bad.append(i)
    return rows, bad


def _base_of(arm: str) -> str:
    return arm.split("@", 1)[0]


def _medians(rows: list[dict], arm: str, corpus: str, threads: int) -> dict | None:
    sel = [r for r in rows if r.get("arm") == arm and r.get("corpus") == corpus
           and r.get("threads") == threads and not r.get("err")]
    if not sel:
        return None
    wall = statistics.median(r["wall"] for r in sel)
    return {
        "wall_ms": wall * 1e3,
        "gbps": sel[0]["out"] / wall / 1e9,
        "rss_mb": statistics.median(r["rss_kb"] for r in sel) / 1024.0,
        "cpu_s": statistics.median(r["cpu"] for r in sel),
    }


def judge(rows: list[dict], *, threads: int, rounds: int, unreadable: list[int],
          require_gain: tuple[str, ...] = (), only: tuple[str, ...] = ()) -> dict:
    problems: list[str] = [f"unreadable line {i}" for i in unreadable]
    judged = tuple((label, arm) for label, arm in APIS if not only or arm in only)
    problems += [f"--only names no registered API arm: {x}" for x in only
                 if x not in {arm for _, arm in APIS}]
    # byte parity over every run of every arm and build, per corpus
    sigs: dict[str, set] = {}
    for r in rows:
        if r.get("err"):
            problems.append(f"run error: {r.get('arm')} {r.get('corpus')} round {r.get('round')}: {r['err']}")
            continue
        sigs.setdefault(str(r.get("corpus")), set()).add((r.get("hash"), r.get("out"), r.get("sha256")))
    for corpus, s in sorted(sigs.items()):
        if len(s) != 1:
            problems.append(f"byte parity failure on {corpus}: {len(s)} distinct outputs")
    for corpus in REQUIRED_CORPORA:
        if corpus not in sigs:
            problems.append(f"missing required corpus {corpus}")

    apis = []
    for label, arm in judged:
        mine = [r for r in rows if _base_of(str(r.get("arm"))) == arm]
        bases = sorted({r["arm"] for r in mine if r["arm"] != arm})
        entry = {"api": label, "arm": arm, "base_arm": bases[0] if len(bases) == 1 else None}
        if len(bases) != 1:
            problems.append(f"{arm}: expected exactly one base arm {arm}@..., found {len(bases)}")
            entry.update(valid=False, passed=False)
            apis.append(entry)
            continue
        gaps = completeness(rows, arm, entry["base_arm"], (threads,), rounds)
        problems.extend(gaps)
        kw = dict(candidate_arm=arm, base_arm_prefix=f"{arm}@", required_threads=(threads,),
                  min_rounds=rounds)
        main = release_preflight.judge_runs(
            [r for r in mine if r.get("corpus") != X4], required_primary=("wikidata", "text"), **kw)
        x4 = release_preflight.judge_runs(
            [dict(r, corpus="wikidata") for r in mine if r.get("corpus") == X4],
            required_primary=("wikidata",), **kw)
        entry["main"], entry["x4"] = main, x4
        entry["valid"] = main["valid"] and x4["valid"] and not gaps
        entry["passed"] = main["pass"] and x4["pass"]
        cells = {}
        for corpus in sorted({str(r.get("corpus")) for r in mine}):
            src = x4["cells"].get(f"wikidata:{threads}") if corpus == X4 else main["cells"].get(f"{corpus}:{threads}")
            cells[corpus] = {
                "candidate": _medians(rows, arm, corpus, threads),
                "base": _medians(rows, entry["base_arm"], corpus, threads),
                "ratio": src,
            }
        entry["cells"] = cells
        apis.append(entry)

    known = {arm for _, arm in judged}
    for arm in require_gain:
        if arm not in known:
            problems.append(f"--require-gain names no registered API arm: {arm}")
    gain_failures: list[str] = []
    for a in apis:
        if a["arm"] not in require_gain:
            continue
        r = (a.get("cells") or {}).get(X4, {}).get("ratio")
        if not r:
            gain_failures.append(f"{a['arm']}: no paired Wikidata x4 cell to show a gain")
        elif not r["wall_hi95"] < 1.0:
            gain_failures.append(
                f"{a['arm']}: Wikidata x4 wall {r['wall_ratio']:.4f} [{r['wall_lo95']:.4f}, "
                f"{r['wall_hi95']:.4f}] is not a gain beyond noise")
    valid = not problems and all(a.get("valid") for a in apis)
    passed = valid and all(a.get("passed") for a in apis) and not gain_failures
    return {
        "verdict": "PASS" if passed else ("FAIL" if valid else "VOID"),
        "threads": threads,
        "rounds": rounds,
        "problems": problems,
        "require_gain": list(require_gain),
        "gain_failures": gain_failures,
        "apis": apis,
    }


def _fmt_ratio(c: dict | None) -> str:
    if not c:
        return "-"
    return f"{c['wall_ratio']:.4f} [{c['wall_lo95']:.4f}, {c['wall_hi95']:.4f}]"


def report(res: dict) -> str:
    out = [f"VERDICT={res['verdict']} (threads={res['threads']}, rounds>={res['rounds']})"]
    out += [f"problem: {p}" for p in res["problems"]]
    if res.get("require_gain"):
        out.append(f"required Wikidata x4 gain: {', '.join(res['require_gain'])}")
    out += [f"gain failure: {g}" for g in res.get("gain_failures", [])]
    for a in res["apis"]:
        state = "PASS" if a.get("passed") else ("FAIL" if a.get("valid") else "VOID")
        out.append(f"\n## {a['api']} [{a['arm']}]: {state}")
        for part in ("main", "x4"):
            j = a.get(part) or {}
            for key in ("problems", "regressions", "secondary_failures", "memory_failures"):
                out += [f"  {part} {key}: {x}" for x in j.get(key, [])]
            out += [f"  {part} report: {x}" for x in j.get("primary_reports", []) + j.get("memory_reports", [])]
        out.append("  corpus        candidate ms   GB/s  |  base ms   GB/s  | wall ratio [95%]          rss ratio")
        for corpus, c in (a.get("cells") or {}).items():
            cd, bs, r = c["candidate"], c["base"], c["ratio"]
            if not (cd and bs):
                continue
            out.append(
                f"  {corpus:12s} {cd['wall_ms']:10.2f} {cd['gbps']:6.2f}  | {bs['wall_ms']:8.2f} {bs['gbps']:6.2f}  | "
                f"{_fmt_ratio(r):26s} {r['rss_ratio']:.4f}" if r else f"  {corpus:12s} (no paired cell)")
    return "\n".join(out)


def main(argv: list[str] | None = None) -> int:
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    sub = ap.add_subparsers(dest="cmd", required=True)
    j = sub.add_parser("judge")
    j.add_argument("runs", type=Path)
    j.add_argument("--threads", type=int, default=10)
    j.add_argument("--rounds", type=int, default=12)
    j.add_argument("--json", type=Path)
    j.add_argument("--require-gain", default="",
                   help="comma-separated API arms whose Wikidata x4 wall must be a gain beyond noise")
    j.add_argument("--only", default="", help="comma-separated API arms to judge (default: all)")
    a = ap.parse_args(argv)
    rows, bad = _rows(a.runs)
    need = tuple(x for x in a.require_gain.split(",") if x)
    only = tuple(x for x in a.only.split(",") if x)
    res = judge(rows, threads=a.threads, rounds=a.rounds, unreadable=bad, require_gain=need, only=only)
    if a.json:
        a.json.write_text(json.dumps(res, indent=1, sort_keys=True, default=str) + "\n", encoding="utf-8")
    print(report(res))
    return {"PASS": 0, "FAIL": 1, "VOID": 2}[res["verdict"]]


if __name__ == "__main__":
    sys.exit(main())
