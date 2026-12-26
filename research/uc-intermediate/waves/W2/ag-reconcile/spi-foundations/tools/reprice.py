"""Re-derive the checkpoint's E1 conversion from my own Cachegrind totals (24 TRAIN blocks ord 0,5,...,115),
then re-price with the W2 spi--check level mapping. Inputs: out/cg_L2_fn.json, out/cg_L3_fn.json (cg_parse.py output).
usage: python3 -I tools/reprice.py DIR"""
import json, sys
D = sys.argv[1]
L2 = json.load(open(f"{D}/out/cg_L2_fn.json")); L3 = json.load(open(f"{D}/out/cg_L3_fn.json"))
units = {"merge_packed": (1596718, 15.549), "chase_11_packed": (1412466, 13.755), "dfs_11_packed": (1153761, 11.235)}
CYC = 0.2048; BCM = 3.65; LW = 3 * CYC
ck = json.load(open(f"{D}/orig_out/e1_v2_summary.json"))
tot = {"ckpt": 0.0, "lvl_mlp": 0.0, "lvl_dep_dfs": 0.0}
for fn, (den, x1M) in units.items():
    a, b = L2[fn], L3[fn]
    Ir = a["Ir"] / den; Bcm = a["Bcm"] / den; D1 = a["D1mr"] / den; L2m = a["DLmr"] / den; L3m = b["DLmr"] / den; L3w = b["DLmw"] / den
    issue = Ir / 4 * CYC; br = Bcm * BCM
    # checkpoint mapping: (L2mr-L3mr) at 1.33, L3mr at 4.45, D1-miss/L2-hit free, LL write 3 cycles
    ck_ns = issue + br + (L2m - L3m) * 1.33 + L3m * 4.45 + L3w * LW
    # W2 spi--check mapping (independent loads, MLP-inclusive): D1-miss/L2-hit 1.33, L3 hit 4.45, DRAM 27.9 (=87.8/3.15)
    mlp_ns = issue + br + (D1 - L2m) * 1.33 + (L2m - L3m) * 4.45 + L3m * 27.9 + L3w * LW
    # same, DFS loads at dependent (MLP-1) prices 2.87 / 14.0 / 87.8 (W2's chain-path prices)
    dep_ns = mlp_ns if fn != "dfs_11_packed" else issue + br + (D1 - L2m) * 2.87 + (L2m - L3m) * 14.0 + L3m * 87.8 + L3w * LW
    c = ck[f"spi_contract_e1::{fn}"]
    print(f"{fn}: Ir {Ir:.2f} (ckpt {c['Ir']}) Bcm {Bcm:.4f} ({c['Bcm']}) D1mr {D1:.4f} ({c['D1mr']}) L2mr {L2m:.4f} ({c['L2mr']}) "
          f"L3mr {L3m:.4f} ({c['L3mr']}) L3mw {L3w:.4f} ({c['L3mw']})")
    print(f"   ns/unit: ckpt-formula {ck_ns:.3f} (ckpt {c['ns_total']}) | level-corrected MLP {mlp_ns:.3f} | DFS dependent {dep_ns:.3f}")
    print(f"   x1 ms:   ckpt-formula {ck_ns*x1M:.2f} (ckpt {c['x1_ms']}) | level-corrected MLP {mlp_ns*x1M:.2f} | DFS dependent {dep_ns*x1M:.2f}")
    tot["ckpt"] += ck_ns * x1M; tot["lvl_mlp"] += mlp_ns * x1M; tot["lvl_dep_dfs"] += dep_ns * x1M
for k, v in tot.items():
    print(f"TOTAL {k}: phases {v:.2f} ms x1, +6.35 fixed = {v+6.35:.2f}; net 1.0x {110.42-23.57-v-6.35:.2f}; checked {110.42-1.3*(23.57+v+6.35):.2f}")
