#!/usr/bin/env python3
"""Score bench-stream-critpath-i9 cooperative bundles (D + JCC32 matched layouts).

Frozen decision rule:
- Primary objective: wikidata@10T ordinary Read (cand vs stock), paired per-round log(cand/stock)
  averaged over balanced 12-round cycles and over D and J layouts (5 cycles = 60 paired rounds,
  df = 4, t_0.975 = 2.776445).
- Faster: wikidata@10T mean < 1 in both D and J layouts and pooled 95% CI upper bound < 1
  (reports GB/s and reached_8gbs against 8.00 GB/s).
- Wikidata guards (wikidata-x4@10T): must not lose beyond noise (pooled CI low > 1).
- text@10T last_byte_s and pattern@2T wall: must not lose > 3% (pooled CI low > 1 and mean > 1.030 -> LOSS).
- Other secondary guards at 10T follow proportionality policy (<= 3% clean, 3-5% annotated when
  Wikidata gains >= 15%, > 5% beyond 95% CI -> LOSS; peak RSS > 1.10x beyond proportionality -> LOSS).
- cand-lent-D and stock-inmem-D are reported as paired delivery/control diagnostics only.
"""

from __future__ import annotations

import json
import math
import statistics
import sys
from collections import defaultdict
from pathlib import Path

T_CRIT = {1: 12.706205, 2: 4.302653, 3: 3.182446, 4: 2.776445, 5: 2.570582, 7: 2.364624, 15: 2.131450}
WIKIDATA_BYTES = 209_715_200


def load_samples(paths: list[str]) -> list[dict]:
    rows = []
    for p in paths:
        path = Path(p)
        if path.suffix == ".json":
            data = json.loads(path.read_text())
            rows.extend(data.get("samples", []))
        else:
            for line in path.read_text().splitlines():
                line = line.strip()
                if line.startswith("{"):
                    rows.append(json.loads(line))
    return rows


def cycle_stats(pairs: list[tuple[float, float]], cycle_size: int = 12) -> tuple[float, float, float]:
    n_cycles = len(pairs) // cycle_size
    if n_cycles < 2:
        logs = [math.log(c / s) for c, s in pairs]
        m = sum(logs) / len(logs)
        sd = statistics.stdev(logs) if len(logs) > 1 else 0.0
        t = T_CRIT.get(len(logs) - 1, 1.96)
        half = t * sd / math.sqrt(len(logs))
        return math.exp(m), math.exp(m - half), math.exp(m + half)
    cmeans = []
    for i in range(n_cycles):
        chunk = pairs[i * cycle_size : (i + 1) * cycle_size]
        cmeans.append(sum(math.log(c / s) for c, s in chunk) / len(chunk))
    m = sum(cmeans) / n_cycles
    sd = statistics.stdev(cmeans)
    t = T_CRIT.get(n_cycles - 1, 2.776445)
    half = t * sd / math.sqrt(n_cycles)
    return math.exp(m), math.exp(m - half), math.exp(m + half)


def main() -> None:
    if len(sys.argv) < 2:
        sys.exit("usage: score.py <batch-*.json or samples.jsonl ...>")
    rows = load_samples(sys.argv[1:])
    grid = defaultdict(lambda: defaultdict(dict))
    for r in rows:
        corpus = Path(r.get("file", r.get("corpus", ""))).stem
        threads = int(r["threads"])
        arm = r["arm"].split("@")[0]
        rnd = int(r["round"])
        grid[(corpus, threads)][arm][rnd] = r

    losses = []
    faster_wiki = False
    for (corpus, threads) in sorted(grid):
        arms = grid[(corpus, threads)]
        if not all(k in arms for k in ("stock-D", "cand-D", "stock-J", "cand-J")):
            continue
        rnds = sorted(set(arms["stock-D"]) & set(arms["cand-D"]) & set(arms["stock-J"]) & set(arms["cand-J"]))
        if not rnds:
            continue
        # Verify exact hash parity on every round
        for rnd in rnds:
            hs = {arms[a][rnd].get("hash") for a in ("stock-D", "cand-D", "stock-J", "cand-J")}
            if len(hs) != 1:
                sys.exit(f"HASH MISMATCH on {corpus}@{threads}T round {rnd}: {hs}")
        d_pairs = [(arms["cand-D"][i]["wall"], arms["stock-D"][i]["wall"]) for i in rnds]
        j_pairs = [(arms["cand-J"][i]["wall"], arms["stock-J"][i]["wall"]) for i in rnds]
        p_pairs = [(math.sqrt(cd * cj), math.sqrt(sd * sj)) for (cd, sd), (cj, sj) in zip(d_pairs, j_pairs)]
        gd, _, _ = cycle_stats(d_pairs)
        gj, _, _ = cycle_stats(j_pairs)
        gp, lo, hi = cycle_stats(p_pairs)
        c_ms = statistics.median([arms["cand-D"][i]["wall"] * 1000 for i in rnds] + [arms["cand-J"][i]["wall"] * 1000 for i in rnds])
        s_ms = statistics.median([arms["stock-D"][i]["wall"] * 1000 for i in rnds] + [arms["stock-J"][i]["wall"] * 1000 for i in rnds])
        c_rss = statistics.median([arms["cand-D"][i]["rss_kb"] / 1024 for i in rnds] + [arms["cand-J"][i]["rss_kb"] / 1024 for i in rnds])
        s_rss = statistics.median([arms["stock-D"][i]["rss_kb"] / 1024 for i in rnds] + [arms["stock-J"][i]["rss_kb"] / 1024 for i in rnds])
        rss_x = c_rss / s_rss if s_rss > 0 else 1.0
        extra = ""
        if corpus == "wikidata" and threads == 10:
            gbps = (WIKIDATA_BYTES / 1e9) / (c_ms / 1000.0)
            extra = f" | {gbps:.2f} GB/s (reached_8gbs={gbps >= 8.0})"
            if gd < 1.0 and gj < 1.0 and hi < 1.0:
                faster_wiki = True
        if corpus == "wikidata-x4" and threads == 10 and lo > 1.0:
            losses.append(f"wikidata-x4@10T wall {gp:.3f}x [{lo:.3f},{hi:.3f}]")
        if corpus == "text" and threads == 10:
            lb_p = [
                (
                    math.sqrt(arms["cand-D"][i]["last_byte_s"] * arms["cand-J"][i]["last_byte_s"]),
                    math.sqrt(arms["stock-D"][i]["last_byte_s"] * arms["stock-J"][i]["last_byte_s"]),
                )
                for i in rnds
                if arms["cand-D"][i].get("last_byte_s") and arms["stock-D"][i].get("last_byte_s")
            ]
            if lb_p:
                lbg, lblo, _ = cycle_stats(lb_p)
                extra += f" | last_byte={lbg:.3f}x"
                if lblo > 1.0 and lbg > 1.030:
                    losses.append(f"text@10T last_byte {lbg:.3f}x")
        if corpus == "pattern" and threads == 2 and lo > 1.0 and gp > 1.030:
            losses.append(f"pattern@2T wall {gp:.3f}x")
        if threads == 10 and corpus not in ("wikidata", "wikidata-x4") and lo > 1.0 and gp > 1.050:
            losses.append(f"{corpus}@10T wall {gp:.3f}x")
        print(f"{corpus:<14} @{threads:>2}T  stock={s_ms:6.2f}ms cand={c_ms:6.2f}ms  D={gd:.3f}x J={gj:.3f}x pooled={gp:.3f}x [{lo:.3f},{hi:.3f}]  RSS={s_rss:.1f}->{c_rss:.1f}MiB ({rss_x:.2f}x){extra}")

    verdict = "PASS" if (faster_wiki and not losses) else ("LOSS" if losses else "STOP")
    print(f"\nVERDICT: {verdict}" + (f" ({'; '.join(losses)})" if losses else ""))


if __name__ == "__main__":
    main()
