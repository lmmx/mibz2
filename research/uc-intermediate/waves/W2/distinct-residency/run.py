"""Drive the LRU replay: build per-block traces (streams.py), order them as one worker's sequence, replay them through
lru/ (Rust, deterministic) at named i9 geometries, and write per-block, per-stream miss counts.

Usage: python3 run.py SSET ORDER ID [ID ...]
  SSET   x1 (TRAIN ids only) or distinct (DEV ids only)
  ORDER  imm: plan(b_k) then finish(b_k)   (a block finished at once on its planning worker)
         lag: plan(b_k) then finish(b_{k-1}) (one block's plan between a block's plan and its finish)
The id list is replayed twice; the first pass warms the caches and is discarded (slot tags >= 2^31).
Geometries: L1 32 KiB/8, L2 256 KiB/4, L3 share {2 MiB/16 (ten workers, MODEL s4), 4 MiB/16, 16 MiB/16}, inclusive
(an L3 eviction back-invalidates L1/L2, as on the i9's inclusive LLC); plus 2 MiB non-inclusive.
DR_TLB=1 (with DR_FRAMES=virtual): replay the 4 KiB virtual pages through a dTLB/STLB geometry instead.
Output (TAG = env DR_TAG, default SSET): out/replay-TAG-ORDER.tsv (geometry, slot, block id, stream, acc, l1m, l2m, l3m, wb) and
out/events-TAG.jsonl (per-block event counts from streams.py).
"""
import json, os, subprocess, sys, pathlib
import numpy as np
import streams as TR
sys.path.insert(0, __file__.rsplit("/waves/", 1)[0] + "/tools")
import blocks as B

HERE = pathlib.Path(__file__).resolve().parent
SCR = pathlib.Path(os.environ.get("DR_SCRATCH", os.path.join(os.environ.get("TMPDIR", "/tmp"), "dr-scratch")))
SIM = HERE / "lru/target/release/dr-lru"
W1 = HERE.parent.parent / "W1/short-context-blocks/out"
GEOM = {"L3_2M": (32768, 8, 262144, 4, 2 << 20, 16, 1), "L3_4M": (32768, 8, 262144, 4, 4 << 20, 16, 1),
        "L3_16M": (32768, 8, 262144, 4, 16 << 20, 16, 1), "L3_2M_ni": (32768, 8, 262144, 4, 2 << 20, 16, 0)}


def marker(slot, phase):
    return np.array([((slot << 8 | phase) << 8) | (63 << 1)], np.uint64)


if __name__ == "__main__":
    sset, order, ids = sys.argv[1], sys.argv[2], [int(x) for x in sys.argv[3:]]
    tag = os.environ.get("DR_TAG", sset)          # output name; e.g. x1dense for a second x1 sample
    tr, he = B.split(sset)
    assert all(i in tr for i in ids), "TRAIN/DEV only"
    rep = {json.loads(l)["id"]: json.loads(l) for l in open(W1 / f"replay-{'x1-train' if sset == 'x1' else 'distinct-dev'}.jsonl")}
    SCR.mkdir(parents=True, exist_ok=True)
    parts, events, serial = [], [], 0
    for ps in (0, 1):
        prev_fin = None
        for k, bid in enumerate(ids):
            plan, fin, ev = TR.block_traces(sset, bid, serial, rep)
            serial += 1
            slot = (k | (1 << 31)) if ps == 0 else k
            if ps == 1:
                ev.update(id=bid, slot=k); events.append(ev)
            parts += [marker(slot, 0), plan]
            if order == "imm":
                parts += [marker(slot, 1), fin]
            else:
                if prev_fin is not None:
                    parts += [marker(prev_fin[0], 1), prev_fin[1]]
                prev_fin = (slot, fin)
            print(f"pass {ps} block {bid}: plan {len(plan)} fin {len(fin)} entries", file=sys.stderr)
        if order == "lag" and prev_fin is not None:
            parts += [marker(prev_fin[0], 1), prev_fin[1]]
    path = SCR / f"trace-{tag}-{order}.bin"
    np.concatenate(parts).tofile(path)
    with open(HERE / f"out/events-{tag}.jsonl", "w") as f:
        for ev in events:
            f.write(json.dumps(ev) + "\n")
    rows = ["geom\tslot\tid\tstream\tacc\tl1m\tl2m\tl3m\twb"]
    geoms = GEOM
    if os.environ.get("DR_TLB"):
        # TLB replay: each access becomes its 4 KiB virtual page (run with DR_FRAMES=virtual); markers kept.
        # L1 dTLB 64 entries / 4-way, STLB 1,536 / 12-way (i9-10900K, 4 KiB pages); the third level only counts walks.
        t = np.fromfile(path, np.uint64)
        mk = ((t >> np.uint64(1)) & np.uint64(127)) == np.uint64(63)
        t = np.where(mk, t, ((t >> np.uint64(14)) << np.uint64(8)) | (t & np.uint64(255)))
        t.tofile(path)
        geoms = {"TLB": (64 * 64, 4, 1536 * 64, 12, 1 << 26, 16, 0)}
    for g, args in geoms.items():
        res = subprocess.run([str(SIM), str(path)] + [str(a) for a in args], capture_output=True, text=True, check=True)
        for line in res.stdout.splitlines()[1:]:
            s, st, *c = line.split("\t")
            s = int(s)
            if s >= 1 << 31:
                continue
            rows.append("\t".join([g, str(s), str(ids[s]), TR.STREAMS[int(st)]] + c))
        print(f"geometry {g} done", file=sys.stderr)
    (HERE / f"out/replay-{tag}-{order}.tsv").write_text("\n".join(rows) + "\n")
    path.unlink()
