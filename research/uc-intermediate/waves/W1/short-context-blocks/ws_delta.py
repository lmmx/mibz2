"""Body A working-set and traffic delta (price.py ws_bytes model of the m-, strip-, node- and band-proportional
structures: links 4 B + queue u16 2 B + page tape ~2 B a retained row; strips 12 B + image 8 B; arena node 16 B;
Band u64 8 B; short slot 16 B + 1 B length). Traffic: every Open block is over the 2 MiB share (MODEL s4), so a
working-set byte costs a write miss and a refetch read: +2 B of DRAM traffic per byte of growth per block."""
import json
from price import ws_bytes
ML = 900_000
RULE = lambda d: 16 if d < 0.1 else (24 if d < 0.14 else 16)
for path, label in [("out/replay-x1-train.jsonl", "x1 TRAIN"), ("out/replay-distinct-dev.jsonl", "distinct DEV")]:
    rows = [json.loads(l) for l in open(path)]
    aff = [r for r in rows if RULE(r["r"] / ML) != 16]
    d = [ws_bytes(r["L24"]) - ws_bytes(r["L16"]) for r in aff]
    base = sum(ws_bytes(r["L16"]) for r in aff) / max(len(aff), 1)
    n_all = sum(r["n"] for r in rows)
    print(f"{label}: affected {len(aff)}/{len(rows)} blocks; ws delta per affected block mean {sum(d)/len(d)/1024:+.1f} KiB "
          f"(modelled base {base/1024:.0f} KiB), max {max(d)/1024:+.1f} KiB; traffic {2*sum(d)/n_all:+.4f} B/B over the split")
