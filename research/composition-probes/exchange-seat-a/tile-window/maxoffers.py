"""Does the forced 13 of parents.py survive when every parent pair counts as paid (maximal offers)?
Offers only add eligibility, so a minimax of 13 here holds whatever the parent level paid."""
import time
from pathlib import Path
from runpy import run_path

PROBES = Path(__file__).resolve().parents[2]
TM = run_path(str(PROBES / "exchange-seat-a/tile-minimax/tile_minimax.py"))
TM["setup"].__globals__["FREE_CUT"] = "both"
for p in ("10000001", "10000101"):
    t = time.time()
    d, n = TM["minimax"](p, set(range(8)), 16)
    print(f"parent {p}, all 8 parent pairs paid: exact fair 16-site minimax {d} (3W/4 = 12; {time.time()-t:.0f}s)", flush=True)
