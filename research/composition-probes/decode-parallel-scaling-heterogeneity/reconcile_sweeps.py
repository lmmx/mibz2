#!/usr/bin/env python3
"""Reconcile archived v0.5.38 i9-10900K worker-count sweeps (1..20T) from origin/evidence.

Reads extracted bundles from DIR (dp_x4, dp_x1, inmem, rs) and prints:
1. Per-sweep median api_s, wall, cpu, read_s, verify_s, tail, api_cpu, serial/idle gap.
2. Scaling vs concurrency-tax decomposition (1T -> 2T -> 4T -> 8T -> 10T -> 12T -> 20T).
3. Fixed vs per-x1-copy decomposition of decode_parallel direct (10T unrestricted).
"""

import json
import pathlib
import statistics
import sys


def load_jsonl(path: pathlib.Path) -> list[dict]:
    return [json.loads(line) for line in path.read_text().splitlines() if line.strip()]


def med(xs: list[float]) -> float:
    return statistics.median(xs)


def main() -> None:
    base = pathlib.Path(sys.argv[1]) if len(sys.argv) > 1 else pathlib.Path(".")

    # 1. decode_parallel v0.5.38 (dp_x4 and dp_x1)
    for label, rel in [
        ("dp_x4", "dp_x4/decode-parallel-20261225T233125Z/recorded/runs.jsonl"),
        ("dp_x1", "dp_x1/decode-parallel-20261225T225923Z/recorded/runs.jsonl"),
    ]:
        rows = load_jsonl(base / rel)
        groups: dict[tuple[str, int], list[dict]] = {}
        for r in rows:
            if r["arm"] == "mibz2-whole":
                groups.setdefault((r["corpus"], r["threads"]), []).append(r)
        print(f"\n=== {label} (v0.5.38 mibz2-whole / decode_parallel) ===")
        print(
            f"{'corpus':12s} {'T':>2s} {'route':8s} {'busy':>4s} {'n':>2s} "
            f"{'read':>6s} {'api':>7s} {'verif':>6s} {'tail':>6s} {'cpu':>8s} "
            f"{'api_cpu':>8s} {'gap':>6s} {'gap%':>5s} {'GB/s':>6s}"
        )
        for k in sorted(groups):
            rs = groups[k]
            route = "direct" if "mibz2-scan" not in rs[0]["observed_threads"] else "pool/str"
            eff_w = min(k[1], 10) if route == "direct" else k[1]
            rd = med([r["read_s"] * 1000 for r in rs])
            ap = med([r["api_s"] * 1000 for r in rs])
            vf = med([r["verify_s"] * 1000 for r in rs])
            tl = med([(r["wall"] - r["read_s"] - r["api_s"] - r["verify_s"]) * 1000 for r in rs])
            cp = med([r["cpu"] * 1000 for r in rs])
            ac = med([(r["cpu"] - (r["wall"] - r["api_s"])) * 1000 for r in rs])
            gap = ap - ac / eff_w
            gbs = rs[0]["out"] / (ap / 1000) / 1e9
            print(
                f"{k[0]:12s} {k[1]:2d} {route:8s} {rs[0]['threads_busy']:4d} {len(rs):2d} "
                f"{rd:6.2f} {ap:7.2f} {vf:6.2f} {tl:6.2f} {cp:8.2f} "
                f"{ac:8.2f} {gap:6.2f} {100 * gap / ap:4.1f}% {gbs:6.3f}"
            )

    # 2. Fixed vs marginal decomposition of dp_x4 (10T direct)
    dp4_rows = load_jsonl(base / "dp_x4/decode-parallel-20261225T233125Z/recorded/runs.jsonl")
    by_c = {}
    for c in ("wikidata", "wikidata-x4"):
        rs = [r for r in dp4_rows if r["arm"] == "mibz2-whole" and r["threads"] == 10 and r["corpus"] == c]
        ap = med([r["api_s"] * 1000 for r in rs])
        ac = med([(r["cpu"] - (r["wall"] - r["api_s"])) * 1000 for r in rs])
        tl = med([(r["wall"] - r["read_s"] - r["api_s"] - r["verify_s"]) * 1000 for r in rs])
        by_c[c] = (ap, ac, ac - 0, ap - ac / 10, tl)
    print("\n=== Fixed vs marginal per-x1 (decode_parallel direct 10T, v0.5.38) ===")
    for i, lbl in enumerate(["api_s", "api_cpu", "_", "gap (api-cpu/10)", "tail (drop+exit)"]):
        if lbl == "_":
            continue
        x1, x4 = by_c["wikidata"][i], by_c["wikidata-x4"][i]
        marg = (x4 - x1) / 3.0
        fixed = x1 - marg
        print(f"  {lbl:18s}: x1={x1:7.2f} ms | x4={x4:8.2f} ms | marginal/x1={marg:6.2f} ms | fixed={fixed:6.2f} ms")

    # 3. In-memory reader v0.5.38 scaling curve (same core decoder without fresh 839 MB output)
    im_rows = load_jsonl(base / "inmem/in-memory-20261225T230622Z/runs.jsonl")
    print("\n=== inmem (v0.5.38 BzReader::parallel_in_memory, wikidata-x4) ===")
    print(
        f"{'T':>2s} {'lent_wall':>9s} {'lent_cpu':>9s} {'d1T':>7s} {'slope/W':>8s} "
        f"{'copy_wall':>9s} {'copy_cpu':>9s} {'copy_add':>8s}"
    )
    prev_t = None
    prev_lc = None
    for t in (1, 2, 4, 8, 10, 12, 16, 20):
        ls = [r for r in im_rows if r["corpus"] == "wikidata-x4" and r["threads"] == t and r["arm"] == "mibz2-inmem-lent"]
        cs = [r for r in im_rows if r["corpus"] == "wikidata-x4" and r["threads"] == t and r["arm"] == "mibz2-inmem"]
        lw = med([(r["last_byte_s"] - r["read_s"]) * 1000 for r in ls])
        lc = med([(r["cpu"] - r["read_s"]) * 1000 for r in ls])
        cw = med([(r["last_byte_s"] - r["read_s"]) * 1000 for r in cs])
        cc = med([(r["cpu"] - r["read_s"]) * 1000 for r in cs])
        if t == 1:
            base_lc = lc
        slope = (lc - prev_lc) / (t - prev_t) if prev_t is not None and t <= 10 else 0.0
        print(
            f"{t:2d} {lw:8.2f}ms {lc:8.2f}ms {lc - base_lc:+6.1f}ms {slope:+7.2f} "
            f"{cw:8.2f}ms {cc:8.2f}ms {cc - lc:+7.1f}ms"
        )
        prev_t, prev_lc = t, lc

    # 4. Streaming reader v0.5.38 scaling curve (wikidata x1)
    rs_rows = load_jsonl(base / "rs/run-20261225T224747Z/recorded/runs.jsonl")
    print("\n=== rs (v0.5.38 BzReader::parallel, wikidata x1) ===")
    for t in (1, 2, 4, 8, 10, 12, 16, 20):
        ss = [r for r in rs_rows if r["arm"] == "mibz2" and r["corpus"] == "wikidata" and r["threads"] == t]
        sw = med([r["wall"] * 1000 for r in ss])
        sc = med([r["cpu"] * 1000 for r in ss])
        print(f"  T={t:2d} busy={ss[0]['threads_busy']:2d} cpus={str(ss[0]['cpus'])[:12]:12s} wall={sw:6.2f}ms cpu={sc:6.2f}ms")


if __name__ == "__main__":
    main()
