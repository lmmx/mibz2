#!/usr/bin/env python3
"""Compare the checkpoint probe's own counting semantics (run on real TRAIN captures by
probe-real) with W1's per-block records (interval-maps spi/fwd jsonl) and W2's run-graph figures.
usage: python3 -I compare_real.py REAL_JSONL W1_SPI_JSONL W1_FWD_JSONL"""
import json, math, sys

real = [json.loads(l) for l in open(sys.argv[1]) if l.strip()]
w1s = {d["id"]: d for d in map(json.loads, open(sys.argv[2])) if True}
w1f = {d["id"]: d for d in map(json.loads, open(sys.argv[3])) if True}
rows = []
agg = {}
def add(k, v):
    agg[k] = agg.get(k, 0) + v
print("per block: probe(X) vs W1 (identity checks), then definitional differences")
print(f"{'id':>4} {'r':>7} {'walkT':>5} {'V=':>3} {'pc=':>3} {'D=':>3} {'Lam=':>4} {'nfrag=':>6} {'trie(p)-trie(W1)':>16} "
      f"{'cellsF(p)':>9} {'fwdev(W1)':>9} {'ratio':>6} {'cellsB(p)':>9} {'cells(W1)':>9} {'ratio':>6} "
      f"{'Ycf/Xcf':>7} {'Ytrie/X':>7} {'edges/r':>7} {'psi2==edges':>11} {'psi3/r':>6} {'psi4/r':>6} {'rice b/r':>8} {'riceKiB':>7} {'WtgtKiB':>7}")
for d in real:
    i = d["id"]; X = d["X"]; Y = d["Y"]; s = w1s[i]; f = w1f[i]; r = d["r"]
    assert r == s["r"] == f["r"]
    ok = dict(V=X["V"] == s["V"] == f["V"], pc=X["pieces_max"] == s["max_pieces"] == f["max_pieces"],
              D=X["words"] == s["words"] == f["words"], Lam=X["Lam"] == s["Lam"], nfrag=X["nfrag_suffix"] == s["nfrag"])
    rice_kib = d["rice_bpr"] * r / 8 / 1024
    wt_kib = r * math.ceil(math.log2(r)) / 8 / 1024
    print(f"{i:>4} {r:>7} {str(d['walk_eq_T'])[0]:>5} {str(ok['V'])[0]:>3} {str(ok['pc'])[0]:>3} {str(ok['D'])[0]:>3} {str(ok['Lam'])[0]:>4} "
          f"{str(ok['nfrag'])[0]:>6} {X['trie_nodes'] - f['trie_nodes']:>16} {X['cells_fwd']:>9} {f['fwd_events']:>9} {X['cells_fwd']/f['fwd_events']:>6.3f} "
          f"{X['cells_bwd']:>9} {s['cells']:>9} {X['cells_bwd']/s['cells']:>6.3f} {Y['cells_fwd']/X['cells_fwd']:>7.4f} {Y['trie_nodes']/X['trie_nodes']:>7.4f} "
          f"{d['bip_edges']/r:>7.4f} {str(d['psi_k_pieces'][1] == d['bip_edges']):>11} {d['psi_k_pieces'][2]/r:>6.3f} {d['psi_k_pieces'][3]/r:>6.3f} "
          f"{d['rice_bpr']:>8.3f} {rice_kib:>7.1f} {wt_kib:>7.1f}")
    for k, v in [("r", r), ("Xcf", X["cells_fwd"]), ("Ycf", Y["cells_fwd"]), ("Xcb", X["cells_bwd"]), ("Ycb", Y["cells_bwd"]),
                 ("w1fwd", f["fwd_events"]), ("w1cells", s["cells"]), ("edges", d["bip_edges"]), ("p3", d["psi_k_pieces"][2]),
                 ("p4", d["psi_k_pieces"][3]), ("Xtrie", X["trie_nodes"]), ("Ytrie", Y["trie_nodes"]), ("Xsp", X["strict_prefixes"]),
                 ("rice_bits", d["rice_bpr"] * r), ("w1trie", f["trie_nodes"])]:
        add(k, v)
    # bound checks in the probe's semantics
    assert X["cells_fwd"] >= max(r, X["strict_prefixes"]) and X["cells_bwd"] >= max(r, X["nfrag_suffix"])
    assert X["exact"] and Y["exact"] and X["spi_single"] and X["full_single"] and X["sum_rawlen"] == d["n"] and not X["g1"]
R = agg["r"]
print()
print(f"pooled over {len(real)} blocks (r = {R}):")
print(f"  probe X cells_fwd / r      = {agg['Xcf']/R:.4f}   W1 fwd_events / r = {agg['w1fwd']/R:.4f}   ratio {agg['Xcf']/agg['w1fwd']:.4f}")
print(f"  probe X cells_bwd / r      = {agg['Xcb']/R:.4f}   W1 origin-tracked cells / r = {agg['w1cells']/R:.4f}   ratio {agg['Xcb']/agg['w1cells']:.4f}")
print(f"  dual Y / primal X (probe)  : cells_fwd {agg['Ycf']/agg['Xcf']:.4f}  cells_bwd {agg['Ycb']/agg['Xcb']:.4f}  trie {agg['Ytrie']/agg['Xtrie']:.4f}")
print(f"  trie nodes X (incl. root)  = {agg['Xtrie']} ; W1 trie_nodes = {agg['w1trie']} (diff {agg['Xtrie']-agg['w1trie']} = one root per block)")
print(f"  run-graph edges = psi^2 pieces: {agg['edges']/R:.4f} r ; psi^3 {agg['p3']/R:.4f} r ; psi^4 {agg['p4']/R:.4f} r")
print(f"  optimal per-bucket Rice target stream: {agg['rice_bits']/R:.3f} bits/run")
