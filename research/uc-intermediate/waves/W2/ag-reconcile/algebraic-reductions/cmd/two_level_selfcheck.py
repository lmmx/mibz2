"""Self-check of two_level_cells.level2: with S1 = all 256 bytes, Psi_{S1} = psi and the level-2 walk must reproduce the
checkpoint's level-1 forward cell count E_fwd(S2) exactly. usage: python3 two_level_selfcheck.py UC_DATA ID"""
import json, pathlib, sys
sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent))
sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent / "ckpt"))
import analyze_spi as A
import two_level_cells as TL
bid = int(sys.argv[2]); assert bid < 117
n, p, L, T, row = A.load_block(pathlib.Path(sys.argv[1]), "x1", bid)
st, ln, by, C, lfst, lf, psi = A.compute_lf_psi_runs(L)
s2 = {ord(",")}
f2 = A.forward_stats_and_boundaries(n, p, L, st, ln, by, C, lfst, lf, psi, s2)
l2 = TL.level2(n, p, L, T, lf, psi, set(range(256)), s2)
print(json.dumps(dict(id=bid, E_fwd_S2_level1=f2["n_cells_fwd"], E2_with_S1_all_bytes=l2["E2_cells"], P1_label=l2["P1_label"], r=len(st), V1=l2["V1"])))
