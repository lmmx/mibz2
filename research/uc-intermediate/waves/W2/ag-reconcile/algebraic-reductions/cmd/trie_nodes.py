"""ag-reconcile/algebraic-reductions: resolve 'prefix nodes' (checkpoint N_pref 1.742 r) against W2's 'trie nodes'
(spi-cell-kernel: 9,429,522 = 1.2354 r TRAIN). Counts, per TRAIN block, the distinct non-empty proper-or-full prefixes
of the distinct comma-parse words (the forward prefix trie of the dictionary, root excluded), using the checkpoint's
own oracle. usage: python3 trie_nodes.py UC_DATA ID[,ID...]"""
import json, pathlib, sys
sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent / "ckpt"))
import analyze_spi as A  # noqa: E402
data = pathlib.Path(sys.argv[1])
tot_r = tot_nodes = 0
for bid in [int(x) for x in sys.argv[2].split(",")]:
    assert bid < 117
    n, p, L, T, row = A.load_block(data, "x1", bid)
    st, ln, by, C, lfst, lf, psi = A.compute_lf_psi_runs(L)
    o = A.exact_spi_oracle(n, p, L, T, lf, psi, {ord(",")})
    words = list(o["words"].keys())
    pref = set()
    for w in words:
        wb = bytes(w) if not isinstance(w, (bytes, bytearray)) else w
        for k in range(1, len(wb) + 1):
            pref.add(wb[:k])
    r = len(st)
    tot_r += r; tot_nodes += len(pref)
    print(json.dumps(dict(id=bid, r=r, D=len(words), Lambda=sum(len(bytes(w)) for w in words), trie_nodes=len(pref), trie_nodes_over_r=len(pref) / r)))
print(json.dumps(dict(blocks=sys.argv[2], r=tot_r, trie_nodes=tot_nodes, over_r=tot_nodes / tot_r)))
