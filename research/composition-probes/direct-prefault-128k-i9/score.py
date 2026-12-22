#!/usr/bin/env python3
"""Check and judge bench-direct-prefault-128k-i9 (frozen rule: README.md).

Usage:
  score.py smoke RUNS.jsonl
  score.py judge DEFAULT.jsonl JCC32.jsonl [COUNTERS_DEFAULT.jsonl] [COUNTERS_JCC32.jsonl]
"""

import json
import statistics
import sys
from collections import defaultdict
from pathlib import Path

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parents[2] / "bench"))
sys.path.insert(0, str(HERE))
import counters_rfo  # noqa: E402
import primary_tradeoff  # noqa: E402
from release_preflight import paired_ratio_ci  # noqa: E402

PLAIN = "direct-plain"
BLOCK = "direct-mpw-block"
CHUNK = "direct-mpw-128k"
ARMS = (PLAIN, BLOCK, CHUNK)
MODE = {PLAIN: 0, BLOCK: 1, CHUNK: 2}
THREADS, ROUNDS = 10, 12
X4, DISTINCT = "wikidata-x4", "wikidata-distinct-1200"

# corpus: (`ab` 64-bit output hash, output bytes, >= 16 MiB gate)
KNOWN = {
    X4: ("0bb184f44d120804", 838_800_784, True),
    DISTINCT: ("4a44f05c9ad89fd6", 853_199_974, True),
    "text-x8": ("826eacf18008d332", 63_501_400, True),
    "text": ("fc777964fd9417b8", 7_937_675, False),
    "random": ("bb2c86aa2b3fdab2", 2_000_000, False),
}
ORDER = list(KNOWN)


class Void(Exception):
    pass


def need(ok, why):
    if not ok:
        raise Void(why)


def load(path):
    return [json.loads(x) for x in Path(path).read_text().splitlines() if x.strip()]


def check_row(r, forced):
    name = f"{r.get('corpus')} {r.get('arm')} round {r.get('round')}"
    need(r.get("corpus") in KNOWN and r.get("arm") in ARMS, f"unexpected row {name}")
    need(not r.get("err") and r.get("termination", "success") == "success", f"failed: {name}")
    digest, size, big = KNOWN[r["corpus"]]
    need(r.get("hash") == digest and r.get("out") == size, f"wrong bytes: {name}")
    need(r.get("used_direct") is True, f"not the direct route: {name}")
    need(r.get("forced_workers") == forced, f"forced workers {r.get('forced_workers')}: {name}")
    need(r.get("arm_mode") == MODE[r["arm"]], f"arm_mode mismatch: {name}")
    need(r.get("provision_failed") == 0, f"madvise errno {r.get('provision_errno')}: {name}")
    calls = r.get("provision_calls", -1)
    share = r.get("provision_bytes", -1) / size
    if r["arm"] in (BLOCK, CHUNK) and big:
        need(share > 0.98, f"only {share:.1%} of output provisioned: {name}")
        need(calls > 0, f"no provision calls on switched big corpus: {name}")
    else:
        need(share == 0 and calls == 0, f"unexpected provisioning ({calls} calls, {share:.3%}): {name}")
    need(r.get("thp") not in (None, "unknown"), f"no huge-page policy: {name}")
    for k in ("api_s", "wall", "cpu", "rss_kb"):
        need(isinstance(r.get(k), (int, float)) and r[k] > 0, f"missing/nonpositive {k}: {name}")


def check_chunking(by_corpus_arm_rows, context):
    for c in (X4, DISTINCT):
        if c not in by_corpus_arm_rows:
            continue
        b_calls = statistics.median(r["provision_calls"] for r in by_corpus_arm_rows[c][BLOCK])
        c_calls = statistics.median(r["provision_calls"] for r in by_corpus_arm_rows[c][CHUNK])
        need(
            c_calls > 3 * b_calls,
            f"{context} {c}: chunked calls ({c_calls:.0f}) not > 3x block calls ({b_calls:.0f})",
        )


def pair_stats(a, b):
    cell = {
        "rss_peak_ratio": max(r["rss_kb"] for r in b) / max(r["rss_kb"] for r in a),
        "calls_med": [
            statistics.median(r["provision_calls"] for r in a),
            statistics.median(r["provision_calls"] for r in b),
        ],
    }
    for k in ("api_s", "wall", "cpu"):
        cell[k] = paired_ratio_ci([r[k] for r in b], [r[k] for r in a])
    for k in ("api_s", "wall", "cpu", "rss_kb", "call_user_s", "call_sys_s", "call_minflt"):
        cell[k + "_med"] = [statistics.median(r[k] for r in v) for v in (a, b)]
    cell["huge_kib"] = [statistics.median(r.get("anon_huge_kib") or 0 for r in v) for v in (a, b)]
    return cell


def parse_build(rows):
    by = defaultdict(dict)
    for r in rows:
        check_row(r, None)
        need(r["threads"] == THREADS, f"{r['threads']} threads (expected {THREADS})")
        key = (r["round"], r["arm"])
        need(key not in by[r["corpus"]], f"repeated cell {r['corpus']} {key}")
        by[r["corpus"]][key] = r
    need(set(by) == set(ORDER), f"corpora {sorted(by)} != {sorted(ORDER)}")
    expected_keys = {(i, a) for i in range(ROUNDS) for a in ARMS}
    grouped = {}
    for c in ORDER:
        need(set(by[c]) == expected_keys, f"incomplete {c}")
        grouped[c] = {a: [by[c][i, a] for i in range(ROUNDS)] for a in ARMS}
    check_chunking(grouped, "run")
    pairs = {
        "block_vs_plain": {c: pair_stats(grouped[c][PLAIN], grouped[c][BLOCK]) for c in ORDER},
        "128k_vs_plain": {c: pair_stats(grouped[c][PLAIN], grouped[c][CHUNK]) for c in ORDER},
        "128k_vs_block": {c: pair_stats(grouped[c][BLOCK], grouped[c][CHUNK]) for c in ORDER},
    }
    max_busy = max((r.get("others_busy") or 0.0) for r in rows)
    return pairs, max_busy


def verdict_vs_plain(d):
    """Frozen decision rules 1..4 on default build comparing switched arm vs direct-plain."""
    x4, dis = d[X4], d[DISTINCT]
    if x4["api_s"][1] > 1 or dis["api_s"][1] > 1:
        return "SLOWER", ["a Wikidata cell's call time is worse beyond noise"]
    if x4["api_s"][2] >= 1:
        return "NOT ESTABLISHED", ["Wikidata x4 call time: the 95% CI reaches 1"]
    why = []
    if dis["api_s"][2] >= 1:
        why.append("distinct blocks do not confirm the call-time gain")
    if x4["wall"][2] >= 1:
        why.append("process wall does not confirm the call-time gain")
    for k in ("api_s", "wall"):
        env = [
            dict(
                corpus="text" if c.startswith("text") else "wikidata",
                threads=THREADS,
                point=d[c][k][0],
                lo=d[c][k][1],
                hi=d[c][k][2],
            )
            for c in (X4, DISTINCT, "text-x8", "text")
        ]
        status, lines = primary_tradeoff.assess(env)
        if status == "owner":
            why += [f"{k}: {x}" for x in lines]
        if d["random"][k][1] > 1 and d["random"][k][0] > 1.05:
            why.append(f"{k}: random is {d['random'][k][0]:.3f}")
    why += [
        f"{c}: peak RSS {v['rss_peak_ratio']:.3f}"
        for c, v in d.items()
        if v["rss_peak_ratio"] > 1.01
    ]
    return ("GAIN WITH GUARDS", why) if why else ("GAIN", [])


def head_to_head(d_128_vs_blk):
    x4 = d_128_vs_blk[X4]["api_s"]
    dis = d_128_vs_blk[DISTINCT]["api_s"]
    if x4[2] < 1 and dis[2] < 1:
        return "128K-BEATS-BLOCK"
    if x4[1] > 1 and dis[1] > 1:
        return "BLOCK-BEATS-128K"
    if x4[2] < 1 and dis[1] <= 1:
        return "128K-BEATS-BLOCK-X4-ONLY"
    if x4[1] > 1 and dis[2] >= 1:
        return "BLOCK-BEATS-128K-X4-ONLY"
    return "TIED"


def fmt_table(title, d):
    lines = [
        f"\n## {title}\n",
        "| corpus | call ms | call ratio | wall ratio | CPU ratio | call sys ms | peak RSS MiB | RSS ratio | calls | huge MiB |",
        "|---|--:|---|---|---|--:|--:|--:|--:|--:|",
    ]
    f = lambda t: "{:.4f} [{:.4f}, {:.4f}]".format(*t)  # noqa: E731
    p = lambda v, s: " to ".join(f"{x * s:.1f}" for x in v)  # noqa: E731
    for c in ORDER:
        v = d[c]
        calls_s = f"{v['calls_med'][0]:.0f}->{v['calls_med'][1]:.0f}"
        lines.append(
            f"| {c} | {p(v['api_s_med'], 1e3)} | {f(v['api_s'])} | {f(v['wall'])} | {f(v['cpu'])} | "
            f"{p(v['call_sys_s_med'], 1e3)} | {p(v['rss_kb_med'], 1 / 1024)} | "
            f"{v['rss_peak_ratio']:.4f} | {calls_s} | {p(v['huge_kib'], 1 / 1024)} |"
        )
    return "\n".join(lines)


def main():
    try:
        mode = sys.argv[1]
        if mode == "smoke":
            rows = load(sys.argv[2])
            by = defaultdict(lambda: defaultdict(list))
            for r in rows:
                check_row(r, 4)
                by[r["corpus"]][r["arm"]].append(r)
            need(
                {(r["corpus"], r["arm"]) for r in rows}
                == {(c, a) for c in ORDER for a in ARMS},
                "smoke is incomplete",
            )
            check_chunking(by, "smoke")
            print(f"smoke: {len(rows)} runs exact, direct route verified, chunked calls > 3x block calls")
            return

        if mode != "judge" or len(sys.argv) < 4:
            raise Void("usage: score.py judge DEFAULT.jsonl JCC32.jsonl [COUNTERS_DEFAULT.jsonl] [COUNTERS_JCC32.jsonl]")

        d_rows = load(sys.argv[2])
        j_rows = load(sys.argv[3])
        d_pairs, d_busy = parse_build(d_rows)
        j_pairs, j_busy = parse_build(j_rows)
        thp = {r["thp"] for r in d_rows + j_rows}
        need(len(thp) == 1, f"huge-page policy changed during run: {thp}")

        v_blk, w_blk = verdict_vs_plain(d_pairs["block_vs_plain"])
        v_128, w_128 = verdict_vs_plain(d_pairs["128k_vs_plain"])
        h2h = head_to_head(d_pairs["128k_vs_block"])

        # Report jcc32 losses explicitly (never silently dropped).
        jcc_notes = []
        for label, key in [("block_vs_plain", "block_vs_plain"), ("128k_vs_plain", "128k_vs_plain")]:
            for c in ORDER:
                ci = j_pairs[key][c]["api_s"]
                if ci[1] > 1:
                    jcc_notes.append(f"jcc32 {label} {c} api_s worse beyond noise: {ci[0]:.4f} [{ci[1]:.4f}, {ci[2]:.4f}]")

        print(f"VERDICT_128K: {v_128}" + "".join(f"\n- {x}" for x in w_128))
        print(f"VERDICT_BLOCK: {v_blk}" + "".join(f"\n- {x}" for x in w_blk))
        print(f"HEAD_TO_HEAD: {h2h}")
        print(f"\nHuge-page policy: {thp.pop()}. Max others_busy: default={d_busy:.3f}, jcc32={j_busy:.3f}.")
        if jcc_notes:
            print("Aligned-build (jcc32) alerts:")
            for n in jcc_notes:
                print(f"- {n}")

        print(fmt_table("Default: direct-mpw-block / direct-plain (deciding)", d_pairs["block_vs_plain"]))
        print(fmt_table("Default: direct-mpw-128k / direct-plain (deciding)", d_pairs["128k_vs_plain"]))
        print(fmt_table("Default: direct-mpw-128k / direct-mpw-block", d_pairs["128k_vs_block"]))
        print(fmt_table("jcc32: direct-mpw-block / direct-plain (reported)", j_pairs["block_vs_plain"]))
        print(fmt_table("jcc32: direct-mpw-128k / direct-plain (reported)", j_pairs["128k_vs_plain"]))
        print(fmt_table("jcc32: direct-mpw-128k / direct-mpw-block (reported)", j_pairs["128k_vs_block"]))

        for cpath in sys.argv[4:]:
            cp = Path(cpath)
            if cp.exists():
                print(counters_rfo.summarize_file(cp))
    except (Void, KeyError, TypeError, json.JSONDecodeError) as e:
        print(f"VOID: {e!r}")
        sys.exit(2)


if __name__ == "__main__":
    main()
