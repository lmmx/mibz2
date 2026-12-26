"""Per-function E1 (Cachegrind, D1 32K/8, LL 256K/4 as the i9 L2) counts for the checker kernels.
Run after: cd e1k && for b in 0000 0030 0090; do valgrind --tool=cachegrind --cache-sim=yes --I1=32768,8,64
  --D1=32768,8,64 --LL=262144,4,64 --cachegrind-out-file=cg_$b.out ./target/release/e1k $b all;
  for k in lean tight chase; do ... --cachegrind-out-file=cg_${b}_$k.out ./target/release/e1k $b $k; done; done"""
import re
import subprocess

K = "Ir I1mr ILmr Dr D1mr DLmr Dw D1mw DLmw".split()


def fn_tot(f, name):
    out = subprocess.run(["cg_annotate", f], capture_output=True, text=True).stdout
    for line in out.splitlines():
        if line.startswith(">") and name in line:
            v = [int(x.replace(",", "")) for x in re.findall(r"([\d,]+)\s+\(", line)]
            return dict(zip(K, v))
    return None


meta = {"0000": (89874, 33669, 24609, 46183), "0030": (175783, 67715, 49500, 92310),
        "0090": (221139, 83456, 60074, 118076)}
for b, (m, cand, comp, touched) in meta.items():
    d = "e1k/"
    lean = fn_tot(f"{d}cg_{b}_lean.out", "sweep_lean")
    tight = fn_tot(f"{d}cg_{b}_tight.out", "sweep_tight")
    pl = fn_tot(f"{d}cg_{b}_chase.out", "e1k::chase")
    al = fn_tot(f"{d}cg_{b}.out", "e1k::chase")
    cc = {k: al[k] - pl[k] for k in K}
    h2 = m - comp
    print(f"{b} m {m} cand {cand}: lean Ir/cand {lean['Ir']/cand:.1f} D1mr/cand {lean['D1mr']/cand:.3f} "
          f"LLmr/cand {lean['DLmr']/cand:.3f} | tight Ir/cand {tight['Ir']/cand:.1f}")
    print(f"     plain chase Ir/hop {pl['Ir']/m:.2f} D1mr/hop {pl['D1mr']/m:.3f} LLmr/hop {pl['DLmr']/m:.3f} | "
          f"composed+count Ir/hop {cc['Ir']/h2:.2f} D1mr/hop {cc['D1mr']/h2:.3f} LLmr/hop {cc['DLmr']/h2:.3f}")
    print(f"     totals: plain Ir {pl['Ir']} D1mr {pl['D1mr']} LLmr {pl['DLmr']}; composed Ir {cc['Ir']} D1mr "
          f"{cc['D1mr']} LLmr {cc['DLmr']}; removed hops {comp} ({comp/m:.3f}); D1mr removed "
          f"{(pl['D1mr']-cc['D1mr'])/pl['D1mr']:.3f}, LLmr removed {(pl['DLmr']-cc['DLmr'])/pl['DLmr']:.3f}")

# Latency-weighted chase memory time (assumed i9 load-to-use: L1 5, L2 14, beyond-L2 45 cycles; MLP-bound chase
# time taken as proportional to the summed latency): share of the chase's memory time the composites remove.
print("latency-weighted chase share removed (L1 5 / L2 14 / L3 45 cycles):")
for b, (m, cand, comp, touched) in meta.items():
    pl = fn_tot(f"e1k/cg_{b}_chase.out", "e1k::chase")
    al = fn_tot(f"e1k/cg_{b}.out", "e1k::chase")
    cc = {k: al[k] - pl[k] for k in K}
    h2 = m - comp

    def w(h, d1, ll):
        return (h - d1) * 5 + (d1 - ll) * 14 + ll * 45
    a, z = w(m, pl["D1mr"], pl["DLmr"]), w(h2, cc["D1mr"], cc["DLmr"])
    share = 1 - z / a
    print(f"  {b}: hops removed {comp/m:.3f}, modelled chase time removed {share:.3f}, "
          f"= {share*m/comp:.2f} average hops per removed hop")
