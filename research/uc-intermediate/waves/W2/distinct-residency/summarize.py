"""Per-stream miss totals and per-event rates of the LRU replay (run.py outputs).

Usage: python3 summarize.py LABEL:TAG:ORDER ...   e.g. x1:x1:imm dist:distinct:imm dense:x1dense:imm
Rates are per event: chase per hop (turns), wiring stores and queue reads per retained row (m), queue pushes per
push, emit page/widths/slots per code (m), LONG reads per LONG visit, output per output byte x 1,000.
"""
import csv, json, sys
from collections import defaultdict

PER = {"chase": "turns", "wire_e": "m", "q_read": "m", "wire_band": "m", "q_push": "pushes", "page_w": "m",
       "page_r": "m", "widths": "m", "slots": "m", "long_r": "long_visits", "out": "out_bytes", "crc": "out_bytes",
       "arena": "steps", "tape": "steps", "seal_w": "m", "seal_slot": "m", "seal_long": "m", "build": "m",
       "sym": "n", "in": "n", "bmp": "n", "strip": "m", "anchor": "m"}


def load(tag, order):
    ev = [json.loads(l) for l in open(f"out/events-{tag}.jsonl")]
    E = defaultdict(int)
    for e in ev:
        for k, v in e.items():
            if isinstance(v, int):
                E[k] += v
    tot = defaultdict(lambda: [0] * 5)
    for r in csv.DictReader(open(f"out/replay-{tag}-{order}.tsv"), delimiter="\t"):
        t = tot[(r["geom"], r["stream"])]
        for i, k in enumerate(("acc", "l1m", "l2m", "l3m", "wb")):
            t[i] += int(r[k])
    return E, tot, len(ev)


if __name__ == "__main__":
    sets = [a.split(":") for a in sys.argv[1:]]
    data = {s[0]: load(s[1], s[2]) for s in sets}
    geoms = sorted({g for _, tot, _ in data.values() for (g, _) in tot})
    for g in geoms:
        print(f"\n=== geometry {g}: misses per event (l1m / l2m / l3m), and l2m per block")
        streams = sorted({s for _, tot, _ in data.values() for (gg, s) in tot if gg == g})
        hdr = f"{'stream':10s} {'per':>11s} " + " ".join(f"{t:>26s}" for t in data)
        print(hdr)
        for s in streams:
            per = PER.get(s, "m")
            cells = []
            for t, (E, tot, nb) in data.items():
                a = tot[(g, s)]
                d = E[per] or 1
                scale = 1000 if per == "out_bytes" else 1
                cells.append(f"{a[1] / d * scale:7.4f}/{a[2] / d * scale:7.4f}/{a[3] / d * scale:7.4f} {a[2] / nb:7.0f}")
            print(f"{s:10s} {per:>11s} " + " ".join(f"{c:>26s}" for c in cells))
    print("\nevents per block:")
    for t, (E, tot, nb) in data.items():
        print(f"  {t}: " + ", ".join(f"{k} {E[k] / nb:.0f}" for k in ("n", "m", "r", "pushes", "turns", "D", "long_visits",
                                                                         "long_dict_bytes", "bands_max", "bands_open", "pages", "N0", "steps")))
