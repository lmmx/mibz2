#!/usr/bin/env python3
"""Turn the release-scaling runs (bench/release-scaling/*/, bench/release_scaling.py record) into the
History page's Release scaling view and tables.

    python3 docs/scripts/bench_release_scaling.py

Writes, for each run, newest first:

- docs/site/assets/release-scaling.json, read by the History page's hero (bench.js), which
  offers a Release scaling view only when a run is recorded: the machine, and per corpus each
  arm's throughput (MB/s of output, the median of its rounds) at each thread count, and its
  paired wall change against the reference arm;
- docs/generated/release-scaling.md, included by the History page: per corpus, each arm's
  median wall and, against the reference arm, the geometric mean of the rounds' paired wall
  ratios with its 95% interval. Arms whose outputs differ from the reference's are named.
  With no runs, it says none is recorded yet;
- docs/generated/latest-i9.md, included by the Benchmarks landing page: each API's newest
  figure at 10 threads, linked to its curves (latest_i9()).

The asset's `lineage` section is every release against every other, inferred from the
pairwise runs without re-running old releases (lineage()): lbzip2 is the same in every run,
so it is a fixed anchor. Per thread count, each release's log wall time relative to lbzip2 is
the inverse-variance weighted mean of its paired log ratios over the runs it appears in, and
any two releases compare as the difference of their figures. The chain of each run's direct
pair is kept as a cross-check, and a release measured in two runs gives a closure residual
(its two log ratios against lbzip2) as a drift diagnostic.
"""

import json
import math
import statistics
from collections import defaultdict
from pathlib import Path

import record_release_x4

ROOT = Path(__file__).resolve().parents[2]
RUNS = ROOT / "bench" / "release-scaling"
OUT = ROOT / "docs" / "generated" / "release-scaling.md"
ASSET = ROOT / "docs" / "site" / "assets" / "release-scaling.json"
# Whole-output decode_parallel (Python mibz2.decompress), recorded apart from the streaming reader:
# release scaling times BzReader::parallel only, so decode_parallel's changes need their own record
DP_RUNS = ROOT / "bench" / "release-decode-parallel"
DP_OUT = ROOT / "docs" / "generated" / "release-decode-parallel.md"
# The public in-memory reader (BzReader::parallel_in_memory, 0.5.27 on) against its matched
# reference (BzReader::parallel over the same bytes), recorded apart from both: bench/in_memory.py
IM_RUNS = ROOT / "bench" / "release-in-memory"
IM_OUT = ROOT / "docs" / "generated" / "release-in-memory.md"
# the Benchmarks landing page's tiles (index.md): the newest i9 record of each API
LATEST_OUT = ROOT / "docs" / "generated" / "latest-i9.md"
IM_ARMS = {"inmem_lent": "parallel_in_memory, lent", "inmem": "parallel_in_memory, Read",
           "mem_lent": "BzReader::parallel, lent", "mem": "BzReader::parallel, Read"}

# Student's t, two-sided 95%, by degrees of freedom (then the normal's 1.96)
T975 = [12.706, 4.303, 3.182, 2.776, 2.571, 2.447, 2.365, 2.306, 2.262, 2.228, 2.201,
        2.179, 2.160, 2.145, 2.131, 2.120, 2.110, 2.101, 2.093, 2.086, 2.080, 2.074,
        2.069, 2.064, 2.060, 2.056, 2.052, 2.048, 2.045, 2.042]


def t975(df: int) -> float:
    return T975[df - 1] if 1 <= df <= len(T975) else 1.96


def ratio(logs: list[float]) -> tuple[float, float, float] | None:
    """The geometric mean of paired ratios and its 95% interval, from their logs."""
    if len(logs) < 2:
        return None
    m = statistics.fmean(logs)
    hw = t975(len(logs) - 1) * statistics.stdev(logs) / math.sqrt(len(logs))
    return math.exp(m), math.exp(m - hw), math.exp(m + hw)


def fmt_change(r: tuple[float, float, float] | None) -> str:
    if r is None:
        return "–"
    est, lo, hi = ((x - 1) * 100 for x in r)
    mark = " **faster**" if hi < 0 else " **slower**" if lo > 0 else ""
    sign = lambda x: f"{x:+.1f}".replace("-", "\u2212")  # noqa: E731
    return f"{sign(est)}% ({sign(lo)}, {sign(hi)}){mark}"


def run_section(d: Path) -> str:
    meta = json.loads((d / "meta.json").read_text())
    rows = [json.loads(line) for line in (d / "runs.jsonl").read_text().splitlines() if line.strip()]
    rows = [r for r in rows if not r.get("err")]
    ref, labels = meta["ref"], meta["arms"]
    arms = [ref] + sorted(a for a in labels if a != ref)
    name = lambda a: labels.get(a, a)  # noqa: E731
    cores = f"{meta['cores']} cores, {meta['cpus']} threads" if meta.get("cores") else f"{meta.get('cpus')} CPUs"
    out = [f"### {meta['date']}: {meta.get('cpu') or meta.get('machine') or d.name}", ""]
    out.append(
        f"{cores} · {meta['rounds']} paired rounds · the reference arm is **{name(ref)}** · "
        f"[the records](https://github.com/lmmx/mibz2/tree/master/bench/release-scaling/{d.name})"
    )
    if meta.get("note"):
        out += ["", meta["note"]]
    by = defaultdict(lambda: defaultdict(list))  # (corpus, threads) -> arm -> [rows]
    for r in rows:
        by[(r["corpus"], r["threads"])][r["arm"]].append(r)
    for corpus in sorted({c for c, _ in by}):
        threads = sorted(t for c, t in by if c == corpus)
        out += ["", f"**`{corpus}`**", ""]
        head = "| threads | " + " | ".join(f"{name(a)} wall (median)" for a in arms) + " | " + " | ".join(
            f"{name(a)} against {name(ref)}" for a in arms[1:]) + " |"
        out += [head, "|" + "---:|" * (1 + 2 * len(arms) - 1)]
        mismatched = set()
        for t in threads:
            cell = by[(corpus, t)]
            walls = [f"{statistics.median(r['wall'] for r in cell[a]):.3f} s" if cell.get(a) else "–" for a in arms]
            refs = {r["round"]: r for r in cell.get(ref, [])}
            changes = []
            for a in arms[1:]:
                logs = [math.log(r["wall"] / refs[r["round"]]["wall"]) for r in cell.get(a, []) if r["round"] in refs]
                changes.append(fmt_change(ratio(logs)))
                if {r["hash"] for r in cell.get(a, [])} - {r["hash"] for r in refs.values()}:
                    mismatched.add(name(a))
            out.append(f"| {t} | " + " | ".join(walls) + " | " + " | ".join(changes) + " |")
        out += ["", "Every arm's output was the same bytes as the reference's." if not mismatched
                else f"**Different output from the reference:** {', '.join(sorted(mismatched))}."]
    return "\n".join(out)


def run_data(d: Path) -> dict:
    """One run for the hero: the machine, and per corpus each arm's MB/s and change."""
    meta = json.loads((d / "meta.json").read_text())
    rows = [json.loads(line) for line in (d / "runs.jsonl").read_text().splitlines() if line.strip()]
    rows = [r for r in rows if not r.get("err")]
    ref, labels = meta["ref"], meta["arms"]
    arms = [ref] + sorted(a for a in labels if a != ref)
    by = defaultdict(lambda: defaultdict(list))
    for r in rows:
        by[(r["corpus"], r["threads"])][r["arm"]].append(r)
    corpora = {}
    for corpus in sorted({c for c, _ in by}):
        threads = sorted(t for c, t in by if c == corpus)
        mbps, change, same = {}, {}, True
        for a in arms:
            mbps[labels[a]] = {}
            change[labels[a]] = {}
            for t in threads:
                cell = by[(corpus, t)]
                if not cell.get(a):
                    continue
                mbps[labels[a]][t] = round(statistics.median(r["out"] / r["wall"] / 1e6 for r in cell[a]), 1)
                refs = {r["round"]: r for r in cell.get(ref, [])}
                if a != ref:
                    logs = [math.log(r["wall"] / refs[r["round"]]["wall"]) for r in cell[a] if r["round"] in refs]
                    rr = ratio(logs)
                    if rr:
                        change[labels[a]][t] = [round((x - 1) * 100, 2) for x in rr]
                    if {r["hash"] for r in cell[a]} - {r["hash"] for r in refs.values()}:
                        same = False
        corpora[corpus] = {"threads": threads, "mbps": mbps, "change": change, "same_bytes": same}
    return {
        "id": d.name, "date": meta["date"], "cpu": meta.get("cpu") or meta.get("machine") or d.name,
        "cores": meta.get("cores"), "cpus": meta.get("cpus"), "rounds": meta["rounds"],
        "ref": labels[ref], "arms": [labels[a] for a in arms], "note": meta.get("note"),
        "corpora": corpora,
    }


def _version(v: str) -> tuple[int, ...] | None:
    parts = v.split(".")
    return tuple(int(x) for x in parts) if len(parts) == 3 and all(x.isdigit() for x in parts) else None


def newest_first(dirs: list[Path]) -> list[Path]:
    """Runs newest first: by the release measured, as a version, then by the recorded date.

    Not by directory name: on one date, "…-0.5.9" sorts after "…-0.5.10" as text, which put
    0.5.9's run at the top once 0.5.10's was recorded the same day. Not by date first either:
    a run recovered after its release's successor was recorded (0.5.29's, recorded on 16
    December after 0.5.30's on the 15th) would be shown first and displace the newest release.
    """
    def key(d: Path) -> tuple:
        meta = json.loads((d / "meta.json").read_text())
        ref = meta.get("arms", {}).get(meta.get("ref"), "")
        return (_version(ref) or (), meta.get("date", ""), d.name)
    return sorted(dirs, key=key, reverse=True)


def _mean_var(logs: list[float]) -> tuple[float, float] | None:
    """A paired log ratio's mean over the rounds, and that mean's variance (var/rounds)."""
    if len(logs) < 2:
        return None
    return statistics.fmean(logs), statistics.variance(logs) / len(logs)


def lineage(dirs: list[Path]) -> list[dict]:
    """Every release against every other, from the pairwise runs, per machine and corpus.

    A run has three arms: the new release (the reference arm), the release before it, and an
    anchor that is not a release (lbzip2), the same in every run of a group. Per thread count
    and run, each release gives the mean over the rounds of its paired log(wall/anchor wall)
    and that mean's variance. A release's fitted figure x is the inverse-variance weighted
    mean of its observations (two for a release measured in two runs), with variance v, one
    over the summed weights. Two releases a and b compare as exp(x_a - x_b) with variance
    v_a + v_b: conservative where both come from one run, whose shared anchor rounds make
    their errors positively correlated. The interval uses Student's t on one run's rounds.

    The cross-check is the chain: per thread, the cumulative sum of each run's direct mean
    log(old wall/new wall) from the oldest release, with its summed variances. The drift
    diagnostic is the closure residual: a release measured in two runs, its log ratio
    against the anchor in the later run minus that in the earlier one, with its standard
    error. Runs on different machines, corpora or anchors are never combined.
    """
    groups = defaultdict(list)  # (cpu, corpus, anchor) -> [run]
    for d in sorted(dirs):
        meta = json.loads((d / "meta.json").read_text())
        labels, ref = meta["arms"], meta["ref"]
        new = labels[ref]
        olds = [a for a in labels if a != ref and _version(labels[a])]
        anchors = [a for a in labels if a != ref and not _version(labels[a])]
        if not _version(new) or len(olds) != 1 or len(anchors) != 1:
            continue
        old, anchor = olds[0], anchors[0]
        rows = [json.loads(line) for line in (d / "runs.jsonl").read_text().splitlines() if line.strip()]
        rows = [r for r in rows if not r.get("err")]
        cells = defaultdict(dict)  # (corpus, threads, round) -> arm -> row
        for r in rows:
            cells[(r["corpus"], r["threads"], r["round"])][r["arm"]] = r
        cpu = meta.get("cpu") or meta.get("machine") or d.name
        for corpus in sorted({k[0] for k in cells}):
            per_t = {}
            for t in sorted({k[1] for k in cells if k[0] == corpus}):
                rounds = [c for k, c in cells.items() if k[0] == corpus and k[1] == t and {ref, old, anchor} <= c.keys()]
                lw = lambda a, b: [math.log(c[a]["wall"] / c[b]["wall"]) for c in rounds]  # noqa: E731
                obs = {"new": _mean_var(lw(ref, anchor)), "old": _mean_var(lw(old, anchor)), "link": _mean_var(lw(old, ref))}
                if None in obs.values():
                    continue
                obs["anchor_mbps"] = math.exp(statistics.fmean(math.log(c[anchor]["out"] / c[anchor]["wall"] / 1e6) for c in rounds))
                per_t[t] = obs
            if per_t:
                groups[(cpu, corpus, labels[anchor])].append(
                    {"id": d.name, "date": meta["date"], "new": new, "old": labels[old], "rounds": meta["rounds"], "t": per_t})
    out = []
    for (cpu, corpus, anchor), runs in groups.items():
        releases = sorted({r["new"] for r in runs} | {r["old"] for r in runs}, key=_version)
        if len(releases) < 3:
            continue
        runs.sort(key=lambda r: (_version(r["new"]), r["date"]))
        newest = runs[-1]
        tc = t975(min(r["rounds"] for r in runs) - 1)
        threads = sorted({t for r in runs for t in r["t"]})
        per = {}
        for t in threads:
            obs = defaultdict(list)  # release -> [(run, mean, var)]
            for r in runs:
                if t in r["t"]:
                    obs[r["new"]].append((r["id"], *r["t"][t]["new"]))
                    obs[r["old"]].append((r["id"], *r["t"][t]["old"]))
            x, v = [], []
            for rel in releases:
                o = obs.get(rel)
                if not o:
                    x.append(None), v.append(None)
                    continue
                w = sum(1 / ov for _, _, ov in o)
                x.append(round(sum(m / ov for _, m, ov in o) / w, 6))
                v.append(round(1 / w, 9))
            # the chain from the oldest release, through each run's direct pair
            chain, cv, acc, accv = [0.0], [0.0], 0.0, 0.0
            for a, b in zip(releases, releases[1:]):
                link = next((r["t"][t]["link"] for r in runs if r["old"] == a and r["new"] == b and t in r["t"]), None)
                if link is None or acc is None:
                    acc = accv = None
                else:
                    acc, accv = acc + link[0], accv + link[1]
                chain.append(None if acc is None else round(acc, 6))
                cv.append(None if accv is None else round(accv, 9))
            closure = []
            for rel in releases:
                o = sorted(obs.get(rel, []), key=lambda ob: next(i for i, r in enumerate(runs) if r["id"] == ob[0]))
                if len(o) == 2:
                    d, se = o[1][1] - o[0][1], math.sqrt(o[0][2] + o[1][2])
                    closure.append({"release": rel, "runs": [o[0][0], o[1][0]], "d": round(d, 6), "se": round(se, 6)})
            per[str(t)] = {
                "x": x, "v": v, "n": [len(obs.get(rel, [])) for rel in releases],
                "chain": chain, "chain_v": cv, "closure": closure,
                "anchor_mbps": round(newest["t"][t]["anchor_mbps"], 1) if t in newest["t"] else None,
            }
        out.append({
            "cpu": cpu, "corpus": corpus, "anchor": anchor, "releases": releases, "threads": threads,
            "t975": tc, "newest_run": newest["id"],
            "runs": [{"id": r["id"], "date": r["date"], "new": r["new"], "old": r["old"]} for r in runs],
            "per_thread": per,
        })
    # the newest run's machine first
    out.sort(key=lambda g: max(r["date"] for r in g["runs"]), reverse=True)
    return out


def dp_section(d: Path) -> str:
    """One recorded whole-output decode_parallel comparison as a Markdown section (either shape)."""
    r = dp_data(d)
    new, old = r["new"], r["old"]
    src = r["source"]
    meta = json.loads((d / "meta.json").read_text())
    view = meta.get("view") or "Whole-output decode_parallel (Python mibz2.decompress)"
    lines = [f"### {new} against {old}: whole-output `decode_parallel`, {r['date']}, {r['cpu']}", ""]
    tail = ""
    if src:
        tail = f" Evidence: `{src['bundle']}` (sha256 `{src['sha256'][:12]}…`)"
        if meta.get("source", {}).get("scorer"):
            tail += f", scored by `{meta['source']['scorer']}`"
        tail += f"; its frozen verdict: {src['verdict']}." if src.get("verdict") else "."
    lines.append(f"{view}. {r['method']}{tail}")
    for corpus, c in r["corpora"].items():
        size = f" ({c['bytes']:,} bytes of output)" if c.get("bytes") else ""
        lines += ["", f"**{corpus}**{size}", "",
                  f"| threads | {old} MB/s | {new} MB/s | {new} wall over {old} (95% interval) | peak memory |",
                  "|--:|--:|--:|--:|--:|"]
        for t in c["threads"]:
            k = str(t)
            ch = c["change"].get(k)
            rss = c["rss_delta_mib"].get(k)
            lines.append(f"| {t} | {c['mbps'][old].get(k, 0):,.0f} | {c['mbps'][new].get(k, 0):,.0f} | "
                         f"{fmt_change(tuple(1 + x / 100 for x in ch) if ch else None)} | "
                         f"{'–' if rss is None else f'{rss:+.1f} MiB'} |".replace("| -", "| \u2212"))
    return "\n".join(lines)


def dp_main() -> int:
    dirs = dp_records()
    DP_OUT.parent.mkdir(parents=True, exist_ok=True)
    DP_OUT.write_text("\n\n".join(dp_section(d) for d in dirs) + "\n" if dirs
                      else "No whole-output decode_parallel comparison is recorded yet.\n")
    return len(dirs)


def _pct(r: tuple[float, float, float] | list[float] | None) -> list[float] | None:
    return [round((x - 1) * 100, 2) for x in r] if r else None


def _corpus_order(c: str) -> tuple:
    return (c != "wikidata", c != "text", c)


def dp_records() -> list[Path]:
    """The whole-output records, newest first: a scored A/B (cells.json) or a release run (runs.jsonl)."""
    if not DP_RUNS.exists():
        return []
    dirs = [p for p in DP_RUNS.glob("*/") if (p / "meta.json").exists()
            and ((p / "cells.json").exists() or (p / "runs.jsonl").exists())]

    def key(d: Path) -> tuple:
        meta = json.loads((d / "meta.json").read_text())
        return (_version(_dp_pair(meta)[0]) or (), meta.get("date", ""), d.name)
    return sorted(dirs, key=key, reverse=True)


def _dp_pair(meta: dict) -> tuple[str, str]:
    """(new, old) release versions of a whole-output record."""
    if "releases" in meta:  # a scored A/B: the reference arm first, then the candidate
        (_, old_name), (_, new_name) = list(meta["releases"].items())
        return new_name.split()[0], old_name.split()[0]
    labels, ref = meta["arms"], meta["ref"]
    old = next(v for a, v in labels.items() if a != ref)
    return labels[ref], old


def dp_data(d: Path) -> dict:
    """One whole-output record for the hero's decode_parallel view.

    Two shapes are read, and both give the same fields:
    - a scored in-binary A/B (cells.json, meta.json's `releases` and `source`), as 0.5.26's
      release screen was recorded: both arms in one build, only the output assembly differs;
    - a release-against-release run (runs.jsonl, the release_scaling.py record), as
      `just bench-release-decode-parallel` records: each release's own `decode_parallel`.
    Per corpus: each release's MB/s of output at each thread count (the median of its rounds),
    the new release's paired wall and CPU change against the old one with 95% intervals, the
    peak-memory difference, and whether their outputs were the same bytes.
    """
    meta = json.loads((d / "meta.json").read_text())
    new, old = _dp_pair(meta)
    corpora = {}
    if (d / "cells.json").exists():
        cells = json.loads((d / "cells.json").read_text())
        same = True
        if (d / "samples.jsonl").exists():
            hashes = defaultdict(lambda: defaultdict(set))  # (file, threads) -> arm -> {hash}
            for line in (d / "samples.jsonl").read_text().splitlines():
                if line.strip():
                    s = json.loads(line)
                    hashes[(s["file"], s["threads"])][s["arm"]].add(s["hash"])
            same = all(len(set().union(*arms.values())) == 1 for arms in hashes.values())
        for corpus in sorted({c["corpus"] for c in cells}, key=_corpus_order):
            cs = sorted((c for c in cells if c["corpus"] == corpus), key=lambda c: c["threads"])
            corpora[corpus] = {
                "bytes": meta.get("output_bytes", {}).get(corpus),
                "threads": [c["threads"] for c in cs],
                "mbps": {v: {str(c["threads"]): c["mb_s"][v] for c in cs} for v in (new, old)},
                "change": {str(c["threads"]): _pct(c["wall_ratio"]) for c in cs},
                "cpu_change": {str(c["threads"]): _pct(c.get("cpu_ratio")) for c in cs if c.get("cpu_ratio")},
                "rss_delta_mib": {str(c["threads"]): c["vmhwm_delta_mib"] for c in cs if "vmhwm_delta_mib" in c},
                "same_bytes": same,
            }
        kind, rounds, src = "in-binary", meta["rounds"], meta.get("source")
        method = meta.get("method", "")
    else:
        rows = [json.loads(line) for line in (d / "runs.jsonl").read_text().splitlines() if line.strip()]
        rows = [r for r in rows if not r.get("err")]
        ref, labels = meta["ref"], meta["arms"]
        old_arm = next(a for a in labels if a != ref)
        by = defaultdict(lambda: defaultdict(list))
        for r in rows:
            by[(r["corpus"], r["threads"])][r["arm"]].append(r)
        for corpus in sorted({c for c, _ in by}, key=_corpus_order):
            threads = sorted(t for c, t in by if c == corpus)
            mbps, change, cpu_change, rss, same, nbytes = {new: {}, old: {}}, {}, {}, {}, True, None
            for t in threads:
                cell, k = by[(corpus, t)], str(t)
                for a, v in ((ref, new), (old_arm, old)):
                    if cell.get(a):
                        mbps[v][k] = round(statistics.median(r["out"] / r["wall"] / 1e6 for r in cell[a]), 1)
                        nbytes = nbytes or cell[a][0]["out"]
                olds = {r["round"]: r for r in cell.get(old_arm, [])}
                pairs = [(r, olds[r["round"]]) for r in cell.get(ref, []) if r["round"] in olds]
                change[k] = _pct(ratio([math.log(a["wall"] / b["wall"]) for a, b in pairs]))
                if all(a.get("cpu") and b.get("cpu") for a, b in pairs):
                    cpu_change[k] = _pct(ratio([math.log(a["cpu"] / b["cpu"]) for a, b in pairs]))
                if all(a.get("rss_kb") and b.get("rss_kb") for a, b in pairs) and pairs:
                    rss[k] = round(statistics.median(a["rss_kb"] - b["rss_kb"] for a, b in pairs) / 1024, 1)
                if {r["hash"] for r in cell.get(ref, [])} != {r["hash"] for r in olds.values()}:
                    same = False
            corpora[corpus] = {"bytes": nbytes, "threads": threads, "mbps": mbps,
                               "change": {k: v for k, v in change.items() if v},
                               "cpu_change": {k: v for k, v in cpu_change.items() if v},
                               "rss_delta_mib": rss, "same_bytes": same}
            # The harness's spans inside the whole call (ab, #3357): the decode_parallel call alone
            # (api_s) and the check of its output (verify_s). Shown only where every round of both
            # releases has them, so the two are compared at one timing boundary.
            cells = [by[(corpus, t)] for t in threads]
            if all(r.get("api_s") and r.get("verify_s") is not None
                   for cell in cells for a in (ref, old_arm) for r in cell.get(a, [])):
                api, api_change, verify = {new: {}, old: {}}, {}, {new: {}, old: {}}
                for t, cell in zip(threads, cells):
                    k = str(t)
                    for a, v in ((ref, new), (old_arm, old)):
                        if cell.get(a):
                            api[v][k] = round(statistics.median(r["out"] / r["api_s"] / 1e6 for r in cell[a]), 1)
                            verify[v][k] = round(statistics.median(r["verify_s"] for r in cell[a]) * 1e3, 2)
                    olds = {r["round"]: r for r in cell.get(old_arm, [])}
                    rr = ratio([math.log(r["api_s"] / olds[r["round"]]["api_s"])
                                for r in cell.get(ref, []) if r["round"] in olds])
                    if rr:
                        api_change[k] = _pct(rr)
                corpora[corpus]["api"] = {"mbps": api, "change": api_change, "verify_ms": verify}
        kind, rounds, src = "releases", meta["rounds"], meta.get("source")
        method = meta.get("note") or (f"Two release builds: {new}'s and {old}'s own decode_parallel, "
                                      "each in its own release's harness binary, paired round by round.")
    return {
        "id": d.name, "date": meta["date"], "cpu": meta.get("cpu") or meta.get("machine") or d.name,
        "cores": meta.get("cores"), "cpus": meta.get("cpus"), "rounds": rounds,
        "new": new, "old": old, "kind": kind, "method": method,
        "source": {k: src[k] for k in ("bundle", "sha256", "evidence_commit", "verdict") if k in src} if src else None,
        "corpora": corpora,
    }


def dp_lineage(runs: list[dict]) -> list[dict]:
    """The whole-output releases in sequence, per machine and corpus, from consecutive records.

    Each record pairs a release with the one before it, so the records chain: release k's
    whole-output wall time against the oldest release's is the product of the links' paired
    ratios (their logs added, their variances added). The chain is the newest record's and
    each older record whose new release is the previous link's old one; a gap ends it. Each
    release's MB/s is as measured in the newest record that ran it. Runs on different
    machines are never chained.
    """
    out = []
    for cpu in sorted({r["cpu"] for r in runs}):
        recs = [r for r in runs if r["cpu"] == cpu]  # newest first
        chain = [recs[0]]
        for r in recs[1:]:
            if r["new"] == chain[-1]["old"]:
                chain.append(r)
        chain.reverse()  # oldest link first
        releases = [chain[0]["old"]] + [r["new"] for r in chain]
        for corpus in sorted({c for r in chain for c in r["corpora"]}, key=_corpus_order):
            if not all(corpus in r["corpora"] for r in chain):
                continue
            threads = sorted(set.intersection(*(set(r["corpora"][corpus]["threads"]) for r in chain)))
            per = {}
            for t in threads:
                k, x, v, pts = str(t), 0.0, 0.0, []
                for i, rel in enumerate(releases):
                    if i:
                        ch = chain[i - 1]["corpora"][corpus]["change"].get(k)
                        if not ch:
                            break
                        lw, lo, hi = (math.log(1 + c / 100) for c in ch)
                        se = (hi - lo) / (2 * t975(chain[i - 1]["rounds"] - 1))
                        x, v = x + lw, v + se * se
                    hw = 1.96 * math.sqrt(v)
                    # throughput since the oldest release: up is faster (the inverse of wall)
                    since = [round((math.exp(-x) - 1) * 100, 2), round((math.exp(-x - hw) - 1) * 100, 2),
                             round((math.exp(-x + hw) - 1) * 100, 2)]
                    src = next((r for r in reversed(chain) if rel in (r["new"], r["old"])), None)
                    mb = src["corpora"][corpus]["mbps"].get(rel, {}).get(k) if src else None
                    pts.append({"release": rel, "since": since, "mb": mb, "from": src["id"] if src else None})
                if len(pts) == len(releases):
                    per[k] = pts
            if per:
                out.append({"cpu": cpu, "corpus": corpus, "releases": releases,
                            "records": [r["id"] for r in chain], "per_thread": per})
    return out


def im_records() -> list[Path]:
    """The in-memory reader's records, newest release first (release before screen on one date)."""
    if not IM_RUNS.exists():
        return []
    dirs = [p for p in IM_RUNS.glob("*/") if (p / "meta.json").exists() and (p / "cells.json").exists()]

    def key(d: Path) -> tuple:
        meta = json.loads((d / "meta.json").read_text())
        return (_version(meta.get("release", "")) or (), meta.get("date", ""), meta.get("kind") == "release", d.name)
    return sorted(dirs, key=key, reverse=True)


def im_data(d: Path) -> dict:
    """One in-memory reader record for the hero's In-memory reader view (bench/in_memory.py's shape).

    Per corpus: each arm's MB/s at each thread count (the in-memory reader and its matched
    reference, each read through `Read` and lent through `fill_buf`), and the in-memory reader's
    paired wall change against the reference for each delivery, with 95% intervals.
    """
    meta = json.loads((d / "meta.json").read_text())
    cells = json.loads((d / "cells.json").read_text())
    corpora = {}
    for c in cells:
        cr = corpora.setdefault(c["corpus"], {"bytes": c["bytes"], "threads": [], "mbps": {a: {} for a in IM_ARMS},
                                              "change": {"read": {}, "lent": {}}})
        k = str(c["threads"])
        cr["threads"].append(c["threads"])
        for a in IM_ARMS:
            cr["mbps"][a][k] = c["mbps"][a]
        for p in ("read", "lent"):
            if c["change"].get(p):
                cr["change"][p][k] = c["change"][p]
    for cr in corpora.values():
        cr["threads"].sort()
    out = {"id": d.name, "kind": meta["kind"], "release": meta["release"], "date": meta["date"],
           "cpu": meta["cpu"], "cores": meta.get("cores"), "cpus": meta.get("cpus"), "rounds": meta["rounds"],
           "method": meta["method"], "corpora": corpora, "arms": IM_ARMS}
    for k in ("pin", "source", "milestone"):
        if meta.get(k):
            out[k] = meta[k]
    return out


def im_section(r: dict) -> str:
    """One in-memory reader record as a Markdown section."""
    what = "frozen research screen" if r["kind"] == "screen" else "release run"
    lines = [f"### {r['release']}: the public in-memory reader, {r['date']}, {r['cpu']} ({what})", "", r["method"]]
    if r.get("source"):
        src = r["source"]
        lines[-1] += f" Evidence: `{src['bundle']}` (sha256 `{src['sha256'][:12]}…`)" + (
            f"; its frozen verdict: {src['verdict']}." if src.get("verdict") else ".")
    for corpus, c in r["corpora"].items():
        lines += ["", f"**{corpus}** ({c['bytes']:,} bytes of output)", "",
                  "| threads | " + " | ".join(f"{v} MB/s" for v in IM_ARMS.values()) +
                  " | in-memory over reference, Read (95%) | in-memory over reference, lent (95%) |",
                  "|--:|" + "--:|" * (len(IM_ARMS) + 2)]
        for t in c["threads"]:
            k = str(t)
            ch = [c["change"][p].get(k) for p in ("read", "lent")]
            lines.append(f"| {t} | " + " | ".join(f"{c['mbps'][a][k]:,.0f}" for a in IM_ARMS) + " | " +
                         " | ".join(fmt_change(tuple(1 + x / 100 for x in v) if v else None) for v in ch) + " |")
    return "\n".join(lines).replace("| -", "| \u2212")


def x4_point(timings: list[list[float]], output_bytes: int) -> dict:
    """Median of run medians (equal weight per run), and the observed sample range."""
    seconds = statistics.median(statistics.median(t) for t in timings)
    return {"mb": output_bytes / 1e6 / seconds, "ms": seconds * 1000,
            "range_ms": [1000 * min(map(min, timings)), 1000 * max(map(max, timings))],
            "runs": len(timings), "samples": sum(map(len, timings))}


def x4_data(records: list[dict]) -> dict:
    conditions = {}
    runs = []
    for run in records:
        group = conditions.setdefault(run["condition"], [])
        group.append(run)
        cells = {}
        for t, arms in run["samples"].items():
            paired = ratio([math.log(a / b) for a, b in zip(
                arms[run["old"]], arms[run["new"]], strict=True)])
            cells[t] = {"points": {v: x4_point([s], run["bytes"]) for v, s in arms.items()},
                        "relative": _pct(paired)}
        runs.append({**{k: v for k, v in run.items() if k != "samples"}, "cells": cells})

    groups = []
    for key, compatible in conditions.items():
        grid = {}
        for run in compatible:
            for t, arms in run["samples"].items():
                for release, samples in arms.items():
                    grid.setdefault(release, {}).setdefault(t, []).append(samples)
        groups.append({"condition": key, "cpu": compatible[0]["cpu"],
                       "placement": compatible[0]["placement"], "bytes": compatible[0]["bytes"],
                       "series": {v: {t: x4_point(s, compatible[0]["bytes"]) for t, s in grid[v].items()}
                                  for v in sorted(grid, key=record_release_x4.version)}})
    groups.sort(key=lambda g: g["placement"] != "Unrestricted")
    return {"runs": runs, "groups": groups}


LATEST_THREADS = "10"  # the i9-10900K's core count, and a count every release recipe measures


def _throughput(c: list[float]) -> str:
    """A throughput change [%, lo, hi], in words."""
    return f"{c[0]:+.1f}% throughput (95%: {c[1]:+.1f}% to {c[2]:+.1f}%)".replace("-", "\u2212")


def _from_wall(c: list[float]) -> list[float]:
    """A paired wall change [%, lo, hi], as the throughput change it means."""
    return [100 * (1 / (1 + v / 100) - 1) for v in (c[0], c[2], c[1])]


def latest_i9(data: dict) -> str:
    """The landing page's tiles: for each API, its newest record at 10 threads on Wikidata.

    Each figure is a recorded one, with the comparison its own run made (never one between
    runs), and links to that API's curves (bench.js reads the query). The three have different
    timing boundaries, so each says what its clock covers. "" with nothing recorded.
    """
    t, tiles = LATEST_THREADS, []

    def tile(view, name, corpus, mbps, release, date, against, clock):
        tiles.append(
            f'<a class="bn-tile" href="history.md?view={view}">'
            f'<span class="bn-tile-name">{name}</span>'
            f'<span class="bn-tile-figure">{mbps / 1000:.2f} <small>GB/s</small></span>'
            f'<span class="bn-tile-what">{release} \u00b7 {corpus} \u00b7 {t} threads \u00b7 {date}</span>'
            f'<span class="bn-tile-against">{against}</span>'
            f'<span class="bn-tile-clock">{clock}</span>'
            f'<span class="bn-tile-go">See every release</span></a>'
        )

    im = next((r for r in data["in_memory"]["runs"] if r["kind"] == "release"
               and r["corpora"].get("wikidata-x4", {}).get("mbps", {}).get("inmem_lent", {}).get(t)), None)
    if im:
        c = im["corpora"]["wikidata-x4"]
        change = c["change"].get("lent", {}).get(t)
        tile("in_memory", "In-memory reader", "Wikidata \u00d74", c["mbps"]["inmem_lent"][t], im["release"], im["date"],
             f"{_throughput(_from_wall(change))} against <code>BzReader::parallel</code>" if change else "",
             "Clock: building the reader and delivering every byte, lent.")
    x4 = next((r for r in data["decode_parallel_x4"]["runs"] if r["placement"] == "Unrestricted" and t in r["cells"]), None)
    if x4:
        cell = x4["cells"][t]
        tile("decode_parallel", "Whole-output <code>decode_parallel</code>", "Wikidata \u00d74",
             cell["points"][x4["new"]]["mb"], x4["new"], x4["date"],
             f"{_throughput(cell['relative'])} against {x4['old']}",
             "Clock: the call alone, returning one buffer.")
    ws = next((r for r in data["runs"] if r["corpora"].get("wikidata", {}).get("mbps", {}).get(r["ref"], {}).get(t)), None)
    if ws:
        c = ws["corpora"]["wikidata"]
        anchor = next((a for a in ws["arms"] if a.startswith("lbzip2")), None)
        base = c["mbps"].get(anchor, {}).get(t)
        tile("streaming", "Streaming reader", "Wikidata \u00d71", c["mbps"][ws["ref"]][t], ws["ref"], ws["date"],
             f"{anchor}, in the same rounds: {base / 1000:.2f} GB/s" if base else "",
             "Clock: opening the file to reading the last byte.")
    if not tiles:
        return "No i9 release run is recorded yet.\n"
    return '<div class="bn-tiles">\n' + "\n".join(tiles) + "\n</div>\n"


def main() -> None:
    dirs = newest_first([p for p in RUNS.glob("*/") if (p / "meta.json").exists()]) if RUNS.exists() else []
    OUT.parent.mkdir(parents=True, exist_ok=True)
    dp = [dp_data(d) for d in dp_records()]
    im = [im_data(d) for d in im_records()]
    IM_OUT.write_text("\n\n".join(im_section(r) for r in im) + "\n" if im
                      else "No in-memory reader record is recorded yet.\n")
    data = {"runs": [run_data(d) for d in dirs], "lineage": lineage(dirs),
            "decode_parallel": {"runs": dp, "lineage": dp_lineage(dp) if dp else []},
            "in_memory": {"runs": im},
            "decode_parallel_x4": x4_data(record_release_x4.recorded())}
    asset = json.dumps(data, separators=(",", ":"), allow_nan=False)
    ASSET.write_text(asset)
    LATEST_OUT.write_text(latest_i9(json.loads(asset)))
    if not dirs:
        OUT.write_text("No release-scaling run is recorded yet.\n")
    else:
        OUT.write_text("\n\n".join(run_section(d) for d in dirs) + "\n")
    print(f"{OUT.relative_to(ROOT)}, {ASSET.relative_to(ROOT)}: {len(dirs)} release-scaling runs")
    print(f"{DP_OUT.relative_to(ROOT)}: {dp_main()} decode_parallel comparisons")
    print(f"{IM_OUT.relative_to(ROOT)}: {len(im)} in-memory reader records")


if __name__ == "__main__":
    main()
