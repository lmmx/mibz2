#!/usr/bin/env python3
"""The Competitor comparison page's i9 results: a release beside the other bzip2 decoders.

    python3 docs/scripts/bench_competitors.py

Reads bench/competitors/*/ (bench/competitors.py readback) and bench/release-scaling/*/, and writes:

- docs/generated/competitors.md, included by the page: what was measured, and the matrix of
  mibz2 against the fastest other decoder, per output contract, corpus and worker count;
- docs/site/assets/competitors.json, read by competitors.js for the scaling chart, the ranked
  bars and the full table.

**One release at a time.** The newest release with a bench/competitors record, or, before there
is one, the newest that bench-release-scaling timed beside the lbzip2 program. Nothing from
another release, CPU, corpus file or output contract joins it. CI's runs are never read here.

**A figure** is the geometric mean over the rounds, with a 95% t-interval on the logs. mibz2
over a decoder is the geometric mean of their same-round ratios. Both of a ratio's sides always
come from one record. Where a campaign left out lbzip2 cells that bench-release-scaling already
had for the release, they join it only if mibz2's own figures in the two agree within AGREE.
"""

from __future__ import annotations

import html
import json
import math
from collections import defaultdict
from pathlib import Path

from bench_release_scaling import _version, ratio

ROOT = Path(__file__).resolve().parents[2]
CAMPAIGN = ROOT / "bench" / "competitors"
SCALING = ROOT / "bench" / "release-scaling"
OUT = ROOT / "docs" / "generated" / "competitors.md"
ASSET = ROOT / "docs" / "site" / "assets" / "competitors.json"
TREE = "https://github.com/lmmx/mibz2/tree/master"

AGREE = 0.03
CLEAR = 1.05  # a clear lead: the interval above 1 and at least 5% on average
US = "mibz2"
CONTRACTS = {"stream": "Streaming", "whole": "Whole output"}
CORPORA = {
    "wikidata": "Wikidata JSON",
    "text": "Source text",
    "records": "Binary records",
    "random": "Random bytes",
    "pattern": "7-byte pattern",
    "onebyte": "One byte repeated",
    "runs": "Random-length runs",
}
SINGLE = ("libbzip2", "libbz2-rs", "bz2ngrs", "bz2ng")
DECODERS = (US, "pbz2", "lbzip2", "indexed_bzip2", "fbz", "lbzip2-rs", *SINGLE)
# Said until the release has a bench/competitors record
NOTE = (
    '<p class="cp-note"><strong>Only lbzip2 has been timed beside mibz2 on this machine so far</strong>, streaming one '
    "file at eight worker counts. The other decoders, the other files and whole output are next, at every count from "
    "1 to 20. Until then they show as not run, "
    'and <a href="ci.md#competitors-on-ci">CI\'s runs</a> compare all ten decoders.</p>'
)
# Said until every test of the release's campaign is recorded
PARTIAL = (
    '<p class="cp-note"><strong>This comparison is still being measured.</strong> Tests marked not run, and '
    "decoders missing from a chart, are next. Until then, "
    '<a href="ci.md#competitors-on-ci">CI\'s runs</a> compare all ten decoders.</p>'
)
# The matrix's columns, where measured: all twenty would not fit. The bars offer every count.
COLUMNS = (1, 2, 4, 8, 10, 12, 16, 20)
NARROW = (1, 4, 10, 20)  # those a phone keeps


def read(d: Path) -> tuple[dict, list[dict]]:
    """A record's meta and its successful runs, in one shape for both kinds of record: `decoder`,
    `contract` and `secs` (the contract's own time)."""
    meta = json.loads((d / "meta.json").read_text())
    rows = [json.loads(x) for x in (d / "runs.jsonl").read_text().splitlines() if x.strip()]
    if "contract" in meta:
        rows = [{**r, "contract": meta["contract"], "secs": r[meta["time"]]} for r in rows]
    else:
        rows = [
            {**r, "decoder": r["arm"], "contract": "stream", "secs": r["wall"]}
            for r in rows
            if r["arm"] in (US, "lbzip2") and not r.get("err")
        ]
    return meta, [r for r in rows if r.get("termination", "success") == "success"]


def release_of(meta: dict) -> str:
    """The mibz2 release a record measured."""
    return meta["release"] if "release" in meta else meta["arms"].get(US, "")


def choose(campaign: Path, scaling: Path) -> tuple[str, list[Path], Path | None]:
    """The release to show, its campaign records, and its bench-release-scaling record."""

    def by_release(root: Path) -> dict[str, list[Path]]:
        found = defaultdict(list)
        for m in sorted(root.glob("*/meta.json")):
            meta = json.loads(m.read_text())
            if _version(release_of(meta)) and ("release" in meta or "lbzip2" in meta["arms"]):
                found[release_of(meta)].append(m.parent)
        return found

    ours, theirs = by_release(campaign), by_release(scaling)
    release = max(ours or theirs, key=_version)
    return release, ours.get(release, []), (theirs.get(release) or [None])[-1]


def interval(xs: list[float]) -> list[float] | None:
    r = ratio([math.log(x) for x in xs])
    return [float(f"{x:.5g}") for x in r] if r else None


def cells(rows: list[dict], source: str) -> dict[tuple, dict]:
    """(contract, corpus, workers) -> decoder -> its figures, mibz2's ratio over it included."""
    by = defaultdict(lambda: defaultdict(dict))
    for r in rows:
        by[r["contract"], r["corpus"], r["threads"]][r["decoder"]][r["round"]] = r
    out = {}
    for key, arms in by.items():
        if len({(r["out"], r["hash"]) for a in arms.values() for r in a.values()}) != 1:
            raise SystemExit(f"{source}: {key}: the decoders' output differs")
        ours = arms.get(US)
        if not ours:
            continue
        cell = out[key] = {}
        for d, rounds in arms.items():
            rs = list(rounds.values())
            gbps = interval([r["out"] / r["secs"] / 1e9 for r in rs])
            if gbps is None:
                continue
            cell[d] = {
                "gbps": gbps,
                "wall": interval([r["secs"] for r in rs]),
                "cpu": interval([r["cpu"] for r in rs]),
                "rss": interval([r["rss_kb"] / 1024 for r in rs]),
                "rounds": len(rs),
                "source": source,
            }
            if d != US:
                cell[d]["over"] = interval(
                    [rounds[i]["secs"] / ours[i]["secs"] for i in rounds if i in ours]
                )
    return out


def join(campaign: dict, earlier: dict) -> dict:
    """The campaign's cells, with the earlier record's where the campaign has none: the whole
    cell, or lbzip2 alone if mibz2 agrees between the two."""
    out = {k: dict(v) for k, v in campaign.items()}
    for key, cell in earlier.items():
        if key not in out:
            out[key] = cell
        elif "lbzip2" not in out[key] and "lbzip2" in cell:
            if abs(math.log(cell[US]["gbps"][0] / out[key][US]["gbps"][0])) <= math.log(1 + AGREE):
                out[key]["lbzip2"] = cell["lbzip2"]
    return out


def verdict(over: list[float]) -> str:
    """mibz2 against one decoder: pos or neg where the interval excludes no difference."""
    return "pos" if over[1] > 1 else "neg" if over[2] < 1 else "close"


def clear(over: list[float]) -> bool:
    return over[1] > 1 and over[0] >= CLEAR


def fastest_rival(cell: dict) -> str | None:
    rivals = [d for d in cell if d != US and cell[d].get("over")]
    return max(rivals, key=lambda d: cell[d]["gbps"][0]) if rivals else None


def percent(over: float) -> str:
    p = (over - 1) * 100
    text = f"{p:+.1f}" if abs(p) < 1 else f"{p:+,.0f}"
    return text.replace("-", "\u2212") + "%"


def size(n: int) -> str:
    return (
        f"{n / 1e9:.2f} GB"
        if n >= 1e9
        else f"{n / 1e6:.0f} MB"
        if n >= 1e7
        else f"{n / 1e6:.1f} MB"
    )


def build(campaign: Path = CAMPAIGN, scaling: Path = SCALING) -> dict:
    """Everything the page shows."""
    release, dirs, earlier = choose(campaign, scaling)
    metas, ours, sizes, versions = [], {}, {}, {US: release}
    for d in dirs:
        meta, rows = read(d)
        if metas and meta["cpu"] != metas[0]["cpu"]:
            raise SystemExit(f"{d.name}: another CPU than {metas[0]['name']}'s")
        metas.append({**meta, "dir": f"bench/competitors/{d.name}"})
        new = cells(rows, d.name)
        if clash := new.keys() & ours.keys():
            raise SystemExit(f"{d.name}: {sorted(clash)[0]} was already recorded for {release}")
        ours |= new
        sizes |= {r["corpus"]: r["out"] for r in rows}
        for name, v in meta["versions"].items():
            if versions.setdefault(name, v) != v:
                raise SystemExit(f"{d.name}: {name} {v}, but {versions[name]} in another record")
    if earlier:
        meta, rows = read(earlier)
        v = meta["arms"]["lbzip2"].split()[-1]
        file = meta["files"].get("wikidata", {}).get("sha256")
        same = all(
            m["cpu"] == meta["cpu"] and m["files"].get("wikidata", {}).get("sha256", file) == file
            for m in metas
        )
        if same and versions.setdefault("lbzip2", v) == v:
            joined = join(ours, cells(rows, earlier.name))
            used = any(
                c["source"] == earlier.name for cell in joined.values() for c in cell.values()
            )
            ours = joined
            if used:
                metas.append({**meta, "dir": f"bench/release-scaling/{earlier.name}"})
                sizes |= {r["corpus"]: r["out"] for r in rows}
    order = lambda d: DECODERS.index(d)  # noqa: E731
    data = {
        "schema": "competitors/1",
        "release": release,
        "us": US,
        "campaign": bool(dirs),
        "cpu": metas[0]["cpu"],
        "cores": metas[0]["cores"],
        "cpus": metas[0]["cpus"],
        "dates": sorted({m["date"] for m in metas}),
        "records": [m["dir"] for m in metas],
        "contracts": CONTRACTS,
        "single": list(SINGLE),
        "clear": CLEAR,
        "decoders": [{"id": d, "version": versions.get(d)} for d in DECODERS],
        "corpora": [
            {"id": c, "label": label, "size": size(sizes[c]) if c in sizes else None}
            for c, label in CORPORA.items()
        ],
        "cells": {},
    }
    for (contract, corpus, t), cell in sorted(ours.items()):
        data["cells"].setdefault(contract, {}).setdefault(corpus, {})[str(t)] = {
            d: cell[d] for d in sorted(cell, key=order)
        }
    return data


def cpu_name(cpu: str) -> str:
    return cpu.replace("(R)", "").replace("(TM)", "").replace(" CPU", "").split(" @")[0]


def day(iso: str) -> str:
    y, m, d = iso.split("-")
    months = "January February March April May June July August September October November December".split()
    return f"{int(d)} {months[int(m) - 1]} {y}"


def finished(data: dict) -> bool:
    """Whether every decoder is there in every test, at 1 worker, where all of them run."""
    return all(
        set(data["cells"].get(c, {}).get(f, {}).get("1", {})) == set(DECODERS)
        for c in data["contracts"]
        for f in CORPORA
    )


def matrix(data: dict) -> str:
    """The page's static part."""
    esc = html.escape
    got = data["cells"]
    counts = sorted({int(t) for c in got.values() for f in c.values() for t in f})
    cols = [t for t in COLUMNS if t in counts]
    wide = lambda t: "" if t in NARROW else " cp-wide"  # noqa: E731
    records = ", ".join(
        f'<a href="{TREE}/{r}">{"records" if i == 0 else "more"}</a>'
        for i, r in enumerate(data["records"])
    )
    used = {d for c in got.values() for f in c.values() for cell in f.values() for d in cell} - {US}
    rivals = [f"{d['id']} {d['version']}" for d in data["decoders"] if d["id"] in used]
    out = [
        '<div class="cp">',
        f'<p class="cp-source">mibz2 {esc(data["release"])} beside {esc(", ".join(rivals))} · {esc(cpu_name(data["cpu"]))}, {data["cores"]} cores, '
        f"{data['cpus']} threads · {' and '.join(map(day, data['dates']))} · {records}</p>",
        *([NOTE] if not data["campaign"] else [PARTIAL] if not finished(data) else []),
        '<h3 class="cp-title"><i class="cp-logo"></i>Scaling against alternatives</h3>',
        '<div id="i9-scaling" data-src="../assets/competitors.json">The scaling chart needs JavaScript. '
        "Its figures are in the records above.</div>",
        f'<div class="cp-matrix" style="--cols:{len(cols)};--narrow:{len([t for t in cols if t in NARROW])}" role="table" '
        f'aria-label="mibz2 {esc(data["release"])} against the fastest other decoder in each test">',
        '<div class="cp-mrow cp-mhead" role="row"><span role="columnheader"><span class="cp-sr">Test</span></span>',
    ]
    for t in cols:
        tests = [
            f[str(t)]
            for c in got.values()
            for f in c.values()
            if str(t) in f and fastest_rival(f[str(t)])
        ]
        leads = sum(clear(c[fastest_rival(c)]["over"]) for c in tests)
        pairs = [v["over"] for c in tests for d, v in c.items() if v.get("over")]
        tone = "pos" if leads * 2 > len(tests) else "neg" if leads * 2 < len(tests) else "close"
        out.append(
            f'<span role="columnheader" class="cp-col{wide(t)}"><a href="#i9-bars" data-workers="{t}"><b>{t} worker{"s" * (t > 1)}</b>'
            f'<strong class="cp-{tone}">{leads}/{len(tests)} clear lead{"s" * (len(tests) != 1)}</strong>'
            f"<small>{sum(map(clear, pairs))}/{len(pairs)} matched win{'s' * (len(pairs) != 1)}</small></a></span>"
        )
    out.append("</div>")
    for contract, title in data["contracts"].items():
        out.append(
            f'<div class="cp-mgroup" role="row"><span role="rowheader">{esc(title)}</span></div>'
        )
        for corpus in data["corpora"]:
            label = corpus["label"] + (f" {corpus['size']}" if corpus["size"] else "")
            out.append(
                f'<div class="cp-mrow" role="row"><span class="cp-mlabel" role="rowheader">{esc(label)}</span>'
            )
            row = got.get(contract, {}).get(corpus["id"], {})
            if not row:
                out.append('<span class="cp-cell cp-none cp-span" role="cell">not run</span></div>')
                continue
            for t in cols:
                cell = row.get(str(t), {})
                rival = fastest_rival(cell)
                if not rival:
                    out.append(f'<span class="cp-cell cp-none{wide(t)}" role="cell">not run</span>')
                    continue
                over = cell[rival]["over"]
                rank = 1 + sum(
                    v["gbps"][0] > cell[US]["gbps"][0] for d, v in cell.items() if d != US
                )
                shade = min(100, round(25 + 75 * abs(math.log2(over[0]))))
                out.append(
                    f'<span role="cell" class="cp-col{wide(t)}"><a class="cp-cell cp-{verdict(over)}" style="--a:{shade}%" href="#i9-bars" '
                    f'data-contract="{contract}" data-corpus="{corpus["id"]}" data-workers="{t}">'
                    f"<strong>{percent(over[0])}</strong><b>#{rank} / {len(cell)}</b>"
                    f'<small class="cp-{rival}"><i>vs </i>{rival}</small></a></span>'
                )
            out.append("</div>")
    return "\n".join([*out, "</div>", '<div id="i9-bars"></div>', "</div>", ""])


def main() -> None:
    data = build()
    OUT.parent.mkdir(parents=True, exist_ok=True)
    OUT.write_text(matrix(data))
    ASSET.write_text(json.dumps(data, separators=(",", ":"), allow_nan=False))
    n = sum(len(cell) for c in data["cells"].values() for f in c.values() for cell in f.values())
    print(f"competitors: mibz2 {data['release']}, {n} figures from {', '.join(data['records'])}")


if __name__ == "__main__":
    main()
