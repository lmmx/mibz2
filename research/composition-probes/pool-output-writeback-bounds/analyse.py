"""Lead 0 (decoder-composition--pool-output-writeback-bounds): accounting over existing i9
bundles, no new run. Usage:

    python3 analyse.py EVIDENCE_DIR

EVIDENCE_DIR holds the three bundles from the `evidence` branch, unpacked in place:
oracle-crossing-timeline/run-20261207T090829Z/, oracle-crossing-pooltrace/run-20261207T094420Z/,
oracle-crossing-pool8/run-20261207T103622Z/ (tarball SHA-256s in README.md). blocks_x4.tsv (beside
this script, from block_sizes.rs) gives each block's decoded bytes and Huffman symbol bytes.
Prints findings.tsv's rows.
"""

import bisect
import csv
import json
import statistics as st
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
MIB = 2**20
POOLED_FROM = 64 << 10  # src/parallel.rs: smaller blocks take a buffer of their own
BUNDLES = {
    "timeline": "oracle-crossing-timeline/run-20261207T090829Z",
    "pooltrace": "oracle-crossing-pooltrace/run-20261207T094420Z",
    "pool8": "oracle-crossing-pool8/run-20261207T103622Z",
}
ARMS = [
    ("timeline", "SCa0nL", "floor: scanning supplied, stream decoder"),
    ("timeline", "Ca0nL", "stream decoder, real serial scanning"),
    ("pooltrace", "PCa0nL", "pool, nine workers"),
    ("pool8", "PCa0nL", "pool, nine workers (pool8 replication)"),
    ("pool8", "P8Ca0nL", "pool, eight workers"),
]

blocks = list(csv.DictReader(open(HERE / "blocks_x4.tsv"), delimiter="\t"))
SZ = [int(b["decoded"]) for b in blocks]
SYMS = sum(int(b["syms_bytes"]) for b in blocks)


def rows(ev_dir, bundle, arm):
    for line in open(Path(ev_dir) / BUNDLES[bundle] / "raw_runs.jsonl"):
        r = json.loads(line)
        if r["arm"] == arm and r["rc"] == 0 and not r["timed_out"]:
            yield r


def imc(r, what):
    return r["imc"][f"uncore_imc/data_{what}/"]["bytes"] / 1e9


def marks(r):
    ev, main = {}, []
    for th in r["child"]["timeline"]:
        if th["name"] == "main":
            main = th["marks"]
        for m in th["marks"]:
            if m[2] is not None and m[2] >= 0:
                ev.setdefault(m[1], {})[m[2]] = m[0]
    return ev, main


def occupancy(r):
    """Time-averaged output bytes finished and waiting (Ready to Taken) and under decode
    (DecodeStart to DecodeEnd), decoders active, and workers reading Huffman (JobGot to
    DecodeStart; pool only), over DecodeStart(first) to Taken(last)"""
    ev, _ = marks(r)
    t0, t1 = min(ev["DecodeStart"].values()), max(ev["Taken"].values())
    w = t1 - t0
    held = sum((ev["Taken"][i] - ev["Ready"][i]) * SZ[i] for i in ev["Ready"]) / w
    heldn = sum(ev["Taken"][i] - ev["Ready"][i] for i in ev["Ready"]) / w
    heldf = sum(ev["Taken"][i] - ev["Ready"][i] for i in ev["Ready"] if SZ[i] >= POOLED_FROM) / w
    dec = sum((ev["DecodeEnd"][i] - ev["DecodeStart"][i]) * SZ[i] for i in ev["DecodeEnd"]) / w
    act = sum(ev["DecodeEnd"][i] - ev["DecodeStart"][i] for i in ev["DecodeEnd"]) / w
    huff = sum(ev["DecodeStart"][i] - ev["JobGot"][i] for i in ev["DecodeStart"] if i in ev.get("JobGot", {})) / w
    decode_core_ms = sum(ev["DecodeEnd"][i] - ev["DecodeStart"][i] for i in ev["DecodeEnd"]) / 1e6
    return held / MIB, heldn, heldf, dec / MIB, act, huff, decode_core_ms


def recycle(r, policy, cap, thresholds=(4, 8, 12, 16)):
    """Replay the buffer pool's free list over the traced order of takes and returns.
    policy "pool": every candidate pops a buffer when it gets its job (src/pooled.rs);
    "stream": only blocks of POOLED_FROM bytes or more pop one, at the start of their
    decode, approximating the take after the front (src/parallel.rs). A buffer returns
    when the delivering thread next waits after taking its block. Returns fresh buffers and,
    per threshold T, the GB of full-block output written into a buffer released more than T
    MiB of decoded output earlier (or fresh)."""
    ev, main = marks(r)
    rw = sorted(m[0] for m in main if m[1] == "ReadWait")

    def back(i):
        k = bisect.bisect_right(rw, ev["Taken"][i])
        return rw[k] if k < len(rw) else ev["Taken"][i] + 1

    events = []
    for i in range(len(SZ)):
        takes = policy == "pool" or SZ[i] >= POOLED_FROM
        if takes:
            at = ev["JobGot"][i] if policy == "pool" else ev["DecodeStart"][i]
            events += [(at, 1, "pop", i), (back(i), 0, "push", i)]
    events.sort()
    ends = sorted((ev["DecodeEnd"][i], SZ[i]) for i in range(len(SZ)))
    et = [e[0] for e in ends]
    cum = [0]
    for e in ends:
        cum.append(cum[-1] + e[1])

    def written(a, b):
        return cum[bisect.bisect_left(et, b)] - cum[bisect.bisect_left(et, a)]

    free, owner, released, fresh, nid, dist = [], {}, {}, 0, 0, []
    for at, _, kind, i in events:
        if kind == "pop":
            if free:
                b = free.pop()
            else:
                b, nid, fresh = nid, nid + 1, fresh + 1
            owner[i] = b
            if SZ[i] >= POOLED_FROM:
                d = written(released[b], ev["DecodeStart"][i]) if b in released else None
                dist.append((d, SZ[i]))
        else:
            b = owner[i]
            released[b] = at
            if len(free) < cap:
                free.append(b)
    cold = [sum(z for d, z in dist if d is None or d > t * MIB) / 1e9 for t in thresholds]
    return (fresh, *cold)


def med(xs):
    return st.median(xs)


def main(ev_dir):
    print("quantity\tarm\tvalue (medians over 12 rounds)")
    print(f"census\tWikidata x4\t{len(SZ)} blocks; {sum(SZ)} decoded bytes; "
          f"{sum(1 for s in SZ if s >= POOLED_FROM)} blocks of 64 KiB or more holding "
          f"{sum(s for s in SZ if s >= POOLED_FROM)} B; Huffman symbols {SYMS} B")
    for bundle, arm, what in ARMS:
        un = list(rows(ev_dir, bundle, arm))
        tr = list(rows(ev_dir, bundle, arm + "t"))
        wall = med([r["child"]["wall"] * 1e3 for r in un])
        rd, wr = med([imc(r, "reads") for r in un]), med([imc(r, "writes") for r in un])
        walk_u = med([r["child"]["c_timed"]["replay_walk_ns"] / 1e6 for r in un])
        walk_t = med([r["child"]["c_timed"]["replay_walk_ns"] / 1e6 for r in tr])
        edge_t = med([r["child"]["c_timed"]["replay_edge_copy_ns"] / 1e6 for r in tr])
        occ = list(zip(*[occupancy(r) for r in tr]))
        held, heldn, heldf, dec, act, huff, dcms = (med(c) for c in occ)
        tag = f"{bundle}:{arm}"
        print(f"untraced wall ms; IMC reads, writes GB per decode\t{tag}\t{wall:.2f}; {rd:.3f}, {wr:.3f}  ({what})")
        print(f"traced decode (DecodeStart to DecodeEnd), summed ms; of which replayed walk; edge copy; rest\t{tag}\t"
              f"{dcms:.1f}; {walk_t:.1f}; {edge_t:.2f}; {dcms - walk_t - edge_t:.1f}  (untraced walk {walk_u:.1f})")
        print(f"time-averaged: output MiB finished and waiting; blocks waiting (full blocks); output MiB under decode; "
              f"decoders active; workers reading Huffman\t{tag}\t{held:.2f}; {heldn:.2f} ({heldf:.2f}); {dec:.2f}; {act:.2f}; {huff:.2f}")
        for pol in ("pool", "stream"):
            # (the pool keeps up to its window, 4 a worker; the stream decoder up to its 32 slots)
            cap = (32 if arm.startswith("P8") else 36) if pol == "pool" else 32
            res = list(zip(*[recycle(r, pol, cap) for r in tr]))
            fresh, *cold = (med(c) for c in res)
            print(f"recycling replay, policy {pol}: fresh buffers; full-block output GB into buffers released >4/>8/>12/>16 MiB earlier\t{tag}\t"
                  f"{fresh:.0f}; " + " / ".join(f"{c:.3f}" for c in cold))


if __name__ == "__main__":
    main(sys.argv[1])
