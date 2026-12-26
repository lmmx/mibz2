"""Pool out/fwd-x1-train-<tag>.jsonl (forward exact constructor) and cross-check pieces/words/V with spi_build.
usage: python3 agg_fwd.py   (writes out/fwd-x1-train.agg.json)"""
import json

A = json.load(open("out/spi-x1-train.agg.json"))
S, r_tr, m_tr = A["scale"], A["r_train"], A["m_train"]
out = {}
for tag in ("comma", "colon", "commacolon"):
    L = [json.loads(l) for l in open(f"out/fwd-x1-train-{tag}.jsonl")]
    B = {d["id"]: d for d in map(json.loads, open(f"out/spi-x1-train-{tag}.jsonl"))}
    T = {k: sum(d[k] for d in L) for k in ("V", "fwd_events", "fwd_jumped", "psi_pieces_single", "trie_nodes",
                                           "raw_pieces", "max_pieces", "words", "r")}
    mism = sum((d["V"] != B[d["id"]]["V"]) + (d["max_pieces"] != B[d["id"]]["max_pieces"]) +
               (d["words"] != B[d["id"]]["words"]) for d in L)
    T["exact_blocks"] = sum(d["exact"] for d in L)
    T["mismatch_vs_backward"] = mism
    out[tag] = T
    nj = T["fwd_events"] - T["fwd_jumped"]
    print(f"[{tag}] exact {T['exact_blocks']}/117, V/pieces/words mismatches vs backward constructor {mism}")
    print(f"  forward events/r {T['fwd_events'] / r_tr:.3f} ({T['fwd_events'] * S / 1e6:.2f} M x1); "
          f"prefix-trie nodes/r {T['trie_nodes'] / r_tr:.3f} ({T['trie_nodes'] * S / 1e6:.2f} M x1); "
          f"single psi pieces {T['psi_pieces_single'] / T['r']:.4f} of r; jumped {T['fwd_jumped'] / T['fwd_events']:.4f}; "
          f"non-jumped {nj / r_tr:.3f} r ({nj * S / 1e6:.2f} M x1)")
    bk = A["families"][tag]
    print(f"  vs backward: cells {bk['cells'] / r_tr:.3f} r, non-jumped {(bk['cells'] - bk['cells_jumped']) / r_tr:.3f} r, "
          f"suffix-trie fragments {bk['nfrag'] / r_tr:.3f} r")
json.dump(out, open("out/fwd-x1-train.agg.json", "w"), indent=1)
