"""Pool out/spi-x1-train-<tag>.jsonl and cross-check against the oracle census out/ivm-x1-train.jsonl.
usage: python3 agg_spi.py   (prints a table; writes out/spi-x1-train.agg.json)"""
import json

M_X1 = 26_567_581            # Open visits x1 (233 blocks; pic-map_stops-b L1127)
IVM = {d["id"]: d for d in map(json.loads, open("out/ivm-x1-train.jsonl"))}
m_tr = sum(d["open"]["V"] for d in IVM.values())
r_tr = sum(d["anat"]["r"] for d in IVM.values())
S = M_X1 / m_tr              # TRAIN -> x1 scale (by Open visits)
print(f"TRAIN m {m_tr:,}  r {r_tr:,}  scale to x1 (m-ratio) {S:.4f}")
keys = ["runs_single", "cells_jumped", "d1_pieces", "r", "V", "vis_le16", "vis_le32", "vis_le64", "vis_gt64", "bytes_gt64", "out_bytes", "Lam_trie", "nfrag", "cells",
        "frag_cells", "chain_frag", "raw_pieces", "max_pieces", "words"]
out = {}
for tag, sep in [("comma", ","), ("colon", ":"), ("commacolon", ",:"), ("quote", '"'), ("punct", ",:{}[]")]:
    L = [json.loads(l) for l in open(f"out/spi-x1-train-{tag}.jsonl")]
    assert len(L) == 117
    ex = sum(d["exact"] for d in L)
    T = {k: sum(d[k] for d in L) for k in keys}
    # oracle cross-check: N_frag, maximal pieces (= p_self), distinct words (= D), dictionary bytes (= Lam)
    mism = 0
    for d in L:
        o = IVM[d["id"]][f"sep:{sep}"]
        mism += (d["nfrag"] != o["N_frag"]) + (d["max_pieces"] != o["p_self"]) + (d["words"] != o["D"]) + \
                (d["Lam"] != o["Lam"]) + (d["V"] != o["V"])
    T["exact_blocks"] = ex
    T["minV_over_n"] = min(d["V"] / d["out_bytes"] for d in L)
    T["max_depth"] = max(d["depth"] for d in L)
    T["oracle_mismatches"] = mism
    out[tag] = T
    print(f"\n[{tag}] sep {sep!r}: exact {ex}/117, oracle mismatches {mism}")
    print(f"  V/m {T['V'] / m_tr:.4f}  V x1 {T['V'] * S / 1e6:.3f} M   pieces(max)/m {T['max_pieces'] / m_tr:.4f}  "
          f"pieces x1 {T['max_pieces'] * S / 1e6:.3f} M  raw {T['raw_pieces'] * S / 1e6:.3f} M")
    print(f"  visit classes x1 (M): <=16 {T['vis_le16'] * S / 1e6:.3f}  17-32 {T['vis_le32'] * S / 1e6:.3f}  "
          f"33-64 {T['vis_le64'] * S / 1e6:.3f}  >64 {T['vis_gt64'] * S / 1e6:.3f} (bytes {T['bytes_gt64'] * S / 1e6:.1f} MB)")
    print(f"  constructor: fragments/r {T['nfrag'] / r_tr:.3f} ({T['nfrag'] * S / 1e6:.2f} M x1), "
          f"origin-tracked cells/r {T['cells'] / r_tr:.3f} ({T['cells'] * S / 1e6:.2f} M x1), "
          f"fragment cells/r {T['frag_cells'] / r_tr:.3f} ({T['frag_cells'] * S / 1e6:.2f} M x1), "
          f"chains {100 * T['chain_frag'] / T['nfrag']:.1f}%")
    print(f"  run forest: runs whose whole LF image lies in one L run {T['runs_single'] / T['r']:.4f} of r; "
          f"jumped cells {T['cells_jumped'] / T['cells']:.4f} of cells; non-jumped (fast-forward events) "
          f"{(T['cells'] - T['cells_jumped']) / r_tr:.3f} r ({(T['cells'] - T['cells_jumped']) * S / 1e6:.2f} M x1); "
          f"min V/n over blocks {min(d['V'] / d['out_bytes'] for d in L):.5f}")
    print(f"  dictionary: words/blk {T['words'] / 117:.0f}  Lam {T['Lam_trie'] / 117 / 1024:.1f} KiB/blk "
          f"({T['Lam_trie'] * S / 1e6:.1f} MB x1)  fragments per dictionary byte {T['nfrag'] / T['Lam_trie']:.3f}")
json.dump(dict(m_train=m_tr, r_train=r_tr, scale=S, families=out), open("out/spi-x1-train.agg.json", "w"), indent=1)
