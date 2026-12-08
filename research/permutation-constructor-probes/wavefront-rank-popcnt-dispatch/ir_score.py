"""Score INVESTIGATION.md §4/§5 (R1', R2', R2'') from the callgrind logs in data/ir/."""
import re
import sys
from pathlib import Path

d = Path(sys.argv[1] if len(sys.argv) > 1 else Path(__file__).parent / "data/ir")
ir = {}
for f in sorted(d.glob("run.*.log")):
    m = re.search(r"Collected : (\d+)", f.read_text())
    if m and int(m.group(1)):
        ir[f.name[4:-4]] = int(m.group(1))
A, B, C, D, E, F = (ir[k] for k in ("A_base", "B_popcnt", "C_skl", "D_bytecum", "E_skl", "F_swarcum"))
for k, v in ir.items():
    print(f"{k:12s} {v:>14,d}  {v / A:.4f} of A")
excess = A - B
share = excess / (A - C)
bar = B + 0.25 * excess
print(f"R1' popcount share of A-C_skl = {excess:,d}/{A - C:,d} = {share:.3f} ->",
      "POPCOUNT-ACCOUNTS" if share >= 0.5 and A > C else "DOES-NOT-ACCOUNT")
print(f"R2' D <= {bar:,.0f}: {D <= bar} (recovers {(A - D) / excess:+.3f}); E_skl/C_skl {E / C:.4f}")
print(f"R2'' F <= {bar:,.0f}: {F <= bar} (recovers {(A - F) / excess:+.3f}) ->",
      "PASS" if F <= bar else "STOP")
