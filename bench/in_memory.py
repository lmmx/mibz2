#!/usr/bin/env python3
"""Records of the public in-memory reader for History's In-memory reader view.

`BzReader::parallel_in_memory` (0.5.27 on) against its matched reference, `BzReader::parallel`
over the same bytes in memory, each read through `Read` and lent through `fill_buf`. A record
is a directory under bench/release-in-memory/ holding `meta.json` and `cells.json`, one cell
per corpus and thread count:

    {"corpus", "threads", "bytes",
     "mbps": {"inmem", "inmem_lent", "mem", "mem_lent"},  # MB/s of output, median of rounds
     "change": {"read": [pct, lo, hi], "lent": [pct, lo, hi]},  # in-memory over reference wall
     "cpu_ratio": {"read", "lent"}, "rss_ratio": {"read", "lent"}}

Two sources give the same shape:

    python3 bench/in_memory.py import-screen BUNDLE_DIR OUT_DIR
        a frozen research screen's score.json (bench-pool-lent-bzreader's arms SH, SHL, IM, IML);
    python3 bench/in_memory.py record OUT_DIR --runs runs.jsonl --env env.json --release LABEL
        [--file NAME=PATH ...] [--note TEXT]
        a release run of ab's `mibz2-inmem`, `mibz2-inmem-lent`, `mibz2-mem` and `mibz2-mem-lent`
        arms (`just bench-release-in-memory`), each timed over `last_byte_s - read_s`: building
        the reader over input already in memory, decoding and delivering every byte.

Nothing here judges a change; the records are shown, never gated on.
"""

import argparse
import datetime as dt
import json
import os
import statistics
import sys
from collections import defaultdict
from pathlib import Path

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import coop_decoder as cd  # noqa: E402

ARMS = ("inmem", "inmem_lent", "mem", "mem_lent")
AB_ARM = {
    "mibz2-inmem": "inmem",
    "mibz2-inmem-lent": "inmem_lent",
    "mibz2-mem": "mem",
    "mibz2-mem-lent": "mem_lent",
}
SCREEN_ARM = {"IM": "inmem", "IML": "inmem_lent", "SH": "mem", "SHL": "mem_lent"}
PAIRS = {"read": ("inmem", "mem"), "lent": ("inmem_lent", "mem_lent")}
SCREEN_CORPUS = {"x1": "wikidata", "x4": "wikidata-x4", "text": "text"}


def _pct(r):
    return [round((x - 1) * 100, 2) for x in r]


def _order(cell):
    return (["wikidata", "wikidata-x4", "text"] + [cell["corpus"]]).index(cell["corpus"]), cell[
        "threads"
    ]


def import_screen(bundle: Path, out: Path) -> tuple:
    """A frozen bench-pool-lent-bzreader screen as an In-memory reader record."""
    score = json.loads((bundle / "score.json").read_text())
    prov = json.loads((bundle / "provenance.json").read_text())
    host = json.loads((bundle / "host.json").read_text()) if (bundle / "host.json").exists() else {}
    cells = []
    for key, c in score["summary"]["cells"].items():
        corpus_key, t = key.split("/")
        corpus = SCREEN_CORPUS[corpus_key]
        nbytes = prov["references"][corpus_key]["out"]
        arms = {SCREEN_ARM[a]: v for a, v in c["arms"].items() if a in SCREEN_ARM}
        cells.append(
            {
                "corpus": corpus,
                "threads": int(t[:-1]),
                "bytes": nbytes,
                "mbps": {a: round(nbytes / arms[a]["median_wall_s"] / 1e6, 1) for a in ARMS},
                "change": {
                    "read": _pct(c["ratios"]["IM/SH"]),
                    "lent": _pct(c["ratios"]["IML/SHL"]),
                },
                "cpu_ratio": {
                    "read": round(c["cpu_ratio_IM_SH"], 4),
                    "lent": round(c["cpu_ratio_IML_SHL"], 4),
                },
                "rss_ratio": {
                    "read": round(c["rss_ratio_IM_SH"], 4),
                    "lent": round(c["rss_ratio_IML_SHL"], 4),
                },
            }
        )
    cells.sort(key=_order)
    return cells, prov, host


def record_runs(rows: list[dict], names: dict[str, str]) -> list[dict]:
    """Cells from ab's in-memory arms' rows, paired by round within each corpus and thread count."""
    by = defaultdict(lambda: defaultdict(dict))  # (corpus, threads) -> arm -> round -> row
    for r in rows:
        arm = AB_ARM.get(r.get("arm"))
        if arm is None or r.get("err"):
            continue
        if r.get("last_byte_s") is None or r.get("read_s") is None:
            raise SystemExit(f"{r['arm']} round {r.get('round')}: no last_byte_s/read_s span")
        corpus = names.get(r["corpus"], r["corpus"])  # ab names a corpus by its file, less .bz2
        by[(corpus, r["threads"])][arm][r["round"]] = r
    cells = []
    for (corpus, t), arms in by.items():
        if set(arms) != set(ARMS):
            continue
        span = lambda r: r["last_byte_s"] - r["read_s"]  # noqa: E731
        nbytes = next(iter(arms["inmem"].values()))["out"]
        hashes = {r["hash"] for a in ARMS for r in arms[a].values()}
        if len(hashes) != 1:
            raise SystemExit(f"{corpus} {t}T: the arms' outputs differ")
        cell = {
            "corpus": corpus,
            "threads": t,
            "bytes": nbytes,
            "mbps": {
                a: round(statistics.median(r["out"] / span(r) / 1e6 for r in arms[a].values()), 1)
                for a in ARMS
            },
            "change": {},
            "cpu_ratio": {},
            "rss_ratio": {},
        }
        for name, (a, b) in PAIRS.items():
            rounds = sorted(set(arms[a]) & set(arms[b]))
            cell["change"][name] = _pct(
                cd.geo_ci([span(arms[a][k]) / span(arms[b][k]) for k in rounds])
            )
            if all(arms[x][k].get("cpu") for x in (a, b) for k in rounds):
                cell["cpu_ratio"][name] = round(
                    statistics.median(arms[a][k]["cpu"] for k in rounds)
                    / statistics.median(arms[b][k]["cpu"] for k in rounds),
                    4,
                )
            if all(arms[x][k].get("rss_kb") for x in (a, b) for k in rounds):
                cell["rss_ratio"][name] = round(
                    statistics.median(arms[a][k]["rss_kb"] for k in rounds)
                    / statistics.median(arms[b][k]["rss_kb"] for k in rounds),
                    4,
                )
        cells.append(cell)
    cells.sort(key=_order)
    return cells


def _slug(s: str) -> str:
    return "-".join("".join(c if c.isalnum() else " " for c in s.lower()).split())


def main(argv=None) -> int:
    p = argparse.ArgumentParser(
        description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter
    )
    sub = p.add_subparsers(dest="cmd", required=True)
    s = sub.add_parser("import-screen")
    s.add_argument("bundle", type=Path)
    s.add_argument("out", type=Path)
    s.add_argument("--release", required=True, help="the release that shipped the screened pin")
    s.add_argument("--evidence", required=True, help="BUNDLE_PATH SHA256 EVIDENCE_COMMIT", nargs=3)
    s.add_argument("--date", required=True)
    r = sub.add_parser("record")
    r.add_argument("out", type=Path)
    r.add_argument("--runs", type=Path, required=True)
    r.add_argument("--env", type=Path, required=True)
    r.add_argument("--lscpu", type=Path, required=True)
    r.add_argument("--release", required=True)
    r.add_argument("--file", action="append", default=[], help="NAME=PATH: a corpus's name")
    r.add_argument("--note", default="")
    a = p.parse_args(argv)
    if a.cmd == "import-screen":
        cells, prov, host = import_screen(a.bundle, a.out)
        outcome = json.loads((a.bundle / "score.json").read_text())["outcome"]
        meta = {
            "kind": "screen",
            "release": a.release,
            "date": a.date,
            "cpu": "Intel(R) Core(TM) i9-10900K CPU @ 3.70GHz",
            "cores": host.get("n_cores"),
            "cpus": host.get("n_cpus"),
            "rounds": prov["rounds"],
            "pin": prov["git"]["head"],
            "method": (
                "The frozen research screen bench-pool-lent-bzreader at the pin, one production build: each arm "
                "times building its reader over input already in memory, decoding and delivering every byte, "
                "to the last byte after the reader is dropped; every byte is checked against its SHA-256 "
                "outside the clock. Unpinned, a fresh process per run, rounds interleaved."
            ),
            "source": {
                "bundle": a.evidence[0],
                "sha256": a.evidence[1],
                "evidence_commit": a.evidence[2],
                "verdict": outcome.split(";")[0] + "; " + outcome.split(";")[1].strip(),
            },
            "milestone": {
                "corpus": "wikidata-x4",
                "threads": 10,
                "arm": "inmem_lent",
                "text": "6.30 GB/s through a public API (0.5.27)",
            },
        }
        name = f"{a.date}-{_slug(meta['cpu'])}-{a.release}-screen"
    else:
        rows = [json.loads(line) for line in a.runs.read_text().splitlines() if line.strip()]
        names = {
            Path(f.split("=", 1)[1]).name.removesuffix(".bz2"): f.split("=", 1)[0] for f in a.file
        }
        cells = record_runs(rows, names)
        env = json.loads(a.env.read_text())
        cpu = next(
            (
                line.split(":", 1)[1].strip()
                for line in a.lscpu.read_text().splitlines()
                if line.startswith("Model name:")
            ),
            "unknown",
        )
        meta = {
            "kind": "release",
            "release": a.release,
            "date": dt.date.today().isoformat(),
            "cpu": cpu,
            "cores": env.get("cores"),
            "cpus": env.get("cpus"),
            "rounds": max(r["round"] for r in rows) + 1,
            "method": a.note
            or (
                "One release build, its harness's in-memory arms paired round by round: each "
                "time is the reader's own span, building it over input already in memory and "
                "delivering every byte (ab's last_byte_s - read_s), every byte hashed as delivered."
            ),
        }
        name = f"{meta['date']}-{_slug(cpu)}-{a.release}"
    d = a.out / name
    d.mkdir(parents=True, exist_ok=True)
    (d / "meta.json").write_text(json.dumps(meta, indent=1) + "\n")
    (d / "cells.json").write_text(json.dumps(cells, indent=1) + "\n")
    print(d)
    return 0


if __name__ == "__main__":
    sys.exit(main())
